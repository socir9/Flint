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
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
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
    fun resyncRefreshesOlderLoadedRows() = exerciseHistory(recover = true)

    @Test
    fun deletingAnUnloadedOriginalEvictsItsCachedAttachment() = exerciseHistory(recover = false)

    @Test
    fun paginatingDoesNotDiscardAnAcknowledgedEdit() = exerciseHistory(recover = false, paginateDuringEdit = true)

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
                assertNull(withContext(Dispatchers.Main) { model.sharedAttachments("outside") })
                assertEquals("image", withContext(Dispatchers.Main) { model.sharedAttachments("outside")?.single()?.id })
                val connection = withTimeout(10_000) { socket.await() }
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
