package dev.flint

import android.Manifest
import android.app.Application
import android.app.NotificationManager
import android.content.ComponentName
import android.content.Intent
import android.os.Build
import androidx.lifecycle.viewModelScope
import androidx.test.core.app.ApplicationProvider
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.net.InetAddress
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class RealtimeRecoveryTest {
    private enum class DelayedRequest { Older, Initial, Edit, RefreshAndSwitch }

    private val context get() = ApplicationProvider.getApplicationContext<Application>()
    private val user = Person("me", "fixture", "Fixture", "", "")
    private val peer = Person("peer", "peer", "Peer", "", "")
    private val chat = Conversation("room", peer)

    private class EmptySessions : SessionPersistence {
        override fun read() = ""
        override fun write(value: String) = Unit
        override fun clear() = Unit
    }

    private fun answer(body: String, status: Int = 200) = MockResponse().setResponseCode(status)
        .setHeader("Content-Type", "application/json").setBody(body)

    private fun startServer(): MockWebServer = MockWebServer().apply {
        start(InetAddress.getByName("127.0.0.1"), 0)
    }

    private suspend fun authenticated(server: MockWebServer): OrbitApi =
        OrbitApi(EmptySessions(), server.url("/api/v1/")).also {
            it.signIn("fixture", "fixture-only", false, false)
        }

    private suspend fun await(predicate: suspend () -> Boolean) = withTimeout(12_000) {
        while (!predicate()) delay(20)
    }

    @Test
    fun receivedAttachmentStaysUntilSharedDeleteSucceeds() = runBlocking {
        startServer().use { server ->
            server.enqueue(answer("""{"access_token":"fixture","expires_in":900}"""))
            server.enqueue(answer("""{"id":"me","username":"fixture"}"""))
            val api = authenticated(server)
            val attachment = Attachment("upload", "cat.webp", "application/octet-stream", 42, "")
            val incoming = ChatMessage("received", peer.id, "Caption", "", false, "", "",
                listOf(attachment), emptyList(), false)
            val model = withContext(Dispatchers.Main) {
                FlintModel(context, FlintState(restoring = false, user = user, active = chat,
                    messages = listOf(incoming)), api)
            }
            try {
                server.enqueue(answer("""{"error":{"code":"message_delete_denied","message":"Denied"}}""", 403))
                withContext(Dispatchers.Main) { model.delete(incoming).join() }
                assertEquals(incoming, model.state.value.messages.single())
                assertEquals("Denied", model.state.value.notice)
                server.enqueue(MockResponse().setResponseCode(204))
                withContext(Dispatchers.Main) { model.delete(incoming).join() }
                val result = model.state.value.messages.single()
                assertTrue(result.deleted)
                assertTrue(result.attachments.isEmpty())
                assertTrue(result.body.isEmpty())
                assertEquals(4, server.requestCount)
                val requests = List(4) { server.takeRequest() }.takeLast(2)
                assertTrue(requests.all { it.method == "DELETE" && it.path == "/api/v1/messages/received" })
            } finally { withContext(Dispatchers.Main) { model.viewModelScope.cancel() } }
        }
        Unit
    }

    @Test
    fun resyncRefreshesOlderLoadedRows() = exerciseHistory(recover = true)

    @Test
    fun deletingAnUnloadedOriginalEvictsItsCachedAttachment() = exerciseHistory(recover = false)

    @Test
    fun paginatingDoesNotDiscardAnAcknowledgedEdit() = exerciseHistory(recover = false, paginateDuringEdit = true)

    @Test
    fun delayedOlderPageDoesNotRestoreThePreEditBody() = verifyDelayedHistory(DelayedRequest.Older)

    @Test
    fun delayedOlderPageDoesNotResurrectAnUnloadedMessage() = verifyDelayedHistory(DelayedRequest.Older, remove = true)

    @Test
    fun delayedInitialPageDoesNotOverwriteRealtimeEdit() = verifyDelayedHistory(DelayedRequest.Initial)

    @Test
    fun delayedWriteResponseDoesNotOverwriteALaterEdit() = verifyDelayedHistory(DelayedRequest.Edit)

    @Test
    fun delayedRefreshCannotCommitAfterSwitchingConversations() = verifyDelayedHistory(DelayedRequest.RefreshAndSwitch)

    @Test
    fun continuousUnscopedMutationsLeavePaginationAvailableForRetry() = runBlocking {
        startServer().use { server ->
            val socket = CompletableDeferred<WebSocket>()
            val connection = AtomicReference<WebSocket>()
            val acks = ConcurrentHashMap<Long, CountDownLatch>()
            val attempts = AtomicInteger()
            val busy = AtomicBoolean(true)
            val conflicts = 3
            server.dispatcher = object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse {
                    val url = request.requestUrl!!
                    return when (url.encodedPath.removePrefix("/api/v1/")) {
                        "auth/login" -> answer("""{"access_token":"fixture","expires_in":900}""")
                        "users/me" -> answer("""{"id":"me","username":"fixture"}""")
                        "direct-conversations/room/messages" -> {
                            if (url.queryParameter("cursor") != "older") return answer(
                                """{"items":[{"id":"tail","created_at":"2026-01-01T10:01:00Z","content":"tail"}],
                                    "next_cursor":"older"}"""
                            )
                            val attempt = attempts.incrementAndGet()
                            val outdated = busy.get() && attempt <= conflicts
                            if (outdated) {
                                val ack = CountDownLatch(1)
                                acks[attempt.toLong()] = ack
                                connection.get().send("""{"type":"message.updated","sequence":$attempt,
                                    "data":{"message_id":"outside-$attempt"}}""")
                                if (!ack.await(8, TimeUnit.SECONDS)) return answer("{}", 503)
                            }
                            val body = if (outdated) "outdated" else "correct"
                            answer("""{"items":[{"id":"first","created_at":"2026-01-01T10:00:00Z","content":"$body"}]}""")
                        }
                        "realtime" -> MockResponse().withWebSocketUpgrade(object : WebSocketListener() {
                            override fun onOpen(webSocket: WebSocket, response: okhttp3.Response) {
                                connection.set(webSocket)
                                socket.complete(webSocket)
                            }
                            override fun onMessage(webSocket: WebSocket, text: String) {
                                val json = JSONObject(text)
                                if (json.optString("op") == "ack") acks.remove(json.optLong("sequence"))?.countDown()
                            }
                        })
                        else -> answer("""{"items":[]}""")
                    }
                }
            }
            val api = authenticated(server)
            val model = withContext(Dispatchers.Main) {
                FlintModel(context, FlintState(user = user, restoring = false, active = chat), api)
                    .also { it.setForeground(true) }
            }
            try {
                withTimeout(10_000) { socket.await() }
                withContext(Dispatchers.Main) { model.older() }
                await {
                    val state = model.state.value
                    !state.loadingHistory && (state.notice.contains("Try again") || attempts.get() > conflicts)
                }
                assertEquals(conflicts, attempts.get())
                assertEquals(listOf("tail"), model.state.value.messages.map(ChatMessage::id))
                assertEquals("older", model.state.value.older)
                assertTrue(model.state.value.notice.contains("Try again"))

                busy.set(false)
                withContext(Dispatchers.Main) { model.older() }
                await { !model.state.value.loadingHistory }
                assertEquals(conflicts + 1, attempts.get())
                assertEquals(listOf("correct", "tail"), model.state.value.messages.map(ChatMessage::body))
                assertEquals("", model.state.value.older)
            } finally {
                acks.values.forEach(CountDownLatch::countDown)
                withContext(Dispatchers.Main) { model.viewModelScope.cancel() }
            }
        }
        Unit
    }

    private fun verifyDelayedHistory(request: DelayedRequest, remove: Boolean = false) = runBlocking {
        startServer().use { server ->
            val socket = CompletableDeferred<WebSocket>()
            val snapshotTaken = CountDownLatch(1)
            val releaseSnapshot = CountDownLatch(1)
            val blockOnce = AtomicBoolean(true)
            val changed = AtomicBoolean(false)
            val switched = AtomicBoolean(false)
            val firstRoomReads = AtomicInteger()
            val initial = request == DelayedRequest.Initial
            val paginating = request == DelayedRequest.Older
            val switchConversation = request == DelayedRequest.RefreshAndSwitch
            val second = Conversation("second", peer)
            val created = "2026-01-01T10:00:00Z"
            val earlierEdit = "2026-01-01T10:10:00Z"
            val newerEdit = "2026-01-01T10:11:00Z"
            val tailTime = "2026-01-01T10:20:00Z"
            fun target(updated: Boolean): String {
                val model = JSONObject().put("id", "target").put("author_id", user.id)
                    .put("direct_conversation_id", chat.id).put("created_at", created)
                return when {
                    updated && remove -> model.put("deleted_at", newerEdit).put("content", JSONObject.NULL)
                    updated -> model.put("edited_at", newerEdit).put("content", "new")
                    else -> model.put("edited_at", earlierEdit).put("content", "old")
                }.toString()
            }
            fun tail(updated: Boolean) =
                """{"id":"tail","author_id":"peer","direct_conversation_id":"room","created_at":"$tailTime",
                    "content":"${if (updated) "event observed" else "tail"}"}"""
            fun delayed(body: String): MockResponse {
                snapshotTaken.countDown()
                return if (releaseSnapshot.await(15, TimeUnit.SECONDS)) answer(body) else answer("{}", 503)
            }
            server.dispatcher = object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse {
                    val url = request.requestUrl!!
                    val updated = changed.get()
                    return when (url.encodedPath.removePrefix("/api/v1/")) {
                        "auth/login" -> answer("""{"access_token":"fixture","expires_in":900}""")
                        "users/me" -> answer("""{"id":"me","username":"fixture"}""")
                        "direct-conversations/room/messages" -> when {
                            url.queryParameter("cursor") == "older" -> {
                                val body = """{"items":[${target(updated)}]}"""
                                if (paginating && blockOnce.getAndSet(false)) delayed(body) else answer(body)
                            }
                            else -> {
                                firstRoomReads.incrementAndGet()
                                val rows = if (paginating) tail(updated) else "${target(updated)},${tail(updated)}"
                                val body = """{"items":[$rows],"next_cursor":"older"}"""
                                if ((initial || switchConversation && updated) && blockOnce.getAndSet(false)) delayed(body)
                                else answer(body)
                            }
                        }
                        "direct-conversations/second/messages" ->
                            answer("""{"items":[{"id":"second","created_at":"$created",
                                "content":"${if (switched.get()) "after switch" else "second room"}"}]}""")
                        "messages/target" -> if (request.method == "PATCH") delayed(target(false)) else answer(target(updated))
                        "realtime" -> MockResponse().withWebSocketUpgrade(object : WebSocketListener() {
                            override fun onOpen(webSocket: WebSocket, response: okhttp3.Response) {
                                socket.complete(webSocket)
                            }
                        })
                        else -> answer("""{"items":[]}""")
                    }
                }
            }
            val api = authenticated(server)
            val model = withContext(Dispatchers.Main) {
                FlintModel(context, FlintState(user = user, restoring = false, active = if (initial) null else chat), api)
                    .also { it.setForeground(true) }
            }
            try {
                val connection = withTimeout(10_000) { socket.await() }
                withContext(Dispatchers.Main) {
                    when (request) {
                        DelayedRequest.Initial -> model.select(chat)
                        DelayedRequest.Edit -> {
                            model.edit(model.state.value.messages.first { it.id == "target" })
                            model.type("old")
                            model.send()
                        }
                        DelayedRequest.Older -> model.older()
                        DelayedRequest.RefreshAndSwitch -> Unit
                    }
                }
                if (!switchConversation)
                    assertTrue("The older snapshot must be obtained before the event", snapshotTaken.await(10, TimeUnit.SECONDS))
                changed.set(true)
                val type = if (remove) "message.deleted" else "message.updated"
                val timestamp = if (remove) "deleted_at" else "edited_at"
                assertTrue(connection.send("""{"type":"$type","sequence":1,
                    "data":{"message_id":"target","content":"new","$timestamp":"$newerEdit"}}"""))
                if (switchConversation) {
                    assertTrue("The realtime refresh must be awaiting the first room", snapshotTaken.await(10, TimeUnit.SECONDS))
                    withContext(Dispatchers.Main) { model.select(second) }
                    await { model.state.value.messages.singleOrNull()?.body == "second room" && !model.state.value.loadingHistory }
                    switched.set(true)
                    releaseSnapshot.countDown()
                    assertTrue(connection.send("""{"type":"message.created","sequence":2,"data":{"message_id":"second"}}"""))
                    await { model.state.value.messages.singleOrNull()?.body == "after switch" }
                    assertEquals(second, model.state.value.active)
                    assertEquals(2, firstRoomReads.get())
                    return@use
                }
                await { model.state.value.messages.any { it.id == "tail" && it.body == "event observed" } }
                releaseSnapshot.countDown()
                await { !model.state.value.loadingHistory && !model.state.value.sendingHere }
                val result = model.state.value.messages.single { it.id == "target" }
                assertEquals(remove, result.deleted)
                assertEquals(if (remove) "" else "new", result.body)
            } finally {
                releaseSnapshot.countDown()
                withContext(Dispatchers.Main) { model.viewModelScope.cancel() }
            }
        }
        Unit
    }

    private fun exerciseHistory(recover: Boolean, paginateDuringEdit: Boolean = false) = runBlocking {
        startServer().use { server ->
            val socket = CompletableDeferred<WebSocket>()
            val changed = AtomicBoolean(false)
            val transientFailure = AtomicBoolean(true)
            val editReadStarted = CountDownLatch(1)
            val releaseEditRead = CountDownLatch(1)
            fun message(id: String, time: String, extra: String = "") =
                """{"id":"$id","author_id":"peer","created_at":"$time","direct_conversation_id":"room",
                    "content":"${if (changed.get()) "new" else "old"}"$extra}"""
            val a = "2026-01-01T10:00:00Z"
            val b = "2026-01-01T10:01:00Z"
            val tail = "2026-01-01T10:03:00Z"
            server.dispatcher = object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse {
                    val path = request.requestUrl!!.encodedPath.removePrefix("/api/v1/")
                    return when (path) {
                        "auth/login" -> answer("""{"access_token":"fixture","expires_in":900}""")
                        "users/me" -> answer("""{"id":"me","username":"fixture"}""")
                        "direct-conversations/room/messages" -> when (request.requestUrl!!.queryParameter("cursor")) {
                            "older" -> if (paginateDuringEdit && changed.get()) {
                                answer("""{"items":[${message("oldest", "2026-01-01T09:00:00Z")}]}""")
                            } else answer("""{"items":[${message("a", a)},${message("b", b)}]}""")
                            else -> answer("""{"items":[${message("tail", tail)}],"next_cursor":"older"}""")
                        }
                        "messages/outside" -> when {
                            transientFailure.getAndSet(false) -> answer("{}", 503)
                            changed.get() -> answer("{}", 404)
                            else -> answer(message("outside", a,
                                ""","attachments":[{"upload_id":"image","filename":"fixture","content_type":"image/png"}]"""))
                        }
                        "messages/a" -> {
                            if (paginateDuringEdit && changed.get()) {
                                editReadStarted.countDown()
                                if (!releaseEditRead.await(12, TimeUnit.SECONDS)) return answer("{}", 503)
                            }
                            answer(message("a", a))
                        }
                        "messages/b" -> answer(message("b", b))
                        "realtime" -> MockResponse().withWebSocketUpgrade(object : WebSocketListener() {
                            override fun onOpen(webSocket: WebSocket, response: okhttp3.Response) {
                                socket.complete(webSocket)
                            }
                        })
                        else -> answer("""{"items":[]}""")
                    }
                }
            }
            val api = authenticated(server)
            fun row(id: String, time: String) = ChatMessage(id, peer.id, "old", time, false, "", "", emptyList(), emptyList(), false)
            val model = withContext(Dispatchers.Main) {
                FlintModel(context, FlintState(user = user, restoring = false, active = chat,
                    messages = listOf(row("a", a), row("b", b), row("tail", tail)), older = "older"), api).also {
                    it.setForeground(true)
                }
            }
            try {
                val connection = withTimeout(10_000) { socket.await() }
                assertNull(withContext(Dispatchers.Main) { model.sharedAttachments("outside") })
                assertEquals("image", withContext(Dispatchers.Main) { model.sharedAttachments("outside")?.single()?.id })
                changed.set(true)
                if (recover) {
                    connection.send("""{"type":"connection.resync_required","data":{"current_sequence":20}}""")
                    await { model.state.value.messages.filter { it.id != "tail" }.let { it.size == 2 && it.all { row -> row.body == "new" } } }
                    assertTrue(withContext(Dispatchers.Main) { model.sharedAttachments("outside")?.isEmpty() == true })
                } else if (paginateDuringEdit) {
                    connection.send("""{"type":"message.updated","sequence":1,"data":{"message_id":"a"}}""")
                    assertTrue(editReadStarted.await(10, TimeUnit.SECONDS))
                    withContext(Dispatchers.Main) { model.older() }
                    await { model.state.value.messages.any { it.id == "oldest" } }
                    releaseEditRead.countDown()
                    await { model.state.value.messages.any { it.id == "a" && it.body == "new" } }
                } else {
                    connection.send("""{"type":"message.deleted","sequence":1,"data":{"message_id":"outside"}}""")
                    await { withContext(Dispatchers.Main) { model.sharedAttachments("outside")?.isEmpty() == true } }
                }
                assertEquals(if (paginateDuringEdit) "" else "older", model.state.value.older)
            } finally {
                releaseEditRead.countDown()
                withContext(Dispatchers.Main) { model.viewModelScope.cancel() }
            }
        }
        Unit
    }

    @Test
    fun newCallAfterBackgroundingIsNotifiedAndAnswerCallsServer() = runBlocking {
        startServer().use { server ->
            val visibleInvite = AtomicReference("")
            val socket = CompletableDeferred<WebSocket>()
            val actions = kotlinx.coroutines.channels.Channel<JSONObject>(2)
            val connected = AtomicReference<WebSocket>()
            fun invitation(id: String) =
                """{"call_id":"$id","conversation_id":"room","caller_id":"peer","state":"ringing","expires_at":"2099-01-01T00:00:00Z"}"""
            server.dispatcher = object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse =
                    when (request.requestUrl!!.encodedPath.removePrefix("/api/v1/")) {
                        "auth/login" -> answer("""{"access_token":"fixture","expires_in":900}""")
                        "users/me" -> answer("""{"id":"me","username":"fixture"}""")
                        "media/direct-calls" -> answer("""{"items":[${visibleInvite.get().takeIf(String::isNotEmpty)?.let(::invitation).orEmpty()}]}""")
                        "media/direct-calls/room" -> {
                            actions.trySend(JSONObject(request.body.readUtf8()))
                            answer("{}", 409) // Stop before any device or room permission.
                        }
                        "realtime" -> MockResponse().withWebSocketUpgrade(object : WebSocketListener() {
                            override fun onOpen(webSocket: WebSocket, response: okhttp3.Response) {
                                connected.set(webSocket)
                                socket.complete(webSocket)
                            }
                        })
                        else -> answer("""{"items":[]}""")
                    }
            }
            val api = authenticated(server)
            if (Build.VERSION.SDK_INT >= 33) InstrumentationRegistry.getInstrumentation().uiAutomation
                .grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
            val manager = context.getSystemService(NotificationManager::class.java)
            val model = withContext(Dispatchers.Main) {
                FlintModel(context, FlintState(user = user, restoring = false), api).also { it.setForeground(true) }
            }
            try {
                val connection = withTimeout(10_000) { socket.await() }
                withContext(Dispatchers.Main) { model.setForeground(false) }
                assertNull(model.state.value.incoming)
                visibleInvite.set("late-fixture")
                assertTrue(connection.send("""{"type":"call.invited","sequence":1}"""))
                await { manager.activeNotifications.any { it.id == IncomingCallNotifier.ID } }
                val calls = manager.activeNotifications.single { it.id == IncomingCallNotifier.ID }
                assertEquals(listOf("Answer", "Decline"), calls.notification.actions.map { it.title.toString() })
                assertFalse(context.packageManager.getActivityInfo(
                    ComponentName(context, IncomingCallAnswerActivity::class.java), 0).exported)
                assertFalse(context.packageManager.getReceiverInfo(
                    ComponentName(context, IncomingCallDeclineReceiver::class.java), 0).exported)
                val instrumentation = InstrumentationRegistry.getInstrumentation()
                val activity = instrumentation.startActivitySync(Intent(context, FlintActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                try {
                    instrumentation.runOnMainSync { calls.notification.actions[0].actionIntent.send() }
                    withContext(Dispatchers.Main) { model.setForeground(true) }
                    val received = withTimeout(12_000) {
                        var action = actions.tryReceive().getOrNull()
                        while (action == null) {
                            withContext(Dispatchers.Main) { model.answerFromNotification() }
                            delay(20)
                            action = actions.tryReceive().getOrNull()
                        }
                        action
                    }
                    assertEquals("accept", received.getString("action"))
                    assertEquals("late-fixture", received.getString("call_id"))

                    withContext(Dispatchers.Main) { model.setForeground(false) }
                    visibleInvite.set("late-decline")
                    withTimeout(10_000) {
                        while (connected.get() === connection) delay(20)
                    }
                    assertTrue(connected.get().send("""{"type":"call.invited","sequence":2}"""))
                    await { model.state.value.incoming?.id == "late-decline" &&
                        manager.activeNotifications.any { it.id == IncomingCallNotifier.ID } }
                    manager.activeNotifications.single { it.id == IncomingCallNotifier.ID }
                        .notification.actions[1].actionIntent.send()
                    val declined = withTimeout(10_000) { actions.receive() }
                    assertEquals("decline", declined.getString("action"))
                    assertEquals("late-decline", declined.getString("call_id"))
                } finally {
                    instrumentation.runOnMainSync { activity.finishAndRemoveTask() }
                }
            } finally {
                withContext(Dispatchers.Main) { model.viewModelScope.cancel() }
                actions.close()
                connected.get()?.close(1000, null)
                manager.cancel(IncomingCallNotifier.ID)
            }
        }
        Unit
    }

    @Test
    fun recreatedVideoViewReusesItsVerifiedOwnedFile() = runBlocking {
        val file = File.createTempFile("flint-owned", ".media", context.cacheDir).apply { writeText("fixture") }
        val attachment = Attachment(UUID.randomUUID().toString(), "fixture.mp4", "video/mp4", file.length(), "")
        val model = withContext(Dispatchers.Main) {
            FlintModel(context, FlintState(user = user, restoring = false, media = MediaFile(attachment, file)))
        }
        try {
            withContext(Dispatchers.Main) {
                assertEquals(file, model.videoFile(attachment))
                assertEquals(file, model.videoFile(attachment))
                model.closeMedia()
            }
            assertFalse(file.exists())
        } finally {
            withContext(Dispatchers.Main) { model.viewModelScope.cancel() }
            file.delete()
        }
        Unit
    }
}
