package dev.flint

import android.Manifest
import android.app.Application
import android.app.NotificationManager
import android.content.Intent
import android.os.Build
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModelProvider
import androidx.test.core.app.ApplicationProvider
import androidx.test.platform.app.InstrumentationRegistry
import java.net.InetAddress
import java.time.Instant
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okhttp3.mockwebserver.Dispatcher
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.mockwebserver.RecordedRequest
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test

class MessageLifecycleTest {
    @Test
    fun rememberedSessionChecksUnreadAfterModelIsGone() = runBlocking {
        val endpoint = BuildConfig.API_BASE_URL.toHttpUrl()
        assumeTrue(BuildConfig.DEBUG && endpoint.host == "127.0.0.1" && endpoint.scheme == "http")
        val context = ApplicationProvider.getApplicationContext<Application>()
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        if (Build.VERSION.SDK_INT >= 33) instrumentation.uiAutomation
            .grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val manager = context.getSystemService(NotificationManager::class.java)
        val scheduler = context.getSystemService(android.app.job.JobScheduler::class.java)
        val alerts = MessageNotifier(context)
        val session = SessionStore(context)
        val api = OrbitApi(session)
        val now = Instant.now().plusSeconds(10)
        MockWebServer().use { server ->
            server.start(InetAddress.getByName("127.0.0.1"), endpoint.port)
            fun reply(json: String) = MockResponse().setBody(json)
            fun login() = reply("""{"access_token":"local","expires_in":900,"session":{"expires_at":"${now.plusSeconds(900)}"}}""")
                .addHeader("Set-Cookie", "orbitchat_refresh=fixture; Path=/; HttpOnly")
            server.enqueue(login())
            server.enqueue(reply("""{"id":"me"}"""))
            server.enqueue(login())
            server.enqueue(reply("""{"id":"me"}"""))
            server.enqueue(reply("""{"items":[{"id":"cold","last_activity_at":"$now","participants":[{"id":"peer","display_name":"Alex"}]}]}"""))
            server.enqueue(reply("""{"unread_count":1}"""))
            server.enqueue(reply("""{"items":[{"id":"cold-id","content":"While away","author_id":"peer","created_at":"$now"}]}"""))
            try {
                val user = api.signIn("fixture", "fixture-only", true, false)
                assertTrue("fixture session saved", session.read().isNotBlank())
                assertTrue("message channel enabled", MessageNotifier.enabled(context))
                withContext(Dispatchers.Main) {
                    MessageChecks.visibility(true)
                    assertTrue(MessageChecks.schedule(context, api, user.id, true))
                    MessageChecks.detach(context, api)
                    assertTrue(scheduler.getPendingJob(MessageChecks.JOB)!!.isPersisted)
                    MessageChecks.check(context)
                }
                assertTrue("login, restore and unread requests", server.requestCount >= 7)
                assertEquals(listOf("auth/login", "users/me", "auth/refresh", "users/me", "direct-conversations",
                    "direct-conversations/cold/read-state", "direct-conversations/cold/messages"),
                    List(7) { server.takeRequest().requestUrl!!.encodedPath.removePrefix(endpoint.encodedPath) })
                assertTrue("message alert accepted", MessageChecks.alreadyAlerted(context, "cold", "cold-id"))
                withTimeout(8_000) {
                    while (manager.activeNotifications.none { it.tag == "cold" }) delay(50)
                }
                val cold = manager.activeNotifications.single { it.tag == "cold" }.notification
                assertEquals("While away", cold.extras.getString(android.app.Notification.EXTRA_TEXT))
                assertEquals("Alex", cold.extras.getString(android.app.Notification.EXTRA_TITLE))
                assertFalse(manager.activeNotifications.any { it.id == 1803 })
            } finally {
                withContext(Dispatchers.Main) { MessageChecks.cancel(context) }
                alerts.cancel("cold")
                session.clear()
            }
        }
        Unit
    }

    @Test
    fun stoppedActivityShowsAnIncomingMessageAndCanDisableBackgroundMode() = runBlocking {
        val endpoint = BuildConfig.API_BASE_URL.toHttpUrl()
        // This scenario owns only the debug application's loopback endpoint.
        assumeTrue(BuildConfig.DEBUG && endpoint.host == "127.0.0.1" && endpoint.scheme == "http")
        val context = ApplicationProvider.getApplicationContext<Application>()
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        if (Build.VERSION.SDK_INT >= 33) instrumentation.uiAutomation
            .grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val manager = context.getSystemService(NotificationManager::class.java)
        val oldChannel = manager.getNotificationChannel(MessageNotifier.CHANNEL)
        val connected = CompletableDeferred<WebSocket>()
        val fallback = java.util.concurrent.atomic.AtomicReference<Instant?>(null)
        fun response(json: String, status: Int = 200) = MockResponse().setResponseCode(status)
            .setHeader("Content-Type", "application/json").setBody(json)
        MockWebServer().use { server ->
            server.dispatcher = object : Dispatcher() {
                override fun dispatch(request: RecordedRequest): MockResponse {
                    val path = request.requestUrl!!.encodedPath.removePrefix(endpoint.encodedPath)
                    if (path == "auth/login") return response("""{"access_token":"lifecycle-fixture","expires_in":900}""")
                    val authenticated = if (path == "realtime")
                        request.getHeader("Sec-WebSocket-Protocol") == "orbitchat.v1, orbitchat.token.lifecycle-fixture"
                    else request.getHeader("Authorization") == "Bearer lifecycle-fixture"
                    if (!authenticated) return response("{}", 401)
                    return when (path) {
                        "users/me" -> response("""{"id":"me","username":"fixture"}""")
                        "direct-conversations" -> fallback.get()?.let {
                            response("""{"items":[{"id":"missed","last_activity_at":"$it"},{"id":"read","last_activity_at":"$it"}]}""")
                        } ?: response("""{"items":[]}""")
                        "direct-conversations/missed/read-state" -> response("""{"unread_count":1}""")
                        "direct-conversations/read/read-state" -> response("""{"unread_count":0}""")
                        "direct-conversations/missed/messages" ->
                            response("""{"items":[{"id":"missed-id","author_id":"peer","created_at":"${fallback.get()}"}]}""")
                        "realtime" -> MockResponse().setHeader("Sec-WebSocket-Protocol", "orbitchat.v1")
                            .withWebSocketUpgrade(object : WebSocketListener() {
                            override fun onOpen(webSocket: WebSocket, response: okhttp3.Response) {
                                connected.complete(webSocket)
                            }
                        })
                        else -> response("""{"items":[]}""")
                    }
                }
            }
            server.start(InetAddress.getByName("127.0.0.1"), endpoint.port)
            val launch = Intent(context, FlintActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            val activity = instrumentation.startActivitySync(launch) as FlintActivity
            val model = withContext(Dispatchers.Main) { ViewModelProvider(activity)[FlintModel::class.java] }
            var connection: WebSocket? = null
            try {
                withContext(Dispatchers.Main) { model.signIn("fixture", "fixture-only", false, false) }
                val websocket = withTimeout(12_000) { connected.await() }
                connection = websocket
                val scheduler = context.getSystemService(android.app.job.JobScheduler::class.java)
                fun scheduled() = scheduler.getPendingJob(MessageChecks.JOB)
                fun noServiceNotice() = assertFalse(manager.activeNotifications.any { it.id == 1803 })
                assertTrue(model.backgroundMessages)
                assertFalse(model.keepChatConnected)
                assertNotNull(scheduled())
                assertFalse(scheduled()!!.isPersisted)
                withContext(Dispatchers.Main) { model.syncBackgroundMessages() }
                instrumentation.waitForIdleSync()
                noServiceNotice()
                withContext(Dispatchers.Main) { model.setKeepChatConnected(true) }
                withTimeout(15_000) {
                    while (manager.activeNotifications.none { it.id == MessageConnectionService.ID }) delay(50)
                }
                withContext(Dispatchers.Main) { model.setBackgroundMessages(false) }
                withTimeout(8_000) {
                    while (manager.activeNotifications.any { it.id == MessageConnectionService.ID }) delay(50)
                }
                withContext(Dispatchers.Main) { model.setKeepChatConnected(false) }
                assertNull(scheduled())
                withContext(Dispatchers.Main) { model.setBackgroundMessages(true) }
                assertNotNull(scheduled())
                withContext(Dispatchers.Main) { assertTrue(activity.moveTaskToBack(true)) }
                withTimeout(12_000) {
                    while (withContext(Dispatchers.Main) {
                        activity.lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
                    }) delay(25)
                }
                val now = Instant.now()
                assertTrue(websocket.send("""
                    {"type":"message.created","sequence":1,"occurred_at":"$now","data":{"message":{
                    "id":"test-message","content":"Hello there","author_id":"peer","direct_conversation_id":"test-chat","created_at":"$now"}}}
                """.trimIndent()))
                val posted = withTimeout(12_000) {
                    var item = manager.activeNotifications.firstOrNull { it.tag == "test-chat" }
                    while (item == null) {
                        delay(50)
                        item = manager.activeNotifications.firstOrNull { it.tag == "test-chat" }
                    }
                    item.notification
                }
                assertEquals("Hello there", posted.extras.getString(android.app.Notification.EXTRA_TEXT))
                val channel = manager.getNotificationChannel(posted.channelId)
                assertEquals(oldChannel?.importance ?: NotificationManager.IMPORTANCE_HIGH, channel.importance)
                // Force the actual Android job to recover an unread chat with no WebSocket event.
                fallback.set(Instant.now())
                val command = "cmd jobscheduler run -f ${context.packageName} ${MessageChecks.JOB}"
                android.os.ParcelFileDescriptor.AutoCloseInputStream(
                    instrumentation.uiAutomation.executeShellCommand(command)
                ).use { it.readBytes() }
                withTimeout(12_000) {
                    while (manager.activeNotifications.none { it.tag == "missed" }) delay(50)
                }
                val first = manager.activeNotifications.single { it.tag == "missed" }.postTime
                withContext(Dispatchers.Main) { MessageChecks.check(context) }
                assertEquals(first, manager.activeNotifications.single { it.tag == "missed" }.postTime)
                assertFalse(manager.activeNotifications.any { it.tag == "read" })
                noServiceNotice()
                withContext(Dispatchers.Main) { model.signOut() }
                assertNull(scheduled())
                noServiceNotice()
            } finally {
                withContext(Dispatchers.Main) {
                    model.setKeepChatConnected(false)
                    if (model.state.value.user != null) model.signOut()
                    activity.finishAndRemoveTask()
                }
                connection?.close(1000, null)
            }
        }
        Unit
    }
}
