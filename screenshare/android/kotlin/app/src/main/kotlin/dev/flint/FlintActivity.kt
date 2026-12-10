package dev.flint

import android.content.Intent
import android.graphics.Color
import android.graphics.Rect
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.view.WindowInsets
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels

class FlintActivity : ComponentActivity() {
    private val model by viewModels<FlintModel>()
    private lateinit var calls: CallSession
    private var drawerEdge = false
    private var shareTicket: Pair<String, Long>? = null
    val isRtcPreviewVisible: Boolean
        get() = lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.RESUMED) &&
            model.state.value.let { it.page == Page.Home && it.call != null && it.media == null }

    private val capture = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        val ticket = shareTicket ?: return@registerForActivityResult
        shareTicket = null
        calls.bridge.screenResult(ticket.first, ticket.second, result.resultCode, result.data)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        super.onCreate(savedInstanceState)
        calls = CallSession.get(this)
        calls.attach(this)
        shareTicket = savedInstanceState?.getString("shareCall")?.let { it to savedInstanceState.getLong("shareGeneration") }
        window.decorView.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> updateDrawerRegion() }
        setContent { FlintApp(model, ::setDrawerEdge) }
        handleCallIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleCallIntent(intent)
    }

    private fun handleCallIntent(intent: Intent?) {
        if (intent?.action != IncomingCallNotifier.ACTION_DECLINE) return
        model.declineInvitation(intent.getStringExtra(IncomingCallNotifier.EXTRA_CALL_ID).orEmpty())
    }

    override fun onSaveInstanceState(outState: Bundle) {
        shareTicket?.let { (id, generation) ->
            outState.putString("shareCall", id)
            outState.putLong("shareGeneration", generation)
        }
        super.onSaveInstanceState(outState)
    }

    override fun onStart() { super.onStart(); calls.visibility(this, true); model.setForeground(true) }
    override fun onStop() { model.setForeground(false); calls.visibility(this, false); super.onStop() }
    override fun onDestroy() { calls.detach(this, isFinishing); super.onDestroy() }

    fun stopMicrophoneForCall() { model.stopMicrophoneTest() }

    fun requestRtcShare(id: String, generation: Long): Boolean {
        if (shareTicket != null) return false
        shareTicket = id to generation
        return try {
            capture.launch(getSystemService(MediaProjectionManager::class.java).createScreenCaptureIntent())
            true
        } catch (_: RuntimeException) {
            shareTicket = null
            false
        }
    }

    @Deprecated("Android permission callback used by the shared Android call engine")
    override fun onRequestPermissionsResult(code: Int, permissions: Array<String>, grants: IntArray) {
        super.onRequestPermissionsResult(code, permissions, grants)
        // Only the RECORD_AUDIO request (code 75 in RealtimeBridge) may resolve the
        // pending microphone wait; camera (74) and notifications (76) must not.
        if (code == 75) calls.bridge.microphonePermissionResult()
    }

    private fun setDrawerEdge(enabled: Boolean) {
        drawerEdge = enabled
        updateDrawerRegion()
    }

    private fun updateDrawerRegion() {
        if (Build.VERSION.SDK_INT < 29) return
        val view = window.decorView
        if (!drawerEdge || view.width == 0) {
            window.systemGestureExclusionRects = emptyList()
            return
        }
        val density = resources.displayMetrics.density
        val insets = view.rootWindowInsets
        @Suppress("DEPRECATION")
        val insetTop = if (Build.VERSION.SDK_INT >= 30) insets?.getInsets(WindowInsets.Type.statusBars())?.top
            else insets?.systemWindowInsetTop
        val top = (insetTop ?: 0) + (56 * density).toInt()
        val bottom = (top + (196 * density).toInt()).coerceAtMost(view.height)
        window.systemGestureExclusionRects = if (top < bottom)
            listOf(Rect(0, top, (DrawerEdgeWidth.value * density).toInt().coerceAtMost(view.width), bottom)) else emptyList()
    }
}
