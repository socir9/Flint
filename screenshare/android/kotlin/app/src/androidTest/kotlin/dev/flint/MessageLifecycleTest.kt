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
                suspend fun serviceShown(expected: Boolean) = withTimeout(12_000) {
                    while (manager.activeNotifications.any { it.id == MessageConnectionService.ID } != expected) delay(50)
                }
                assertTrue(model.backgroundMessages)
                serviceShown(true)
                fun notice() = manager.activeNotifications.single { it.id == MessageConnectionService.ID }
                val initial = notice()
                assertEquals(MessageConnectionService.CHANNEL, initial.notification.channelId)
                assertNotEquals(MessageNotifier.CHANNEL, initial.notification.channelId)
                withContext(Dispatchers.Main) { model.syncBackgroundMessages() }
                instrumentation.waitForIdleSync()
                delay(500) // Allow a duplicate foreground notification to reach NotificationManager.
                assertEquals(initial.postTime, notice().postTime)
                withContext(Dispatchers.Main) { model.setBackgroundMessages(false) }
                serviceShown(false)
                withContext(Dispatchers.Main) { model.setBackgroundMessages(true) }
                serviceShown(true)
                withContext(Dispatchers.Main) { assertTrue(activity.moveTaskToBack(true)) }
                withTimeout(12_000) {
                    while (withContext(Dispatchers.Main) {
                        activity.lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
                    }) delay(25)
                }
                val now = Instant.now()
                assertTrue(websocket.send("""
                    {"type":"message.created","sequence":1,"occurred_at":"$now","data":{"message":{
                    "id":"test-message","author_id":"peer","direct_conversation_id":"test-chat","created_at":"$now"}}}
                """.trimIndent()))
                val posted = withTimeout(12_000) {
                    var item = manager.activeNotifications.firstOrNull { it.tag == "test-chat" }
                    while (item == null) {
                        delay(50)
                        item = manager.activeNotifications.firstOrNull { it.tag == "test-chat" }
                    }
                    item.notification
                }
                val channel = manager.getNotificationChannel(posted.channelId)
                assertEquals(oldChannel?.importance ?: NotificationManager.IMPORTANCE_HIGH, channel.importance)
                withContext(Dispatchers.Main) { model.signOut() }
                serviceShown(false)
            } finally {
                withContext(Dispatchers.Main) {
                    if (model.state.value.user != null) model.signOut()
                    activity.finishAndRemoveTask()
                }
                connection?.close(1000, null)
            }
        }
        Unit
    }
}
