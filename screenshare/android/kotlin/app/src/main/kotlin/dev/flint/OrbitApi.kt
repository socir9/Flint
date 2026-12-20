package dev.flint

import java.io.File
import java.io.IOException
import java.io.InputStream
import java.security.MessageDigest
import java.time.Instant
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import okhttp3.Call
import okhttp3.Cookie
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.asRequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONArray
import org.json.JSONObject

internal fun JSONObject.string(key: String) = if (isNull(key)) "" else optString(key)
internal fun JSONObject.items(key: String = "items"): List<JSONObject> {
    val array = optJSONArray(key) ?: return emptyList()
    return (0 until array.length()).mapNotNull(array::optJSONObject)
}

internal data class Person(
    val id: String, val username: String, val name: String, val presence: String, val avatar: String,
    val status: String = "", val visibility: String = "friends", val accent: String = "",
    val secondary: String = "", val pillStyle: Int = 0, val banner: String = ""
) {
    companion object {
        fun from(json: JSONObject) = Person(
            json.getString("id"), json.string("username"),
            json.string("display_name").ifBlank { json.string("username") },
            json.string("presence"), json.string("avatar_storage_id"), json.string("status_text"),
            json.string("presence_preference").ifBlank { "friends" }, json.string("accent_color"),
            json.string("pill_secondary_color"), json.optInt("pill_style"), json.string("banner_storage_id")
        )
    }
}
internal data class Conversation(val id: String, val person: Person)
internal data class Attachment(
    val id: String, val name: String, val type: String, val bytes: Long, val sha: String, val voiceDurationMs: Int? = null
) {
    // Older servers store WebP as a generic download. The decoder still verifies the bytes.
    val genericWebp get() = name.endsWith(".webp", ignoreCase = true) &&
        (type.isBlank() || type.substringBefore(';').trim().equals("application/octet-stream", ignoreCase = true))
    val image get() = type.startsWith("image/", ignoreCase = true) || genericWebp
    val legacyVoice get() = name.equals(LEGACY_VOICE_MESSAGE_NAME, ignoreCase = true) &&
        (type == "application/octet-stream" || type == "video/mp4" || type.startsWith("audio/"))
    val voiceMessage get() = voiceDurationMs != null || legacyVoice || name == VOICE_MESSAGE_NAME && type == VOICE_MIME
    val video get() = type.startsWith("video/") && !voiceMessage
    val audio get() = type.startsWith("audio/") || voiceMessage
    val playable get() = video || audio
    companion object {
        fun from(json: JSONObject) = Attachment(json.getString("upload_id"), json.getString("filename"),
            json.string("content_type"), json.optLong("size"), json.string("checksum_sha256"),
            json.optJSONObject("voice")?.optInt("duration_ms")?.takeIf { it > 0 })
    }
}
internal data class MessageReaction(val emoji: String, val userId: String)

internal data class ChatMessage(
    val id: String, val author: String, val body: String, val time: String, val edited: Boolean,
    val replyId: String, val quote: String, val attachments: List<Attachment>, val reactions: List<MessageReaction>,
    val deleted: Boolean, val pinned: Boolean = false, val editedAt: Instant? = null, val reactionsRevision: Long = 0
) {
    companion object {
        fun from(json: JSONObject) = ChatMessage(
            json.getString("id"), json.string("author_id"), json.string("content"), json.string("created_at"),
            !json.isNull("edited_at"), json.string("reply_to_id"),
            json.optJSONObject("reply")?.string("excerpt").orEmpty(),
            json.items("attachments").map(Attachment::from),
            json.items("reactions").mapNotNull {
                val emoji = it.string("emoji")
                if (emoji.isEmpty()) null else MessageReaction(emoji, it.string("user_id"))
            }, !json.isNull("deleted_at"), json.optBoolean("is_pinned"),
            json.string("edited_at").takeIf(String::isNotEmpty)?.let { runCatching { Instant.parse(it) }.getOrNull() },
            json.optLong("reactions_revision")
        )
    }
}
internal data class MessagePage(val messages: List<ChatMessage>, val cursor: String)
internal data class StagedFile(val file: File, val name: String, val type: String, val sha: String, val recordedVoice: Boolean = false)
internal data class CallInvite(val id: String, val conversation: String, val caller: String, val state: String,
    val expiresAt: String = "") {
    /** The server filters expired ringing calls; a shown invitation must not outlive its deadline. */
    fun expired(now: java.time.Instant = java.time.Instant.now()): Boolean =
        expiresAt.isNotBlank() && runCatching { java.time.Instant.parse(expiresAt) }.getOrNull()?.isBefore(now) == true
    companion object {
        fun from(json: JSONObject) = CallInvite(json.getString("call_id"), json.getString("conversation_id"),
            json.string("caller_id"), json.getString("state"), json.string("expires_at"))
    }
}
internal class HttpFailure(val status: Int, message: String) : IOException(message)

internal class OrbitApi(
    private val sessions: SessionPersistence,
    private val root: HttpUrl = BuildConfig.API_BASE_URL.toHttpUrl(),
    private val http: OkHttpClient = OkHttpClient.Builder()
        .followRedirects(false).followSslRedirects(false)
        .connectTimeout(12, TimeUnit.SECONDS).readTimeout(45, TimeUnit.SECONDS)
        .pingInterval(30, TimeUnit.SECONDS).build()
) {
    private data class Access(val token: String, val expires: Long)
    private val auth = Mutex()
    private val lastEvent = AtomicLong()
    private val socketEpoch = AtomicLong()
    private val typingSocket = AtomicReference<Pair<Long, WebSocket>?>()

    fun typing(chat: String, active: Boolean): Boolean {
        val (generation, socket) = typingSocket.get() ?: return false
        if (generation != socketEpoch.get()) return false
        return socket.send(typingCommand(chat, active).toString())
    }

    private val messageEvents = AtomicLong()
    val messageEventRevision get() = messageEvents.get()
    @Volatile private var access: Access? = null
    private var refresh: Cookie? = null
    private var remember = false
    private val json = "application/json".toMediaType()

    private fun endpoint(path: String, query: Map<String, String> = emptyMap()): HttpUrl =
        root.newBuilder().apply {
            path.trim('/').split('/').filter(String::isNotEmpty).forEach(::addPathSegment)
            query.forEach { (key, value) -> addQueryParameter(key, value) }
        }.build()

    private fun request(url: HttpUrl, token: String? = null): Request.Builder =
        Request.Builder().url(url).header("Origin", "orbitchat://app").apply {
            token?.let { header("Authorization", "Bearer $it") }
        }

    private fun responseJson(response: Response): JSONObject {
        val body = response.body
        val source = body?.source()
        if (source != null && source.request(2L * 1024 * 1024 + 1)) throw IOException("Response is too large")
        val text = source?.readUtf8().orEmpty()
        if (!response.isSuccessful) {
            val detail = runCatching { JSONObject(text).optJSONObject("error")?.string("message") }
                .getOrNull()?.trim()?.take(240)
            throw HttpFailure(response.code, detail?.ifBlank { null } ?: "Server request failed (${response.code})")
        }
        return if (text.isBlank()) JSONObject() else JSONObject(text)
    }

    private fun newAccess(response: Response): Access {
        val payload = responseJson(response)
        val next = Access(payload.getString("access_token"), Instant.now().epochSecond + payload.getLong("expires_in"))
        Cookie.parseAll(response.request.url, response.headers).firstOrNull {
            acceptsRefresh(it)
        }?.let { refresh = it }
        val expires = payload.optJSONObject("session")?.string("expires_at").orEmpty()
        if (remember && runCatching { Instant.parse(expires).isAfter(Instant.now()) }.getOrDefault(false)) {
            refresh?.let { cookie ->
                // Keep the Slint schema after token rotation so a forward rollback can still sign in.
                val value = JSONObject().put("cookies", JSONObject().put(cookie.name, cookie.toString()))
                    .put("expires", expires)
                runCatching { sessions.write(value.toString()) }
            }
        }
        return next.also { access = it }
    }

    private fun acceptsRefresh(cookie: Cookie): Boolean =
        cookie.name in refreshNames && cookie.hostOnly && (cookie.secure || !root.isHttps)

    private fun renew(): Access {
        val url = endpoint("auth/refresh")
        val cookie = refresh?.takeIf { it.matches(url) && it.expiresAt > System.currentTimeMillis() }
            ?: throw HttpFailure(401, "Please sign in again.")
        val req = request(url).header("Cookie", "${cookie.name}=${cookie.value}")
            .post(ByteArray(0).toRequestBody()).build()
        return http.newCall(req).execute().use(::newAccess)
    }

    private suspend fun token(rejected: String? = null): String = withContext(Dispatchers.IO) {
        auth.withLock {
            access?.takeIf { it.token != rejected && it.expires > Instant.now().epochSecond + 20 }
                ?.token ?: renew().token
        }
    }

    suspend fun signIn(username: String, password: String, rememberMe: Boolean, register: Boolean): Person {
        withContext(Dispatchers.IO) {
            auth.withLock {
                val url = endpoint(if (register) "auth/register" else "auth/login")
                val payload = JSONObject().put("username", username.trim()).put("password", password)
                    .put("device_name", "Flint Android")
                if (register) payload.put("display_name", username.trim())
                access = null
                lastEvent.set(0)
                socketEpoch.incrementAndGet()
                refresh = null
                sessions.clear()
                remember = rememberMe
                http.newCall(request(url).post(payload.toString().toRequestBody(json)).build())
                    .execute().use(::newAccess)
            }
        }
        return Person.from(call("GET", "users/me"))
    }

    suspend fun restore(): Person? {
        val saved = withContext(Dispatchers.IO) {
            auth.withLock {
                val raw = try { sessions.read() } catch (_: InvalidProtectedSession) {
                    sessions.clear()
                    return@withLock false
                }
                if (raw.isBlank()) return@withLock false
                val value = runCatching { JSONObject(raw) }.getOrElse {
                    // Readable but corrupt JSON is just as unrecoverable as an unreadable file.
                    sessions.clear()
                    return@withLock false
                }
                val old = value.optJSONObject("cookies")
                val header = value.string("refresh").ifBlank {
                    refreshNames.firstNotNullOfOrNull { name -> old?.string(name)?.takeIf(String::isNotBlank) }.orEmpty()
                }
                val expires = value.string("expires")
                if (expires.isNotBlank() && !runCatching { Instant.parse(expires).isAfter(Instant.now()) }.getOrDefault(false)) {
                    sessions.clear()
                    return@withLock false
                }
                val refreshUrl = endpoint("auth/refresh")
                refresh = Cookie.parse(refreshUrl, header)?.takeIf { acceptsRefresh(it) && it.matches(refreshUrl) }
                remember = refresh != null
                remember
            }
        }
        if (!saved) return null
        return try { Person.from(call("GET", "users/me")) } catch (error: HttpFailure) {
            if (error.status != 401) throw error
            signOut(false)
            null
        }
    }

    suspend fun signOut(revoke: Boolean = true) = withContext(Dispatchers.IO) {
        auth.withLock {
            val old = access
            val cookie = refresh
            access = null
            lastEvent.set(0)
            socketEpoch.incrementAndGet()
            refresh = null
            remember = false
            sessions.clear()
            if (revoke && (old != null || cookie != null)) {
                val url = endpoint("auth/logout")
                val req = request(url, old?.token).apply {
                    if (cookie?.matches(url) == true) header("Cookie", "${cookie.name}=${cookie.value}")
                }.post(ByteArray(0).toRequestBody()).build()
                runCatching { http.newCall(req).execute().close() }
            }
        }
    }

    suspend fun call(method: String, path: String, body: JSONObject? = null,
                     query: Map<String, String> = emptyMap(), idempotencyKey: String? = null): JSONObject {
        val url = endpoint(path, query)
        return authenticated { credential ->
            val requestBody = body?.toString()?.toRequestBody(json)
            val builder = request(url, credential)
            idempotencyKey?.let { builder.header("Idempotency-Key", it) }
            builder.method(method, requestBody ?: if (method in listOf("POST", "PUT", "PATCH")) ByteArray(0).toRequestBody() else null)
            http.newCall(builder.build()).execute().use(::responseJson)
        }
    }

    suspend fun setMessageReaction(id: String, emoji: String, remove: Boolean) {
        val path = "messages/$id/reactions"
        if (remove) call("DELETE", "$path/$emoji")
        else call("POST", path, JSONObject().put("emoji", emoji))
    }

    suspend fun registerPushToken(token: String) {
        call("POST", "users/me/push-subscriptions", JSONObject()
            .put("token", token).put("platform", "android"))
    }

    suspend fun unregisterPushToken(token: String) {
        call("DELETE", "users/me/push-subscriptions", JSONObject()
            .put("token", token).put("platform", "android"))
    }

    private suspend fun <T> authenticated(action: (String) -> T): T {
        val current = token()
        return try { withContext(Dispatchers.IO) { action(current) } }
        catch (failure: HttpFailure) {
            if (failure.status != 401) throw failure
            val renewed = token(current)
            withContext(Dispatchers.IO) { action(renewed) }
        }
    }

    suspend fun conversations(user: Person) = call("GET", "direct-conversations").items().mapNotNull { item ->
        item.items("participants").map(Person::from).firstOrNull { it.id != user.id }
            ?.let { Conversation(item.getString("id"), it) }
    }

    suspend fun messages(id: String, cursor: String = ""): MessagePage {
        val query = buildMap { put("limit", "50"); if (cursor.isNotEmpty()) put("cursor", cursor) }
        val value = call("GET", "direct-conversations/$id/messages", query = query)
        return MessagePage(value.items().map(ChatMessage::from).sortedBy(ChatMessage::time), value.string("next_cursor"))
    }

    suspend fun send(id: String, body: String, reply: String, files: List<String>, nonce: String): ChatMessage {
        val payload = JSONObject().put("client_nonce", nonce).put("attachment_ids", JSONArray(files))
        if (body.isNotBlank()) payload.put("content", body.trim())
        if (reply.isNotBlank()) payload.put("reply_to_id", reply)
        return ChatMessage.from(call("POST", "direct-conversations/$id/messages", payload, idempotencyKey = nonce))
    }

    suspend fun upload(conversation: String, staged: StagedFile, purpose: String = if (staged.recordedVoice) "voice_message" else "attachment"): String {
        val payload = JSONObject().put("purpose", purpose)
            .put("filename", staged.name).put("content_type", staged.type)
            .put("size", staged.file.length()).put("checksum_sha256", staged.sha)
        if (purpose != "avatar") payload.put("conversation_id", conversation)
        val prepared = call("POST", "uploads/prepare", payload)
        val id = prepared.getString("id")
        try {
            withContext(Dispatchers.IO) {
                val target = prepared.getString("upload_url").toHttpUrl()
                if (!isTrustedStorageOrigin(target, BuildConfig.STORAGE_ORIGIN))
                    throw IOException("Untrusted upload target")
                val fields = prepared.getJSONObject("upload_fields")
                val form = MultipartBody.Builder().setType(MultipartBody.FORM)
                fields.keys().forEach { key -> form.addFormDataPart(key, fields.getString(key)) }
                form.addFormDataPart("file", staged.name, staged.file.asRequestBody(staged.type.toMediaType()))
                http.newCall(Request.Builder().url(target).post(form.build()).build()).execute().use {
                    if (!it.isSuccessful) throw IOException("Storage upload failed (${it.code})")
                }
            }
            call("POST", "uploads/$id/complete", JSONObject())
            repeat(30) {
                when (call("GET", "uploads/$id").string("state")) {
                    "ready" -> return id
                    "rejected", "expired", "deleted" -> throw IOException("The attachment could not be verified")
                }
                kotlinx.coroutines.delay(750)
            }
            throw IOException("Attachment verification is still pending")
        } catch (failure: Exception) {
            if (failure !is kotlinx.coroutines.CancellationException)
                runCatching { call("DELETE", "uploads/$id") }
            throw failure
        }
    }

    suspend fun <T> readVideoPreview(file: Attachment, decode: ((Long, Int) -> ByteArray) -> T): T {
        val context = currentCoroutineContext()
        return authenticated { credential ->
            val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(12)
            decode { start, length ->
                if (!context.isActive || System.nanoTime() >= deadline) throw IOException("Video preview timed out")
                videoRange(file, credential, start, length, timeoutSeconds = 5)
            }
        }
    }

    fun videoSource(file: Attachment): VideoRangeSource {
        val closed = AtomicBoolean()
        val inFlight = AtomicReference<Call?>()
        return VideoRangeSource(file.bytes, blockSize = 256 * 1024, onClose = {
            closed.set(true)
            inFlight.getAndSet(null)?.cancel()
        }) { start, length ->
            runBlocking {
                authenticated { credential ->
                    videoRange(file, credential, start, length, timeoutSeconds = 15) { call ->
                        inFlight.set(call)
                        if (closed.get()) call?.cancel()
                    }
                }
            }
        }
    }

    private fun videoRange(
        file: Attachment, credential: String, start: Long, length: Int, timeoutSeconds: Long,
        onCall: (Call?) -> Unit = {}
    ): ByteArray {
        val end = start + length - 1
        val url = endpoint("uploads/${file.id}/content")
        val tag = file.sha.takeIf { it.matches(Regex("[a-fA-F0-9]{64}")) }
            ?.let { "\"sha256:${it.lowercase()}\"" }
        val request = request(url, credential).header("Range", "bytes=$start-$end")
            .header("Accept-Encoding", "identity").apply {
                if (tag != null) header("If-Range", tag)
            }.build()
        val call = http.newCall(request)
        call.timeout().timeout(timeoutSeconds, TimeUnit.SECONDS)
        onCall(call)
        try {
            return call.execute().use { response ->
                if (!response.isSuccessful) responseJson(response)
                if (response.code != 206 || response.header("Content-Range") != "bytes $start-$end/${file.bytes}" ||
                    (tag != null && response.header("ETag")?.let { it != tag } == true)) {
                    throw IOException("Video byte range was unavailable")
                }
                val source = response.body?.source() ?: throw IOException("Empty video range")
                val bytes = source.readByteArray(length.toLong())
                if (!source.exhausted()) throw IOException("Unexpected video range length")
                bytes
            }
        } finally {
            onCall(null)
        }
    }

    suspend fun download(file: Attachment, destination: File) = authenticated { credential ->
        val temporary = File.createTempFile("download-", ".part", destination.parentFile)
        try {
            val digest = MessageDigest.getInstance("SHA-256")
            http.newCall(request(endpoint("uploads/${file.id}/content"), credential).build()).execute().use {
                if (!it.isSuccessful) responseJson(it)
                val count = it.body?.byteStream()?.use { input ->
                    temporary.outputStream().use { output -> input.copyHashed(output, digest, file.bytes) }
                } ?: throw IOException("Empty download")
                if (count != file.bytes || !digest.digest().hex().equals(file.sha, ignoreCase = true))
                    throw IOException("Attachment failed verification")
            }
            try {
                java.nio.file.Files.move(temporary.toPath(), destination.toPath(),
                    java.nio.file.StandardCopyOption.REPLACE_EXISTING)
            } catch (_: java.nio.file.FileSystemException) { throw IOException("Cannot save attachment") }
        } finally { temporary.delete() }
    }

    suspend fun callList() = call("GET", "media/direct-calls").items().map(CallInvite::from)
    suspend fun callAction(conversation: String, id: String, action: String) =
        CallInvite.from(call("POST", "media/direct-calls/$conversation", JSONObject().put("call_id", id).put("action", action)))
    suspend fun mediaToken(conversation: String, codecs: JSONArray): JSONObject {
        val supported = (0 until codecs.length()).map(codecs::getString)
            .filter { it in setOf("h264", "h265", "av1", "vp8", "vp9") }.distinct()
        return call("POST", "media/token", JSONObject().put("resource_type", "direct_call")
            .put("resource_id", conversation).put("video_receive_codecs", JSONArray(supported))
            .put("publish_sources", JSONArray(listOf("microphone", "camera", "screen_share", "screen_share_audio"))))
    }

    fun events(): Flow<RealtimeEvent> = callbackFlow {
        val connection = socketEpoch.incrementAndGet()
        val credential = token()
        val path = endpoint("realtime", mapOf("after" to lastEvent.get().toString()))
        val socket = http.newWebSocket(request(path).header(
            "Sec-WebSocket-Protocol", "orbitchat.v1, orbitchat.token.$credential"
        ).build(), object : WebSocketListener() {
            override fun onMessage(webSocket: WebSocket, text: String) {
                if (socketEpoch.get() != connection) return
                if (text.length > 1024 * 1024) { webSocket.close(1009, "Event too large"); return }
                val event = runCatching { JSONObject(text) }.getOrNull() ?: return
                val type = event.string("type")
                if (BuildConfig.DEBUG) runCatching {
                    android.util.Log.d("FlintEvents", "realtime type=$type sequence=${event.optLong("sequence")}")
                }
                if (type == "connection.heartbeat") webSocket.send(JSONObject().put("op", "heartbeat").toString())
                val update = RealtimeEvent.from(event)
                // Fence in-flight REST reads before this event can queue behind a
                // history refresh or be acknowledged to the server.
                when (type) {
                    "message.updated", "message.deleted", "reaction.added", "reaction.removed",
                    "connection.resync_required" -> messageEvents.incrementAndGet()
                }
                if (update != null && trySend(update).isFailure) {
                    // Reconnect and refresh the loaded range instead of acknowledging a dropped update.
                    close(IOException("Realtime event queue closed or full"))
                    return
                }
                if (type == "connection.resync_required") {
                    lastEvent.set(event.optJSONObject("data")?.optLong("current_sequence") ?: 0)
                }
                val sequence = event.optLong("sequence")
                if (sequence > 0) {
                    lastEvent.accumulateAndGet(sequence, ::maxOf)
                    webSocket.send(JSONObject().put("op", "ack").put("sequence", sequence).toString())
                }
            }
            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) { close(t) }
            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                webSocket.close(1000, null)
                close()
            }
            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) { close() }
        })
        val binding = connection to socket
        typingSocket.updateAndGet { if (socketEpoch.get() == connection) binding else it }
        awaitClose {
            typingSocket.compareAndSet(binding, null)
            socketEpoch.compareAndSet(connection, connection + 1)
            socket.cancel()
        }
    }

    private companion object { val refreshNames = listOf("__Host-orbitchat_refresh", "orbitchat_refresh") }
}

internal fun ByteArray.hex() = joinToString("") { "%02x".format(it.toInt() and 255) }
internal fun InputStream.copyHashed(output: java.io.OutputStream, digest: MessageDigest, limit: Long): Long {
    val buffer = ByteArray(64 * 1024)
    var count = 0L
    while (true) {
        val read = read(buffer)
        if (read == -1) return count
        count += read
        if (count > limit) throw IOException("File exceeds its expected size")
        digest.update(buffer, 0, read)
        output.write(buffer, 0, read)
    }
}

/** A realtime event type plus the message it refers to, when the payload carries it. */
internal data class RealtimeEvent(
    val type: String,
    val messageId: String = "",
    val conversationId: String = "",
    val actorId: String = "",
    val occurredAt: String = "",
    val createdAt: String = "",
    val readAt: String = "",
    val expiresAt: String = "",
    val preview: String = ""
) {
    companion object {
        fun from(event: JSONObject): RealtimeEvent? {
            val type = event.string("type")
            val data = event.optJSONObject("data") ?: JSONObject()
            if (type == "connection.ready") return RealtimeEvent("connected")
            if (type == "connection.resync_required") return RealtimeEvent("resync")
            if (type == "typing.started" || type == "typing.stopped") return RealtimeEvent(
                type, conversationId = data.string("conversation_id"), actorId = data.string("user_id"),
                occurredAt = event.string("occurred_at"), expiresAt = data.string("expires_at")
            )
            if (type == "conversation.updated" && data.has("last_delivered_message_id")) return RealtimeEvent(
                "delivery.updated", data.string("last_delivered_message_id"),
                data.string("conversation_id"), data.string("user_id"), createdAt = data.string("created_at")
            )
            if (type == "read_state.updated") return RealtimeEvent(
                type, data.string("last_read_message_id"),
                data.string("scope").takeIf { it.startsWith("d:") }?.removePrefix("d:").orEmpty(),
                data.string("user_id"), createdAt = data.string("created_at"), readAt = data.string("last_read_at")
            )
            if (type == "message.created") {
                val message = data.optJSONObject("message") ?: JSONObject()
                // Incomplete snapshots must not break the socket or prevent history reconciliation.
                val preview = runCatching { ChatMessage.from(message) }.getOrNull()
                    ?.takeUnless { it.deleted }?.notificationPreview().orEmpty()
                return RealtimeEvent(type, data.string("message_id").ifBlank { message.string("id") },
                    message.string("direct_conversation_id"), message.string("author_id"), event.string("occurred_at"),
                    message.string("created_at"), preview = preview)
            }
            if (type.startsWith("message.") || type.startsWith("reaction.") || type.startsWith("call.") ||
                type.startsWith("conversation.") || type.startsWith("friend.") || type == "user.profile_updated") {
                val id = data.string("message_id").ifBlank { data.optJSONObject("message")?.string("id").orEmpty() }
                return RealtimeEvent(type, id)
            }
            return null
        }
    }
}
