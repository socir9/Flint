package dev.flint

import android.app.Application
import android.graphics.Bitmap
import android.media.MediaExtractor
import android.media.MediaFormat
import android.util.LruCache
import android.webkit.MimeTypeMap
import android.net.Uri
import android.provider.OpenableColumns
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import org.json.JSONArray
import org.json.JSONObject

private const val HISTORY_READ_ATTEMPTS = 3

internal enum class Page(val title: String) {
    Home("Flint"), Chats("Chats"), Settings("Settings"), Updates("Updates"), Profile("Profile"),
    AddFriend("Add friend"), SearchMessages("Search messages"), SharedMedia("Shared media");

    val isChatDetail get() = this == AddFriend || this == SearchMessages || this == SharedMedia
}
internal enum class ThemeMode { System, Light, Dark }
internal data class Draft(val text: String = "", val quote: ChatMessage? = null, val editing: String = "",
                          val files: List<StagedFile> = emptyList(), val nonce: String = UUID.randomUUID().toString())
internal data class MediaFile(val attachment: Attachment, val file: File? = null)
internal data class SearchHit(
    val id: String, val body: String, val time: String, val files: List<String> = emptyList(),
    val attachmentCount: Int = files.size
)
internal data class FriendRequest(val id: String, val sender: Person)

internal const val SCREEN_SHARE_FPS = 60

internal data class FlintState(
    val user: Person? = null, val restoring: Boolean = true, val busy: Boolean = false,
    val page: Page = Page.Home, val notice: String = "", val online: Boolean = false,
    val conversations: List<Conversation> = emptyList(), val active: Conversation? = null,
    val messages: List<ChatMessage> = emptyList(), val older: String = "", val loadingHistory: Boolean = false,
    val historyError: Boolean = false, val peerRead: PeerRead? = null, val peerTyping: Boolean = false, val delivered: MessagePosition? = null,
    val share: IncomingShare? = null, val shareRecipient: String? = null, val shareError: String = "",
    val draft: Draft = Draft(), val sending: Set<String> = emptySet(), val importing: Set<String> = emptySet(),
    val search: List<SearchHit> = emptyList(), val searchTarget: String = "",
    val searchCursor: String = "", val searching: Boolean = false, val findingPeople: Boolean = false,
    val pendingFriends: Set<String> = emptySet(), val addingFriends: Set<String> = emptySet(),
    val friends: List<Person> = emptyList(), val contacts: List<Person> = emptyList(),
    val requests: List<FriendRequest> = emptyList(), val incoming: CallInvite? = null, val call: CallInvite? = null,
    val callStatus: String = "", val connected: Boolean = false, val muted: Boolean = true,
    val camera: Boolean = false, val sharing: Boolean = false, val media: MediaFile? = null,
    val swatches: Int = 0, val theme: ThemeMode = ThemeMode.System,
    val captureAudio: Boolean = false,
    val volume: Float = 100f, val inputVolume: Float = 100f,
    val legacyPalette: List<Long>? = null
) {
    /** True when the active conversation itself has a send in flight. */
    val sendingHere get() = active != null && active.id in sending
    /** True when the active conversation itself is importing files. */
    val importingHere get() = active != null && active.id in importing
}

internal fun FlintState.withConversations(fresh: List<Conversation>): FlintState {
    val selected = fresh.firstOrNull { it.id == active?.id && it.person.id == active.person.id }
    return copy(conversations = fresh, active = selected ?: active)
}

internal class FlintModel private constructor(
    application: Application, initial: FlintState?, restoreSession: Boolean, private val api: OrbitApi
) :
    AndroidViewModel(application) {
    constructor(application: Application) : this(application, null, true, OrbitApi(SessionStore(application)))
    internal constructor(application: Application, initial: FlintState, api: OrbitApi = OrbitApi(SessionStore(application))) :
        this(application, initial, false, api)
    private val context = application
    private val sounds = CallSounds(application)
    private val calls by lazy { CallSession.get(application) }
    private val prefs = application.getSharedPreferences("appearance", 0).also {
        if (restoreSession) migrateLegacyPreferences(application.filesDir, it)
    }
    val rememberedIdentifier: String get() = prefs.getString("loginIdentifier", "").orEmpty()
    val rememberSession: Boolean get() = prefs.getBoolean("rememberSession", true)
    private val incomingNotifier = IncomingCallNotifier(application)
    private val messageNotifier = MessageNotifier(application)
    val backgroundMessages: Boolean get() = prefs.getBoolean("backgroundMessages", true)

    // Keep a foreground polling service by default so notifications continue
    // after the activity is swiped away. The user can disable it in settings.
    val keepChatConnected: Boolean get() = prefs.getBoolean("keepChatConnected", true)

    fun setKeepChatConnected(enabled: Boolean) {
        prefs.edit().putBoolean("keepChatConnected", enabled).apply()
        syncBackgroundMessages()
    }

    fun setBackgroundMessages(enabled: Boolean) {
        prefs.edit().putBoolean("backgroundMessages", enabled).apply()
        syncBackgroundMessages()
    }

    fun syncBackgroundMessages() {
        if (current.restoring) return
        val user = current.user
        if (!backgroundMessages || user == null || !MessageNotifier.enabled(context)) {
            MessageChecks.cancel(context)
        } else {
            val scheduled = runCatching {
                MessageChecks.schedule(context, api, user.id, rememberSession)
            }.getOrDefault(false)
            if (!scheduled) {
                current = current.copy(notice = "Android could not schedule background message checks.")
            }
            // Only request a foreground service while the signed-in activity is visible.
            if (!keepChatConnected || !MessageConnectionService.channelAllowed(context)) {
                MessageConnectionService.stop(context)
            } else if (foreground) {
                runCatching {
                    context.startForegroundService(android.content.Intent(context, MessageConnectionService::class.java))
                }.onFailure {
                    current = current.copy(notice = "Android prevented Flint from keeping chat connected.")
                }
            }
        }
    }
    private val pendingDelivery = mutableMapOf<String, MessagePosition>()
    private val deliveries = object : LruCache<String, MessagePosition>(128) {}
    private val readPositions = object : LruCache<String, PeerRead>(128) {}
    private var typingSent: Long? = null
    private var stopTypingJob: Job? = null
    private var peerTypingJob: Job? = null
    private val recentAlerts = object : LruCache<String, Unit>(256) {}
    private var notificationConversation: String? = null
    private var notifiedIncoming = ""
    private val attachmentRevision = MutableStateFlow(0L)
    val attachmentChanges = attachmentRevision.asStateFlow()
    private val mutable = MutableStateFlow(initial ?: FlintState(
        theme = ThemeMode.entries.firstOrNull { it.name == prefs.getString("theme", null) }
            ?: if (!prefs.contains("light")) ThemeMode.System
            else if (prefs.getBoolean("light", false)) ThemeMode.Light else ThemeMode.Dark,
        swatches = prefs.getInt("swatches", 0),
        captureAudio = prefs.getBoolean("captureAudio", false),
        volume = prefs.getFloat("volume", 100f), inputVolume = prefs.getFloat("inputVolume", 100f),
        legacyPalette = legacyPalette(prefs.getString("legacyPalette", null))
    ))
    val state = mutable.asStateFlow()

    private val drafts = mutableMapOf<String, Draft>()
    private var foreground = false
    private var events: Job? = null
    private var history: Job? = null
    private var searchJob: Job? = null
    private var friendRefreshJob: Job? = null
    private var searchRevision = 0
    private var mediaJob: Job? = null
    private var shareJob: Job? = null
    private var callPoller: Job? = null
    private val callMicrophone = CallMicrophone()
    private var callJoining: String? = null
    private var handledInvitation: String? = null
    private var epoch = 0
    private var conversationRevision = 0
    private var historyRevision = 0
    private var messageRevision = 0L
    private var captureGeneration = 0L
    private var lastRead: String? = null
    private var current get() = mutable.value
        set(value) {
            mutable.value = value
            sounds.updateRing(ringingCall(value, foreground))
            updateIncomingNotification(value)
        }
    private val uploaded = mutableMapOf<File, String>()
    private val reactingTo = mutableSetOf<String>()
    private val previewSlots = Semaphore(2)
    // Shared-media lookups must not starve image/avatar previews.
    private val attachmentSlots = Semaphore(2)
    private val previews = object : LruCache<String, Bitmap>(12 * 1024 * 1024) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.allocationByteCount
    }
    // Shared-media cells re-entered composition used to refetch every message.
    private val sharedAttachmentsCache = object : LruCache<String, List<Attachment>>(64) {}
    private val mediaSaves = mutableMapOf<File, Int>()

    override fun onCleared() {
        MessageChecks.detach(context, api)
        stopTyping()
        sounds.stop()
        incomingNotifier.cancel()
        current.media?.file?.let(::releaseViewerFile)
        previews.evictAll()
        super.onCleared()
    }

    init {
        viewModelScope.launch { IncomingCallActions.declines.collect(::declineInvitation) }
        // Drafts live in memory only, so every file left in the staging directory after a
        // process death is an orphan.
        runCatching { File(application.cacheDir, "imports").listFiles()?.forEach { it.delete() } }
        viewModelScope.launch(Dispatchers.IO) { ViewerFiles.directory(application.cacheDir) }
        if (restoreSession) restore()
    }

    fun restore() = action {
        val user = MessageChecks.restore(api)
        current = current.copy(user = user, restoring = false)
        if (user != null) {
            syncPushToken()
            checkConnection()
        } else {
            MessageChecks.cancel(context)
            messageNotifier.clear()
        }
    }

    private fun action(report: Boolean = true, block: suspend () -> Unit): Job = viewModelScope.launch {
        val started = epoch
        try { block() }
        catch (failure: CancellationException) { throw failure }
        catch (failure: Exception) {
            if (report && started == epoch) current = current.copy(
                restoring = false, notice = if (failure is IOException)
                    failure.message ?: "Server connection failed" else "Unable to complete that action."
            )
        }
    }

    fun setForeground(value: Boolean) {
        val returning = value && !foreground
        foreground = value
        MessageChecks.visibility(value)
        if (!value) {
            resetTyping()
            sounds.stop()
            friendRefreshJob?.cancel()
            friendRefreshJob = null
        } else if (returning) {
            // Revalidate the loaded range after any OS suspension in the background.
            events?.cancel()
            events = null
        }
        sounds.updateRing(ringingCall(current, value))
        updateIncomingNotification(current)
        if (value) answerFromNotification()
        checkConnection()
    }

    /** The invitation survives backgrounding; it rings through the notification instead. */
    private fun updateIncomingNotification(state: FlintState) {
        val invite = state.incoming?.takeUnless { it.expired() }
        val wanted = if (!foreground && invite != null) invite.id else ""
        if (wanted == notifiedIncoming) return
        notifiedIncoming = wanted
        if (wanted.isEmpty()) incomingNotifier.cancel()
        else incomingNotifier.show(invite!!,
            state.conversations.firstOrNull { it.id == invite.conversation }?.person?.name ?: "Incoming call")
    }

    fun declineInvitation(id: String) {
        val invite = current.incoming ?: return
        if (invite.id != id || invite.expired()) return
        answer(false)
    }

    fun answerFromNotification() {
        val invite = current.incoming ?: return
        if (foreground && IncomingCallActions.takeAnswer(invite)) answer(true)
    }

    /** The server already stopped ringing: drop the dialog without another request. */
    fun expireInvitation(id: String) {
        if (current.incoming?.id == id) current = current.copy(incoming = null)
    }

    private fun checkConnection() {
        if (foreground || current.user != null) syncBackgroundMessages()
        if (current.user == null) {
            events?.cancel()
            events = null
            friendRefreshJob?.cancel()
            friendRefreshJob = null
            current = current.copy(online = false)
            return
        }
        if (events?.isActive == true) return
        if (foreground) refreshFriends(report = false)
        events = viewModelScope.launch {
            var retry = 1000L
            while (current.user != null) {
                try {
                    synchronize(full = true, recoverHistory = true)
                    api.events().synchronizationBatches().collect { batch ->
                        if (batch.any { it.type == "connected" }) {
                            retry = 1000L
                            current = current.copy(online = true)
                        }
                        if (!foreground && backgroundMessages && batch.any { it.type == "connected" || it.type == "resync" }) {
                            launch { MessageChecks.tryCheck(context) }
                        }
                        val profileChanged = batch.any { it.type == "user.profile_updated" }
                        if (foreground && profileChanged) {
                            // A pending friends request can still contain the old name or image.
                            friendRefreshJob?.cancel()
                            friendRefreshJob = null
                        }
                        if (foreground && (profileChanged || batch.any { it.type.startsWith("friend.") || it.type == "connected" }))
                            refreshFriends(report = false)
                        val updates = batch.filter {
                            it.type != "read_state.updated" && it.type != "delivery.updated" && !it.type.startsWith("typing.")
                        }
                        for (event in batch) {
                            updateTyping(event)
                            if (event.type == "read_state.updated" || event.type == "delivery.updated") updatePeerRead(event)
                            if (event.type == "message.created" && event.actorId != current.user?.id &&
                                event.conversationId.isNotBlank() && event.messageId.isNotBlank()) {
                                val time = runCatching { java.time.Instant.parse(event.createdAt) }.getOrNull()
                                if (time != null) queueDelivery(event.conversationId, MessagePosition(time, event.messageId))
                            }
                        }
                        if (updates.isEmpty()) return@collect
                        val ids = updates.mapNotNullTo(linkedSetOf()) { it.messageId.takeIf(String::isNotEmpty) }
                        val deleted = updates.filter { it.type == "message.deleted" }
                            .mapNotNullTo(hashSetOf()) { it.messageId.takeIf(String::isNotEmpty) }
                        for (event in updates) if (event.messageId !in deleted) notifyNewMessage(event)
                        if (deleted.isNotEmpty()) forgetDeletedMessages(deleted)
                        val alteredAttachments = updates.filter { it.type == "message.updated" || it.type == "message.deleted" }
                            .mapNotNullTo(hashSetOf()) { it.messageId.takeIf(String::isNotEmpty) }
                        invalidateAttachmentCache(alteredAttachments)
                        val resync = updates.any { it.type == "resync" }
                        if (foreground || resync || updates.any { it.type.startsWith("call.") || it.type == "connected" }) {
                            synchronize(
                                full = updates.any { !it.type.startsWith("message.") && !it.type.startsWith("reaction.") },
                                recoverHistory = resync, changedIds = ids
                            )
                        }
                    }
                } catch (failure: CancellationException) { throw failure }
                catch (_: Exception) { current = current.copy(online = false) }
                resetTyping()
                current = current.copy(online = false)
                delay(retry)
                retry = (retry * 2).coerceAtMost(30_000L)
            }
        }
    }

    private fun notifyNewMessage(event: RealtimeEvent) {
        if (event.type != "message.created") return
        if (!foreground && !backgroundMessages) return
        val user = current.user ?: return
        val openConversation = current.active?.id.takeIf { foreground && current.page == Page.Chats }
        if (!event.shouldNotify(user.id, openConversation, java.time.Instant.now())) return
        if (recentAlerts.get(event.messageId) != null ||
            MessageChecks.alreadyAlerted(context, event.conversationId, event.messageId)) return
        val sender = current.conversations.firstOrNull {
            it.id == event.conversationId && it.person.id == event.actorId
        }?.person?.name
        if (messageNotifier.show(event.conversationId, sender, event.messageId, event.preview.ifBlank { "New message" })) {
            recentAlerts.put(event.messageId, Unit)
            if (backgroundMessages) MessageChecks.alerted(context, event.conversationId, event.messageId,
                event.createdAt.ifBlank { event.occurredAt })
        }
    }

    private fun updatePeerRead(event: RealtimeEvent) {
        val id = event.conversationId
        val peer = current.active?.takeIf { it.id == id }?.person
            ?: current.conversations.firstOrNull { it.id == id }?.person ?: return
        if (event.actorId != peer.id || event.messageId.isEmpty()) return
        // Older servers omit created_at on read events. Only consult loaded
        // rows here. Opening the conversation also reloads durable markers.
        val marker = event.position() ?: current.messages.firstOrNull {
            current.active?.id == id && it.id == event.messageId
        }?.position() ?: return
        applyMarker(id, marker, event.type == "delivery.updated", event.readAt)
    }

    private fun applyMarker(id: String, marker: MessagePosition, delivery: Boolean, readAt: String) {
        if (delivery) {
            if (deliveries.get(id)?.let { it >= marker } == true) return
            deliveries.put(id, marker)
            if (current.active?.id == id) current = current.copy(delivered = marker)
        } else {
            val previous = readPositions.get(id)
            val at = runCatching { java.time.Instant.parse(readAt) }.getOrNull()
            if (previous != null && (previous.position > marker ||
                (previous.position == marker && (previous.at != null || at == null)))) return
            val read = PeerRead(marker, at)
            readPositions.put(id, read)
            if (current.active?.id == id) current = current.copy(peerRead = read)
        }
    }

    private fun stopTyping() {
        stopTypingJob?.cancel()
        stopTypingJob = null
        if (typingSent != null) current.active?.let { api.typing(it.id, false) }
        typingSent = null
    }

    private fun resetTyping() {
        stopTyping()
        peerTypingJob?.cancel()
        if (current.peerTyping) current = current.copy(peerTyping = false)
    }

    private fun updateTyping(event: RealtimeEvent) {
        val chat = current.active ?: return
        if (!foreground || current.page != Page.Chats) return
        val remaining = event.typingMillis(chat.id, chat.person.id, java.time.Instant.now()) ?: return
        peerTypingJob?.cancel()
        current = current.copy(peerTyping = remaining > 0)
        if (remaining > 0) peerTypingJob = viewModelScope.launch {
            delay(remaining)
            current = current.copy(peerTyping = false)
        }
    }

    // Confined to the model's main dispatcher. A slow PUT must not stall socket processing.
    private fun queueDelivery(chat: String, position: MessagePosition) {
        val pending = pendingDelivery[chat]
        if (pending != null && pending >= position) return
        pendingDelivery[chat] = position
        if (pending != null) return
        val started = epoch
        action(report = false) {
            try {
                while (started == epoch) {
                    val sent = pendingDelivery[chat] ?: return@action
                    try {
                        api.call("PUT", "direct-conversations/$chat/delivery", JSONObject().put("message_id", sent.id))
                    } catch (_: IOException) { /* Retry from the next successful history sync. */ }
                    if (pendingDelivery[chat] == sent) break
                }
            } finally {
                if (started == epoch) pendingDelivery.remove(chat)
            }
        }
    }

    private suspend fun syncReceipts(chat: Conversation, messages: List<ChatMessage>) {
        val started = epoch
        messages.lastOrNull { !it.deleted && it.author == chat.person.id }?.position()?.let { queueDelivery(chat.id, it) }
        if (epoch != started) return
        val data = try { api.call("GET", "direct-conversations/${chat.id}/receipts") }
            catch (_: IOException) { return }
        if (started != epoch || data.string("user_id") != chat.person.id) return
        for (key in listOf("read", "delivered")) {
            val position = data.optJSONObject(key) ?: continue
            val time = runCatching { java.time.Instant.parse(position.string("created_at")) }.getOrNull() ?: continue
            val message = position.string("message_id")
            if (message.isBlank()) continue
            applyMarker(chat.id, MessagePosition(time, message), key == "delivered", position.string("read_at"))
        }
    }

    fun openNotificationConversation(id: String) {
        if (id.isEmpty()) return
        notificationConversation = id
        openQueuedConversation()
    }

    private fun openQueuedConversation() {
        val id = notificationConversation ?: return
        val conversation = current.conversations.firstOrNull { it.id == id } ?: return
        notificationConversation = null
        messageNotifier.cancel(id)
        select(conversation)
        page(Page.Chats)
    }

    private fun invalidateAttachmentCache(ids: Set<String>? = null) {
        if (ids?.isEmpty() == true) return
        if (ids == null) sharedAttachmentsCache.evictAll()
        else ids.forEach { sharedAttachmentsCache.remove(it) }
        // The visible grid may hold a copy even if the bounded LRU evicted the key.
        attachmentRevision.value++
    }

    private fun forgetDeletedMessages(ids: Set<String>) {
        messageNotifier.removeDeleted(ids)
        val state = current
        val removed = state.messages.filter { it.id in ids && !it.deleted }
            .associate { it.id to it.copy(deleted = true, body = "", attachments = emptyList(),
                reactions = emptyList(), quote = "", pinned = false) }
        val search = state.search.filterNot { it.id in ids }.takeUnless { it.size == state.search.size }
        if (removed.isNotEmpty() || search != null) {
            current = state.copy(messages = reconcileMessages(state.messages, removed), search = search ?: state.search)
        }
    }

    private suspend fun <T : Any> readCurrentHistory(
        conversation: Conversation, read: suspend (isCurrent: () -> Boolean) -> T
    ): T? {
        val started = epoch
        val selected = conversationRevision
        fun ownsHistory() = epoch == started && conversationRevision == selected && current.active?.id == conversation.id
        repeat(HISTORY_READ_ATTEMPTS) {
            if (!ownsHistory()) return null
            val revision = messageRevision
            val eventRevision = api.messageEventRevision
            fun isCurrent() = ownsHistory() && revision == messageRevision && eventRevision == api.messageEventRevision
            val result = try { Result.success(read(::isCurrent)) }
            catch (failure: CancellationException) { throw failure }
            catch (failure: Exception) { Result.failure(failure) }
            if (isCurrent()) return result.getOrThrow()
            if (!ownsHistory()) return null
            // The server commits message mutations before delivery. Read a fresh
            // snapshot when a mutation overlapped this request, including unloaded rows.
        }
        // Events without a conversation ID can invalidate reads of unrelated chats.
        // Preserve the history and its pagination cursor until a later read succeeds.
        throw IOException("Chat history changed while loading. Try again.")
    }

    private suspend fun synchronize(full: Boolean, recoverHistory: Boolean = false, changedIds: Set<String> = emptySet()) {
        if (recoverHistory) {
            messageRevision++
            invalidateAttachmentCache()
        }
        val user = current.user ?: return
        val started = epoch
        if (full) {
            if (foreground) {
                val conversations = api.conversations(user)
                if (epoch != started) return
                current = current.withConversations(conversations)
                openQueuedConversation()
                if (current.page == Page.Chats && current.active == null) conversations.firstOrNull()?.let(::select)
            }
            val invitations = try { api.callList() } catch (failure: HttpFailure) {
                if (failure.status != 404) throw failure
                emptyList()
            }
            if (epoch != started) return
            val invite = invitations.firstOrNull {
                it.state == "ringing" && it.caller != user.id && it.id != handledInvitation && !it.expired()
            }
            if (BuildConfig.DEBUG) runCatching {
                android.util.Log.d("FlintEvents", "invitations=${invitations.size} incoming=${invite != null}")
            }
            current = current.copy(incoming = invite)
            answerFromNotification()
            val active = current.call
            if (active != null) {
                val remote = invitations.firstOrNull { it.id == active.id }
                when {
                    remote?.state == "accepted" && active.state == "ringing" -> join(remote, started)
                    remote != null && remote.state != "ringing" && remote.state != "accepted" ->
                        discardCall(active, remoteCallEndTone(active))
                    remote == null && active.state != "ringing" -> discardCall(active, CallTone.End)
                }
            }
        }
        val active = current.active?.takeIf { foreground } ?: return
        val selected = conversationRevision
        val latest = readCurrentHistory(active) { api.messages(active.id) } ?: return
        val needed = if (recoverHistory || changedIds.isNotEmpty()) {
            val freshIds = latest.messages.mapTo(hashSetOf(), ChatMessage::id)
            current.messages.filter { it.id !in freshIds && (recoverHistory || it.id in changedIds) }
        } else emptyList()
        val merged = mergeLatestPage(current.messages, latest.messages, latest.cursor, current.older)
        if (merged.messages !== current.messages || merged.older != current.older) {
            current = current.copy(messages = merged.messages, older = merged.older)
        }
        syncReceipts(active, merged.messages)
        if (current.active?.id == active.id) markRead(active, merged.messages)
        if (needed.isEmpty() || epoch != started || conversationRevision != selected) return
        val updates = readCurrentHistory(active) { isCurrent ->
            recoverLoadedMessages(active, needed, latest.cursor, recoverHistory, isCurrent)
        } ?: return
        if (updates.values.any { it == null }) messageRevision++
        val messages = reconcileMessages(current.messages, updates)
        if (messages !== current.messages) current = current.copy(messages = messages)
        if (recoverHistory) invalidateAttachmentCache()
    }

    private suspend fun recoverLoadedMessages(
        active: Conversation, needed: List<ChatMessage>, older: String, recoverHistory: Boolean, isCurrent: () -> Boolean
    ): Map<String, ChatMessage?> {
        val updates = mutableMapOf<String, ChatMessage?>()
        val missing = needed.mapTo(linkedSetOf(), ChatMessage::id)
        if (recoverHistory) {
            // Common case: the loaded range is contiguous. Refresh it in pages; only
            // sparse jump targets need individual reads beyond this bounded walk.
            var cursor = older
            for (pageIndex in 0 until needed.size / 50 + 2) {
                if (cursor.isEmpty() || missing.isEmpty()) break
                if (!isCurrent()) return emptyMap()
                val page = api.messages(active.id, cursor)
                for (message in page.messages) {
                    if (missing.remove(message.id)) updates[message.id] = message
                }
                cursor = page.cursor.takeUnless { it == cursor }.orEmpty()
            }
        }
        for (id in missing) {
            if (!isCurrent()) return emptyMap()
            updates[id] = try { ChatMessage.from(api.call("GET", "messages/$id")) }
            catch (failure: HttpFailure) { if (failure.status == 404) null else throw failure }
        }
        return updates
    }

    fun signIn(name: String, password: String, remember: Boolean, register: Boolean) {
        if (current.busy || name.isBlank() || password.isEmpty()) return
        current = current.copy(busy = true, notice = "")
        action {
            try {
                val user = api.signIn(name, password, remember, register)
                prefs.edit().putBoolean("rememberSession", remember)
                    .putString("loginIdentifier", if (remember) name.trim() else "").apply()
                current = current.copy(user = user, restoring = false)
                syncPushToken()
                checkConnection()
            } finally { current = current.copy(busy = false) }
        }
    }

    fun signOut() {
        callMicrophone.clear()
        MessageChecks.cancel(context)
        resetTyping()
        IncomingCallActions.clearAnswer()
        val oldCall = current.call
        sounds.stop()
        handledInvitation = null
        cancelShare()
        epoch++
        events?.cancel()
        history?.cancel()
        cancelSearch()
        friendRefreshJob?.cancel()
        friendRefreshJob = null
        mediaJob?.cancel()
        oldCall?.let { call ->
            callPoller?.cancel()
            calls.end(call.id)
        }
        drafts.values.flatMap(Draft::files).forEach { it.file.delete() }
        drafts.clear()
        previews.evictAll()
        invalidateAttachmentCache()
        current.media?.file?.let(::releaseViewerFile)
        uploaded.clear()
        pendingDelivery.clear()
        deliveries.evictAll()
        readPositions.evictAll()
        recentAlerts.evictAll()
        notificationConversation = null
        messageNotifier.clear()
        lastRead = null
        current = current.copy(delivered = null, peerRead = null, user = null, busy = true, active = null, call = null, incoming = null, online = false,
            conversations = emptyList(), messages = emptyList(), media = null, friends = emptyList(),
            search = emptyList(), contacts = emptyList(), requests = emptyList(), draft = Draft(), page = Page.Home, notice = "",
            searchCursor = "", searching = false, findingPeople = false, pendingFriends = emptySet(), addingFriends = emptySet(),
            callStatus = "", connected = false, muted = true, camera = false, sharing = false,
            // An in-flight send/import skips its own reset once the epoch moves on.
            sending = emptySet(), importing = emptySet(), loadingHistory = false, historyError = false, older = "")
        action {
            try {
                PushRegistration.unregister(context, api)
                api.signOut()
            } finally { current = current.copy(busy = false) }
        }
    }

    private fun syncPushToken() {
        viewModelScope.launch(Dispatchers.IO) { PushRegistration.register(context, api) }
    }

    fun page(page: Page) {
        if (current.page == page) return
        resetTyping()
        cancelSearch()
        current = current.copy(page = page, notice = "", search = emptyList(), searchCursor = "",
            searching = false, findingPeople = false, friends = emptyList())
        if (page == Page.Chats) {
            val active = current.active
            if (active == null) current.conversations.firstOrNull()?.let(::select)
            else action(report = false) { markRead(active, current.messages) }
        }
    }
    fun clearNotice() { current = current.copy(notice = "") }

    fun select(conversation: Conversation) {
        if (current.active?.id == conversation.id) return
        resetTyping()
        ++conversationRevision
        history?.cancel()
        current = current.copy(active = conversation, messages = emptyList(), older = "", loadingHistory = true,
            historyError = false, peerRead = readPositions.get(conversation.id), delivered = deliveries.get(conversation.id), draft = drafts[conversation.id] ?: Draft(), search = emptyList(), searchTarget = "")
        loadHistory(conversation, ++historyRevision)
    }

    fun retryHistory() {
        val conversation = current.active ?: return
        if (current.loadingHistory) return
        current = current.copy(loadingHistory = true, historyError = false)
        loadHistory(conversation, ++historyRevision)
    }

    private fun loadHistory(conversation: Conversation, revision: Int) {
        history = action {
            try {
                val result = readCurrentHistory(conversation) { api.messages(conversation.id) } ?: return@action
                if (revision != historyRevision || current.active?.id != conversation.id) return@action
                val merged = mergeLatestPage(current.messages, result.messages, result.cursor, current.older)
                current = current.copy(messages = merged.messages, older = merged.older)
                syncReceipts(conversation, merged.messages)
                if (current.active?.id == conversation.id) markRead(conversation, merged.messages)
            } catch (failure: Exception) {
                if (revision == historyRevision && current.active?.id == conversation.id)
                    current = current.copy(historyError = true)
                throw failure
            } finally {
                if (revision == historyRevision && current.active?.id == conversation.id)
                    current = current.copy(loadingHistory = false)
            }
        }
    }

    private suspend fun markRead(conversation: Conversation, messages: List<ChatMessage>) {
        if (!foreground || current.page != Page.Chats || current.active?.id != conversation.id) return
        val id = messages.lastOrNull()?.id ?: return
        messageNotifier.cancel(conversation.id)
        if (lastRead == id) return
        val started = epoch
        api.call("PUT", "direct-conversations/${conversation.id}/read-state",
            JSONObject().put("last_read_message_id", id))
        if (epoch == started && current.active?.id == conversation.id) lastRead = id
    }

    fun older() {
        val conversation = current.active ?: return
        val cursor = current.older
        if (cursor.isEmpty() || current.loadingHistory) return
        val revision = ++historyRevision
        current = current.copy(loadingHistory = true)
        history = action {
            try {
                val result = readCurrentHistory(conversation) { api.messages(conversation.id, cursor) } ?: return@action
                if (revision != historyRevision || current.active?.id != conversation.id) return@action
                current = current.copy(messages = mergeOlderPage(current.messages, result.messages), older = result.cursor)
            } finally {
                if (revision == historyRevision && current.active?.id == conversation.id)
                    current = current.copy(loadingHistory = false)
            }
        }
    }

    private fun draft(value: Draft) {
        val active = current.active ?: return
        drafts[active.id] = value
        current = current.copy(draft = value)
    }
    fun type(text: String) {
        val chat = current.active ?: return
        if (text.length > 4000 || text == current.draft.text) return
        draft(current.draft.copy(text = text, nonce = UUID.randomUUID().toString()))
        if (!foreground || current.page != Page.Chats || text.isBlank() || current.draft.editing.isNotEmpty()) {
            stopTyping()
            return
        }
        val now = android.os.SystemClock.elapsedRealtime()
        val previous = typingSent
        if ((previous == null || now - previous >= 3000) && api.typing(chat.id, true)) typingSent = now
        stopTypingJob?.cancel()
        stopTypingJob = viewModelScope.launch {
            delay(4000)
            stopTyping()
        }
    }
    fun reply(message: ChatMessage?) {
        if (!current.sendingHere) draft(current.draft.copy(quote = message, editing = "", nonce = UUID.randomUUID().toString()))
    }
    fun edit(message: ChatMessage) {
        stopTyping()
        if (!current.sendingHere && current.draft.files.isEmpty()) draft(current.draft.copy(text = message.body, quote = null, editing = message.id))
    }
    fun cancelEdit() { if (!current.sendingHere) draft(Draft()) }

    fun microphonePermissionDenied() {
        current = current.copy(notice = "Allow microphone access to record voice messages.")
    }

    suspend fun recordVoice(finish: Deferred<Boolean>, onStarted: () -> Unit) {
        val thread = current.active?.id ?: return
        val started = epoch
        if (current.importingHere || current.sendingHere ||
            current.draft.editing.isNotBlank() || current.draft.files.isNotEmpty()) return
        try {
            captureVoice(context, current.call?.id, finish, onStarted) { file ->
                val sameDraft = epoch == started && current.active?.id == thread && current.page == Page.Chats &&
                    !current.importingHere && !current.sendingHere && current.draft.editing.isBlank() && current.draft.files.size < 10
                if (sameDraft) draft(current.draft.copy(files = current.draft.files + file, nonce = UUID.randomUUID().toString()))
                sameDraft
            }
        } catch (failure: CancellationException) {
            throw failure
        } catch (failure: Exception) {
            if (epoch == started && current.active?.id == thread) {
                val notice = if (failure is IOException) failure.message else null
                current = current.copy(notice = notice ?: "Could not record a voice message. Try again.")
            }
        }
    }

    fun pasteImages(clip: android.content.ClipData?, grant: Any? = null) {
        val uris = clip?.let { data ->
            (0 until data.itemCount).mapNotNull { data.getItemAt(it).uri }.distinct()
        }.orEmpty()
        if (uris.isEmpty() || uris.any { it.scheme != "content" || it.authority.isNullOrBlank() ||
                it.authority!!.substringAfterLast('@').equals("${context.packageName}.updates", ignoreCase = true) }) {
            current = current.copy(notice = "Copy an image first, then paste it here.")
            return
        }
        if (uris.size + current.draft.files.size > 10) {
            current = current.copy(notice = "You can attach up to 10 files.")
            return
        }
        stageFiles(uris, imagesOnly = true, grant = grant)
    }

    fun stage(uris: List<Uri>) = stageFiles(uris, imagesOnly = false)

    private fun stageFiles(uris: List<Uri>, imagesOnly: Boolean, grant: Any? = null) {
        val active = current.active ?: return
        if (current.sendingHere || current.importingHere || current.draft.editing.isNotEmpty() ||
            current.draft.files.any(StagedFile::recordedVoice)) return
        val started = epoch
        current = current.copy(importing = current.importing + active.id)
        action {
            val pending = ArrayList<StagedFile>()
            try {
                for (uri in uris.take(10 - current.draft.files.size)) {
                    stageOne(uri, pending, externalShare = imagesOnly, imagesOnly = imagesOnly)
                }
                if (epoch != started || current.active?.id != active.id || current.sendingHere ||
                    current.draft.editing.isNotBlank() || current.draft.files.any(StagedFile::recordedVoice)) return@action
                draft(current.draft.copy(files = current.draft.files + pending, nonce = UUID.randomUUID().toString()))
                pending.clear()
            } finally {
                // Retain the IME's temporary content permission until all streams have closed.
                java.lang.ref.Reference.reachabilityFence(grant)
                pending.forEach { it.file.delete() }
                if (epoch == started) current = current.copy(importing = current.importing - active.id)
            }
        }
    }

    private suspend fun stageOne(uri: Uri, pending: MutableList<StagedFile>? = null, externalShare: Boolean = false, imagesOnly: Boolean = false) = withContext(Dispatchers.IO) {
        val resolver = context.contentResolver
        val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null }?.substringAfterLast('/')?.substringAfterLast('\\')?.take(255)?.takeIf { it.isNotBlank() } ?: "Attachment"
        val providedType = resolver.getType(uri)
        val type = if (providedType.isNullOrBlank() || providedType == "application/octet-stream") {
            MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
                ?: "application/octet-stream"
        } else providedType
        if (imagesOnly && !type.startsWith("image/")) throw IOException("The clipboard does not contain an image.")
        val directory = File(context.cacheDir, "imports").apply { mkdirs() }
        val file = File.createTempFile("attachment-", ".bin", directory)
        try {
            val digest = MessageDigest.getInstance("SHA-256")
            resolver.openInputStream(uri)?.use { input ->
                val limit = if (!externalShare) Long.MAX_VALUE
                    else (directory.usableSpace - 64L * 1024 * 1024).coerceAtLeast(0L)
                val maxBytes = if (imagesOnly) minOf(limit, 32L * 1024 * 1024) else limit
                file.outputStream().use { output -> input.copyHashed(output, digest, maxBytes) }
            } ?: throw IOException("Could not read the file")
            if (imagesOnly) {
                val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
                android.graphics.BitmapFactory.decodeFile(file.path, bounds)
                if (bounds.outWidth !in 1..16384 || bounds.outHeight !in 1..16384 ||
                    bounds.outWidth.toLong() * bounds.outHeight > 64L * 1024 * 1024)
                    throw IOException("Unsupported or oversized clipboard image.")
            }
            StagedFile(file, name, type, digest.digest().hex()).also { pending?.add(it) }
        } catch (failure: Exception) {
            file.delete()
            throw failure
        }
    }

    fun remove(file: StagedFile) {
        if (current.sendingHere) return
        file.file.delete()
        uploaded.remove(file.file)
        draft(current.draft.copy(files = current.draft.files - file, nonce = UUID.randomUUID().toString()))
    }

    fun send() {
        stopTyping()
        val active = current.active ?: return
        val original = current.draft
        if (current.sendingHere || current.importingHere || original.text.isBlank() && original.files.isEmpty()) return
        val started = epoch
        current = current.copy(sending = current.sending + active.id)
        action {
            try {
                val beforeWrite = messageRevision
                val beforeEvents = api.messageEventRevision
                val message = if (original.editing.isNotEmpty()) ChatMessage.from(api.call("PATCH", "messages/${original.editing}",
                    JSONObject().put("content", original.text.trim())))
                else {
                    val files = original.files.map { file ->
                        uploaded[file.file] ?: api.upload(active.id, file).also { uploaded[file.file] = it }
                    }
                    api.send(active.id, original.text, original.quote?.id.orEmpty(), files, original.nonce)
                }
                if (epoch != started) return@action
                cacheSentPhotos(message, original.files, started)
                if (epoch != started) return@action
                original.files.forEach { uploaded.remove(it.file); it.file.delete() }
                val latest = drafts.remove(active.id) ?: original
                val next = if (latest.nonce == original.nonce) Draft() else Draft(text = latest.text)
                if (next.text.isNotEmpty()) drafts[active.id] = next
                if (current.active?.id == active.id) {
                    current = current.copy(draft = next)
                    val concurrentChange = beforeWrite != messageRevision || beforeEvents != api.messageEventRevision
                    messageRevision++
                    val confirmed = if (concurrentChange) readCurrentHistory(active) {
                        ChatMessage.from(api.call("GET", "messages/${message.id}"))
                    } else message
                    if (confirmed != null) current = current.copy(messages = mergeOlderPage(current.messages, listOf(confirmed)))
                }
            } finally { if (epoch == started) current = current.copy(sending = current.sending - active.id) }
        }
    }

    fun delete(message: ChatMessage) = action {
        val started = epoch
        val thread = current.active?.id ?: return@action
        if (current.messages.none { it.id == message.id && !it.deleted }) return@action
        clearNotice()
        api.call("DELETE", "messages/${message.id}")
        if (started == epoch && current.active?.id == thread) {
            messageRevision++
            forgetDeletedMessages(setOf(message.id))
            invalidateAttachmentCache(setOf(message.id))
        }
    }
    fun react(message: ChatMessage, emoji: String) = action {
        val user = current.user ?: return@action
        val thread = current.active ?: return@action
        val latest = current.messages.firstOrNull { it.id == message.id && !it.deleted } ?: return@action
        if (!reactingTo.add(message.id)) return@action
        val started = epoch
        try {
            api.setMessageReaction(message.id, emoji, remove = MessageReaction(emoji, user.id) in latest.reactions)
            if (started != epoch || current.active?.id != thread.id) return@action
            messageRevision++
            val updated = readCurrentHistory(thread) {
                ChatMessage.from(api.call("GET", "messages/${message.id}"))
            } ?: return@action
            if (started == epoch && current.active?.id == thread.id) {
                current = current.copy(messages = current.messages.map {
                    if (it.id == updated.id && !it.deleted && it.reactionsRevision <= updated.reactionsRevision)
                        it.copy(reactions = updated.reactions, reactionsRevision = updated.reactionsRevision)
                    else it
                })
            }
        } finally {
            reactingTo.remove(message.id)
        }
    }

    fun pin(message: ChatMessage) = action {
        val active = current.active?.id ?: return@action
        val started = epoch
        api.call(if (message.pinned) "DELETE" else "PUT", "messages/${message.id}/pin")
        if (started == epoch && current.active?.id == active) {
            messageRevision++
            current = current.copy(messages = current.messages.map {
                if (it.id == message.id && !it.deleted) it.copy(pinned = !message.pinned) else it
            })
        }
    }

    private fun cancelSearch(): Int {
        searchJob?.cancel()
        return ++searchRevision
    }

    fun search(query: String, media: Boolean, more: Boolean = false) {
        val active = current.active ?: return
        val page = if (media) Page.SharedMedia else Page.SearchMessages
        if (current.page != page || more && (current.searchCursor.isEmpty() || current.searching)) return
        val cursor = if (more) current.searchCursor else ""
        val revision = cancelSearch()
        if (!more) current = current.copy(search = emptyList(), searchCursor = "", searching = false)
        val term = query.trim()
        if (!media && term.length < 2) return
        current = current.copy(searching = true)
        searchJob = action {
            try {
                if (!media && !more) delay(180)
                val params = buildMap {
                    put("conversation_id", active.id)
                    if (media) put("has_attachments", "true") else put("q", term)
                    if (cursor.isNotEmpty()) put("cursor", cursor)
                }
                val result = api.call("GET", "messages/search", query = params)
                if (revision != searchRevision || current.active?.id != active.id) return@action
                val hits = result.items().map {
                    val files = it.items("attachment_summaries").map { file -> file.string("filename") }
                    SearchHit(it.getString("message_id"), it.string("excerpt").ifBlank { it.string("content") },
                        it.string("created_at"), files, it.optInt("attachment_count", files.size))
                }
                current = current.copy(search = (current.search + hits).distinctBy(SearchHit::id),
                    searchCursor = result.string("next_cursor"))
            } finally {
                if (revision == searchRevision) current = current.copy(searching = false)
            }
        }
    }

    // Null leaves the search placeholder in place when the attachment list is unavailable.
    suspend fun sharedAttachments(messageId: String): List<Attachment>? {
        val conversation = current.active?.id ?: return null
        val started = epoch
        current.messages.firstOrNull { it.id == messageId }?.let {
            return if (it.deleted) emptyList() else it.attachments
        }
        sharedAttachmentsCache.get(messageId)?.let { return it }
        return try {
            attachmentSlots.withPermit {
                val revision = attachmentRevision.value
                val message = api.call("GET", "messages/$messageId")
                if (epoch != started || current.active?.id != conversation ||
                    revision != attachmentRevision.value ||
                    message.string("direct_conversation_id") != conversation) return@withPermit null
                val original = ChatMessage.from(message)
                (if (original.deleted) emptyList() else original.attachments).also {
                    sharedAttachmentsCache.put(messageId, it)
                }
            }
        } catch (failure: CancellationException) { throw failure }
        catch (failure: HttpFailure) { if (failure.status == 404) emptyList() else null }
        catch (_: Exception) { null }
    }

    fun jump(id: String) {
        val active = current.active ?: return
        action {
            if (current.messages.none { it.id == id }) {
                val message = readCurrentHistory(active) {
                    ChatMessage.from(api.call("GET", "messages/$id"))
                } ?: return@action
                current = current.copy(messages = mergeOlderPage(current.messages, listOf(message)))
            }
            current = current.copy(searchTarget = id)
        }
    }

    fun finishJump(id: String) {
        if (current.searchTarget == id) current = current.copy(searchTarget = "")
    }

    fun refreshFriends(report: Boolean = true) {
        if (friendRefreshJob?.isActive == true || current.user == null) return
        friendRefreshJob = action(report) {
            val started = epoch
            val contacts = api.call("GET", "friends").items().mapNotNull { it.optJSONObject("user")?.let(Person::from) }
            val pending = api.call("GET", "friends/requests").items().filter { it.string("state") == "pending" }
            val requests = pending.filter { it.string("direction") == "incoming" }
                .map { FriendRequest(it.getString("id"), Person.from(it.getJSONObject("sender"))) }
            val outgoing = pending.filter { it.string("direction") == "outgoing" }
                .mapNotNull { it.optJSONObject("recipient")?.string("id") }.toSet()
            if (epoch == started) current = current.copy(contacts = contacts, requests = requests, pendingFriends = outgoing)
        }
    }

    fun respondToFriend(request: FriendRequest, accept: Boolean) = action {
        val started = epoch
        api.call("POST", "friends/requests/${request.id}/${if (accept) "accept" else "reject"}")
        if (started != epoch) return@action
        val contacts = if (accept) (current.contacts + request.sender).distinctBy(Person::id) else current.contacts
        current = current.copy(contacts = contacts, requests = current.requests.filterNot { it.id == request.id })
        friendRefreshJob?.cancel()
        friendRefreshJob = null
        refreshFriends()
    }

    private suspend fun resolveConversation(person: Person): Conversation {
        val existing = current.conversations.firstOrNull { it.person.id == person.id }
        return existing ?: api.call("POST", "direct-conversations",
            JSONObject().put("participant_id", person.id)).let { Conversation(it.getString("id"), person) }
    }

    private fun showChat(conversation: Conversation) {
        if (current.conversations.none { it.id == conversation.id })
            current = current.copy(conversations = listOf(conversation) + current.conversations)
        select(conversation)
        page(Page.Chats)
    }

    fun openConversation(person: Person) = action {
        val started = epoch
        val conversation = resolveConversation(person)
        if (started == epoch) showChat(conversation)
    }

    fun cancelShare() {
        shareJob?.cancel()
        shareJob = null
        current = current.copy(share = null, shareRecipient = null, shareError = "")
    }

    fun receiveShare(share: IncomingShare?) {
        cancelShare()
        closeMedia()
        notificationConversation = null
        current = current.copy(share = share,
            notice = if (share == null) "Share up to 10 readable files and 4,000 characters." else "")
    }

    fun shareWith(person: Person) {
        val share = current.share ?: return
        if (current.shareRecipient != null || current.user == null) return
        current = current.copy(shareRecipient = person.id, shareError = "")
        shareJob = viewModelScope.launch {
            val pending = ArrayList<StagedFile>()
            try {
                val chat = resolveConversation(person)
                if (current.share !== share) return@launch
                fun targetDraft() = if (chat.id == current.active?.id) current.draft else drafts[chat.id] ?: Draft()
                fun blocked(draft: Draft): String? = when {
                    chat.id in current.sending || chat.id in current.importing -> "This chat is busy. Try again in a moment."
                    draft.editing.isNotEmpty() || draft.files.any(StagedFile::recordedVoice) ->
                        "Finish your edit or voice message in this chat first."
                    draft.files.size + share.files.size > 10 -> "This draft would exceed 10 files."
                    combinedText(draft.text, share.text).length > 4000 -> "This draft would exceed 4,000 characters."
                    else -> null
                }
                blocked(targetDraft())?.let { current = current.copy(shareError = it); return@launch }
                for (uri in share.files) stageOne(uri, pending, externalShare = true)
                if (current.share !== share) return@launch
                val original = targetDraft()
                blocked(original)?.let { current = current.copy(shareError = it); return@launch }
                showChat(chat)
                draft(original.copy(text = combinedText(original.text, share.text),
                    files = original.files + pending, nonce = UUID.randomUUID().toString()))
                pending.clear()
                current = current.copy(share = null, shareRecipient = null)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                if (current.share === share) current = current.copy(shareError =
                    "Couldn’t open this share. Check the files and your connection.")
            } finally {
                pending.forEach { it.file.delete() }
                if (current.share === share) current = current.copy(shareRecipient = null)
            }
        }
    }

    private fun combinedText(existing: String, added: String) = when {
        added.isEmpty() -> existing
        existing.isEmpty() || existing.endsWith("\n") -> existing + added
        else -> "$existing\n$added"
    }

    fun findPeople(value: String) {
        if (current.page != Page.AddFriend) return
        val revision = cancelSearch()
        current = current.copy(friends = emptyList(), findingPeople = false)
        val term = value.trim()
        if (term.length < 2) return
        current = current.copy(findingPeople = true)
        searchJob = action {
            try {
                delay(250)
                val people = api.call("GET", "users/search", query = mapOf("q" to term)).items().map(Person::from)
                if (revision == searchRevision) current = current.copy(friends = people.filterNot { it.id == current.user?.id })
            } finally {
                if (revision == searchRevision) current = current.copy(findingPeople = false)
            }
        }
    }

    fun addFriend(person: Person) {
        if (person.id in current.pendingFriends || person.id in current.addingFriends) return
        val started = epoch
        current = current.copy(addingFriends = current.addingFriends + person.id)
        action {
            try {
                api.call("POST", "friends/requests", JSONObject().put("recipient_id", person.id))
                if (started == epoch) current = current.copy(notice = "Friend request sent.", pendingFriends = current.pendingFriends + person.id)
            } finally {
                if (started == epoch) current = current.copy(addingFriends = current.addingFriends - person.id)
            }
        }
    }

    private suspend fun cacheSentPhotos(message: ChatMessage, files: List<StagedFile>, started: Int) {
        val owner = current.user?.id ?: return
        val originals = files.associateBy { uploaded[it.file] }
        for (photo in message.attachments) {
            val original = originals[photo.id] ?: continue
            if (!photo.image || !photo.sha.equals(original.sha, ignoreCase = true)) continue
            val bitmap = withContext(Dispatchers.IO) { loadLocalPhoto(original.file, 1280) } ?: continue
            if (epoch != started) return
            previews.put("$owner/${photo.id}/local-image", bitmap)
        }
    }

    suspend fun attachmentPreview(item: Attachment, pixels: Int): Bitmap? {
        if (item.bytes <= 0) return null
        if (item.image) previews.get("${current.user?.id}/${item.id}/local-image")?.let { return it }
        val edge = ((pixels.coerceIn(128, 1280) + 127) / 128) * 128
        return when {
            item.image && item.bytes <= 32_000_000 -> preview(item.id, "image/$edge") { loadPhoto(item, edge) }
            item.video -> {
                val videoEdge = minOf(edge, 384)
                preview(item.id, "video/$videoEdge") {
                    api.readVideoPreview(item) { read -> decodeVideoPreview(item.bytes, videoEdge, read) }
                }
            }
            else -> null
        }
    }

    suspend fun avatar(id: String, edge: Int, square: Boolean = false): Bitmap? {
        val pixels = ((edge.coerceIn(64, 1280) + 63) / 64) * 64
        return preview(id, "profile/$pixels/$square") {
            val item = api.call("GET", "uploads/$id")
            val attachment = Attachment(id, item.string("filename"), item.string("detected_content_type"),
                item.optLong("actual_size"), item.string("checksum_sha256"))
            if (attachment.image && attachment.bytes in 1..16_000_000) loadPhoto(attachment, pixels, square) else null
        }
    }

    private suspend fun preview(id: String, kind: String, load: suspend () -> Bitmap?): Bitmap? {
        val user = current.user?.id ?: return null
        val key = "$user/$id/$kind"
        previews.get(key)?.let { return it }
        return try {
            if (id.isBlank() || id != UUID.fromString(id).toString()) return null
            previewSlots.withPermit {
                previews.get(key)?.let { return it }
                load()?.takeIf { current.user?.id == user }?.also { previews.put(key, it) }
            }
        } catch (failure: CancellationException) { throw failure }
        catch (_: Exception) { null }
    }

    private suspend fun loadPhoto(item: Attachment, edge: Int, square: Boolean = false): Bitmap =
        withContext(Dispatchers.IO) {
            val destination = File.createTempFile("preview-", ".part", context.cacheDir)
            try {
                api.download(item, destination)
                decodePhoto(destination, edge, square, requireWebp = item.genericWebp)
            } finally { destination.delete() }
        }

    fun open(file: Attachment) {
        closeMedia()
        if (file.video && current.user != null) {
            current = current.copy(media = MediaFile(file), notice = "")
            return
        }
        mediaJob = action {
            val owner = current.user?.id ?: return@action
            val folder = withContext(Dispatchers.IO) { ViewerFiles.directory(context.cacheDir) }
            require(file.id == UUID.fromString(file.id).toString())
            // The viewer owns its copy. Inline audio can keep using the checksum cache.
            val destination = File.createTempFile("viewer-", ".media", folder)
            try {
                if (file.audio) {
                    val cached = audioFile(file)
                    withContext(Dispatchers.IO) { cached.copyTo(destination, overwrite = true) }
                } else {
                    api.download(file, destination)
                }
                if (current.user?.id == owner) current = current.copy(media = MediaFile(file, destination), notice = "")
            } finally {
                if (current.media?.file != destination) destination.delete()
            }
        }
    }

    fun videoSource(file: Attachment): VideoRangeSource {
        require(current.user != null && file.video && file.bytes > 0 && file.id == UUID.fromString(file.id).toString())
        return api.videoSource(file)
    }

    suspend fun videoFile(file: Attachment): File {
        val owner = current.user?.id ?: throw IOException("Sign in to play the video.")
        val viewer = current.media?.takeIf { it.attachment == file }
            ?: throw CancellationException("This video is no longer open.")
        require(file.video && file.id == UUID.fromString(file.id).toString())
        viewer.file?.takeIf { it.isFile && it.length() == file.bytes && file.bytes > 0 }?.let { return it }
        val directory = withContext(Dispatchers.IO) { ViewerFiles.directory(context.cacheDir) }
        val target = File.createTempFile("viewer-", ".media", directory)
        try {
            api.download(file, target)
            if (current.media !== viewer || current.user?.id != owner)
                throw CancellationException("This video is no longer open.")
            current = current.copy(media = viewer.copy(file = target))
            viewer.file?.let(::releaseViewerFile)
            return target
        } finally {
            if (current.media?.file != target) target.delete()
        }
    }

    suspend fun audioFile(file: Attachment): File {
        val owner = current.user?.id ?: throw IOException("Sign in to play this recording.")
        require(file.audio && file.id == UUID.fromString(file.id).toString())
        val checksum = file.sha.lowercase()
        require(checksum.length == 64 && checksum.all { it in '0'..'9' || it in 'a'..'f' })
        val cached = withContext(Dispatchers.IO) {
            val directory = File(context.cacheDir, "media/$owner").apply { mkdirs() }
            val target = File(directory, "${file.id}-$checksum")
            target to (target.isFile && target.length() == file.bytes && file.bytes > 0)
        }
        val (target, available) = cached
        if (!available) api.download(file, target)
        if (file.legacyVoice) withContext(Dispatchers.IO) {
            val extractor = MediaExtractor()
            try {
                extractor.setDataSource(target.path)
                if (extractor.trackCount != 1 || extractor.getTrackFormat(0).getString(MediaFormat.KEY_MIME) != "audio/mp4a-latm")
                    throw IOException("This older voice message is not a supported recording.")
            } finally { extractor.release() }
        }
        return target
    }
    fun closeMedia() {
        mediaJob?.cancel()
        val file = current.media?.file
        current = current.copy(media = null, notice = "")
        file?.let(::releaseViewerFile)
    }
    private fun releaseViewerFile(file: File) {
        if (file !in mediaSaves) file.delete()
    }

    fun saveMedia(uri: Uri) {
        val media = current.media ?: return
        val file = media.file
        if (file == null) {
            saveAttachment(media.attachment, uri)
            return
        }
        action {
            val started = epoch
            mediaSaves[file] = (mediaSaves[file] ?: 0) + 1
            try {
                writeAttachment(file, uri)
                if (started == epoch) current = current.copy(notice = "Attachment saved.")
            } finally {
                val count = mediaSaves.getValue(file)
                if (count > 1) mediaSaves[file] = count - 1
                else {
                    mediaSaves.remove(file)
                    if (current.media?.file != file) releaseViewerFile(file)
                }
            }
        }
    }

    fun saveAttachment(file: Attachment, uri: Uri) = action {
        val owner = current.user?.id ?: return@action
        val destination = withContext(Dispatchers.IO) { File.createTempFile("attachment-save-", ".part", context.cacheDir) }
        try {
            api.download(file, destination)
            if (owner == current.user?.id) {
                writeAttachment(destination, uri)
                if (owner == current.user?.id) current = current.copy(notice = "Attachment saved.")
            }
        } finally {
            withContext(Dispatchers.IO + kotlinx.coroutines.NonCancellable) { destination.delete() }
        }
    }

    private suspend fun writeAttachment(file: File, uri: Uri) = withContext(Dispatchers.IO) {
        context.contentResolver.openOutputStream(uri, "wt")?.use { out ->
            file.inputStream().use { it.copyTo(out) }
        } ?: throw IOException("Could not save this file")
    }

    fun updateProfile(name: String, status: String, visibility: String, style: Int, primary: String, secondary: String) = action {
        val values = JSONObject().put("display_name", name.trim()).put("status_text", status.trim())
            .put("presence_preference", visibility).put("pill_style", style)
        if (primary.isNotBlank()) values.put("accent_color", primary)
        if (secondary.isNotBlank()) values.put("pill_secondary_color", secondary)
        val person = Person.from(api.call("PATCH", "users/me", values))
        current = current.copy(user = person, notice = "Profile saved.")
    }

    fun updatePhoto(uri: Uri, banner: Boolean) = action {
        val staged = stageOne(uri)
        try {
            val id = api.upload("", staged, "avatar")
            val field = if (banner) "banner_upload_id" else "avatar_upload_id"
            val person = Person.from(api.call("PATCH", "users/me", JSONObject().put(field, id)))
            current = current.copy(user = person, notice = "Profile photo saved.")
        } finally { staged.file.delete() }
    }

    fun changeTheme(theme: ThemeMode) {
        current = current.copy(theme = theme, legacyPalette = null)
        prefs.edit().putString("theme", theme.name).remove("legacyPalette").apply()
    }
    fun changeAccent(swatch: Int) {
        current = current.copy(swatches = swatch, legacyPalette = null)
        prefs.edit().putInt("swatches", swatch).remove("legacyPalette").apply()
    }
    fun setCaptureAudio(value: Boolean) {
        current = current.copy(captureAudio = value)
        prefs.edit().putBoolean("captureAudio", value).apply()
    }
    fun setVolume(value: Float, input: Boolean) {
        if (input) current = current.copy(inputVolume = value) else current = current.copy(volume = value)
        prefs.edit().putFloat(if (input) "inputVolume" else "volume", value).apply()
        val invite = current.call ?: return
        // The call can end between the slider release and this request; a volume
        // change must never throw into the Compose callback.
        action(report = false) {
            if (input) bridge("rtcInputGain", JSONObject().put("id", invite.id).put("percent", value))
            else bridge("rtcVolumes", JSONObject().put("id", invite.id).put("screen", value / 100f).put("voice", value / 100f))
        }
    }
    fun stopMicrophoneTest() = Unit

    fun startCall(conversation: Conversation) {
        if (current.call != null) return
        val id = UUID.randomUUID().toString()
        val started = epoch
        callMicrophone.request(id)
        // An outgoing call and a ringing invitation cannot share the screen or the
        // ringtone; hide and decline the invitation before starting.
        val ringing = current.incoming
        if (ringing != null) handledInvitation = ringing.id
        current = current.copy(incoming = null, call = CallInvite(id, conversation.id, current.user?.id.orEmpty(), "ringing"),
            callStatus = "Calling ${conversation.person.name}…")
        action {
            try {
                if (ringing != null) runCatching { api.callAction(ringing.conversation, ringing.id, "decline") }
                val call = api.callAction(conversation.id, id, "start")
                if (epoch != started || current.call?.id != id) return@action
                if (call.state == "accepted") join(call, started) else waitForCall(call, started)
            } catch (failure: Exception) {
                current.call?.takeIf { it.id == id }?.let {
                    discardCall(it, if (failure is HttpFailure && failure.status == 409) CallTone.Busy else null)
                }
                throw failure
            }
        }
    }

    fun answer(accept: Boolean) {
        val incoming = current.incoming ?: return
        val started = epoch
        handledInvitation = incoming.id
        val previous = if (accept) current.call?.takeIf { it.id != incoming.id } else null
        // One media owner at a time: end the active call before answering another,
        // otherwise its room, microphone and foreground service stay live orphaned.
        previous?.let(::discardCall)
        if (accept) callMicrophone.request(incoming.id)
        current = current.copy(incoming = null, call = if (accept) incoming else current.call)
        action {
            try {
                if (previous != null) runCatching { api.callAction(previous.conversation, previous.id, "end") }
                val answer = api.callAction(incoming.conversation, incoming.id, if (accept) "accept" else "decline")
                if (accept) join(answer, started)
            } catch (failure: Exception) {
                if (current.call?.id == incoming.id) discardCall(incoming)
                throw failure
            }
        }
    }

    private fun waitForCall(invite: CallInvite, started: Int) {
        callPoller?.cancel()
        callPoller = action {
            repeat(30) {
                delay(1800)
                if (current.call?.id != invite.id) return@action
                val state = api.callList().firstOrNull { it.id == invite.id }
                if (current.call?.id != invite.id || current.call?.state != "ringing") return@action
                if (state?.state == "accepted") {
                    action { join(state, started) }
                    return@action
                }
                if (state == null || state.state != "ringing") {
                    discardCall(invite, remoteCallEndTone(invite))
                    return@action
                }
            }
            finishCall(CallTone.Busy)
        }
    }

    private suspend fun join(invite: CallInvite, started: Int) {
        if (current.call?.id != invite.id || epoch != started || callJoining == invite.id || current.connected) return
        callJoining = invite.id
        try {
            current = current.copy(call = invite, callStatus = "Connecting…")
            val codecs = JSONArray(calls.request("rtcCodecs", ""))
            val grant = api.mediaToken(invite.conversation, codecs)
            if (current.call?.id != invite.id || epoch != started) return
            check(foreground) { "Open Flint to join the call." }
            val serverUrl = grant.getString("server_url")
            if (!isTrustedMediaOrigin(serverUrl, BuildConfig.MEDIA_ORIGIN)) throw IOException("Untrusted media server")
            val origin = Uri.parse(serverUrl)
            val phoneMic = calls.phoneMicId()
            val enableMic = callMicrophone.consume(invite.id, phoneMic != null)
            bridge("rtcConnect", JSONObject().put("id", invite.id).put("url", origin.toString())
                .put("token", grant.getString("participant_token")).put("microphone", enableMic)
                .put("device", phoneMic.orEmpty())
                .put("inputVolume", current.inputVolume))
            callPoller?.cancel()
            callPoller = action {
                while (current.call?.id == invite.id) {
                    delay(450)
                    val value = JSONObject(calls.request("rtcState", invite.id))
                    if (value.string("error") == "Call ended.") {
                        endCall()
                        break
                    }
                    val connected = value.optBoolean("connected")
                    current = current.copy(connected = connected, muted = !value.optBoolean("microphoneEnabled"),
                        camera = captureActive(value, "camera"), sharing = captureActive(value, "screen"),
                        callStatus = value.string("error").ifBlank { if (connected) "Connected" else "Connecting…" })
                }
            }
        } catch (failure: Exception) {
            if (current.call?.id == invite.id) discardCall(invite)
            throw failure
        } finally { if (callJoining == invite.id) callJoining = null }
    }

    private fun captureActive(value: JSONObject, source: String): Boolean =
        value.optJSONObject(source)?.string("phase") in setOf("active", "starting", "requested")

    private fun bridge(action: String, payload: JSONObject) {
        val result = calls.request(action, payload.toString())
        if (result.startsWith("ERROR:")) throw IOException(result.removePrefix("ERROR:"))
    }

    fun toggleMute() = action {
        val invite = current.call ?: return@action
        bridge("rtcMute", JSONObject().put("id", invite.id).put("muted", !current.muted))
    }
    fun switchCamera() = action {
        val invite = current.call ?: return@action
        val camera = JSONObject(calls.request("rtcState", invite.id)).optJSONObject("camera")
        if (camera?.string("phase") != "active") return@action
        bridge("rtcCameraSwitch", JSONObject().put("id", invite.id).put("generation", camera.getLong("generation")))
    }
    fun toggleVideo(camera: Boolean) = action {
        val invite = current.call ?: return@action
        val source = if (camera) "camera" else "screen"
        val value = JSONObject(calls.request("rtcState", invite.id)).optJSONObject(source)
        if (value?.string("phase") in setOf("active", "starting", "requested")) {
            bridge("rtcVideoStop", JSONObject().put("id", invite.id).put("source", source)
                .put("generation", value?.optLong("generation") ?: captureGeneration))
            return@action
        }
        captureGeneration = maxOf(captureGeneration, value?.optLong("generation") ?: 0L)
        val generation = ++captureGeneration
        bridge("rtcCaptureRequest", JSONObject().put("id", invite.id).put("source", source).put("generation", generation))
        bridge("rtcVideo", JSONObject().put("id", invite.id).put("camera", camera).put("generation", generation)
            .put("codec", "h264").put("resolution", if (camera) "1280x720" else "source")
            .put("fps", if (camera) 30 else SCREEN_SHARE_FPS)
            .put("bitrate", 5_000_000).put("captureAudio", current.captureAudio))
    }
    fun endCall() = finishCall(CallTone.End)

    private fun finishCall(tone: CallTone) {
        val invite = current.call ?: return
        discardCall(invite, tone)
        action { api.callAction(invite.conversation, invite.id, "end") }
    }

    private fun discardCall(invite: CallInvite, tone: CallTone? = null) {
        if (current.call?.id != invite.id) return
        callMicrophone.clear()
        callPoller?.cancel()
        calls.end(invite.id)
        current = current.copy(call = null, callStatus = "", connected = false, muted = true, camera = false, sharing = false)
        if (foreground && tone != null) sounds.signal(tone)
    }
}
