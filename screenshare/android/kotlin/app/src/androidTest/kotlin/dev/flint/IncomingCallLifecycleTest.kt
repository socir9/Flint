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
import java.util.concurrent.atomic.AtomicBoolean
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
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Test

class IncomingCallLifecycleTest {
    @Test
    fun stoppedActivityReceivesAuthenticatedInvitationAndItsOwnModelAnswers() = runBlocking {
        val endpoint = BuildConfig.API_BASE_URL.toHttpUrl()
        // This scenario owns only the debug application's loopback endpoint.
        assumeTrue(BuildConfig.DEBUG && endpoint.host == "127.0.0.1" && endpoint.scheme == "http")
        val context = ApplicationProvider.getApplicationContext<Application>()
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        if (Build.VERSION.SDK_INT >= 33) instrumentation.uiAutomation
            .grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val connected = CompletableDeferred<WebSocket>()
        val accepted = CompletableDeferred<JSONObject>()
        val ringing = AtomicBoolean(false)
        val expiresAt = Instant.now().plusSeconds(120)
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
                        "media/direct-calls" -> if (!ringing.get()) response("""{"items":[]}""")
                            else response("""{"items":[{"call_id":"late","conversation_id":"room","caller_id":"peer","state":"ringing","expires_at":"$expiresAt"}]}""")
                        "media/direct-calls/room" -> {
                            accepted.complete(JSONObject(request.body.readUtf8()))
                            response("{}", 409) // Verify the action without starting camera, microphone or LiveKit.
                        }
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
            val manager = context.getSystemService(NotificationManager::class.java)
            val launch = Intent(context, FlintActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            val activity = instrumentation.startActivitySync(launch) as FlintActivity
            val model = withContext(Dispatchers.Main) { ViewModelProvider(activity)[FlintModel::class.java] }
            var connection: WebSocket? = null
            try {
                withContext(Dispatchers.Main) { model.signIn("fixture", "fixture-only", false, false) }
                val websocket = withTimeout(12_000) { connected.await() }
                connection = websocket
                withContext(Dispatchers.Main) { assertTrue(activity.moveTaskToBack(true)) }
                withTimeout(12_000) {
                    while (withContext(Dispatchers.Main) {
                        activity.lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
                    }) delay(25)
                }
                assertNull(model.state.value.incoming)
                ringing.set(true)
                assertTrue(websocket.send("""{"type":"call.state_changed","sequence":1,"data":{"call_id":"late"}}"""))
                val notification = withTimeout(12_000) {
                    var found = manager.activeNotifications.firstOrNull { it.id == IncomingCallNotifier.ID }
                    while (found == null) {
                        delay(25)
                        found = manager.activeNotifications.firstOrNull { it.id == IncomingCallNotifier.ID }
                    }
                    found.notification
                }
                assertEquals("late", model.state.value.incoming?.id)
                val action = notification.actions.single { it.title == "Answer" }.actionIntent
                withContext(Dispatchers.Main) { context.startActivity(launch) }
                withTimeout(12_000) {
                    while (!withContext(Dispatchers.Main) {
                        activity.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
                    }) delay(25)
                }
                withContext(Dispatchers.Main) { action.send() }
                val request = withTimeout(12_000) { accepted.await() }
                assertEquals("accept", request.getString("action"))
                assertEquals("late", request.getString("call_id"))
            } finally {
                withContext(Dispatchers.Main) {
                    model.signOut()
                    activity.finishAndRemoveTask()
                }
                connection?.close(1000, null)
                manager.cancel(IncomingCallNotifier.ID)
            }
        }
        Unit
    }
}
