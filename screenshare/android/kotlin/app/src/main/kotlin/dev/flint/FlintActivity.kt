package dev.flint

import android.content.Intent
import android.content.pm.PackageManager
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
    private val alertPermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        model.syncBackgroundMessages()
    }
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
        if (savedInstanceState == null) handleLaunch(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        model.answerFromNotification()
        handleLaunch(intent)
    }

    private fun handleLaunch(intent: Intent) {
        if (intent.action == Intent.ACTION_SEND || intent.action == Intent.ACTION_SEND_MULTIPLE) {
            model.receiveShare(readShare(intent, packageName))
            return
        }
        openMessageNotification(intent)
        startTestTone(intent)
    }

    private fun openMessageNotification(intent: Intent?) {
        intent?.getStringExtra(MessageNotifier.CONVERSATION)?.let(model::openNotificationConversation)
    }

    private var tone: android.media.AudioTrack? = null

    /** Debug-only objective audio source: `--ei dev.flint.TONE 1000` loops a 1 kHz tone. */
    private fun startTestTone(intent: Intent?) {
        if (!BuildConfig.DEBUG || intent?.hasExtra("dev.flint.TONE") != true || tone != null) return
        val hz = intent.getIntExtra("dev.flint.TONE", 1000).coerceIn(100, 8000)
        val rate = 48000
        val samples = ShortArray(rate) { (Math.sin(2 * Math.PI * hz * it / rate) * 8000).toInt().toShort() }
        try {
            val track = android.media.AudioTrack.Builder()
                .setAudioAttributes(android.media.AudioAttributes.Builder()
                    .setUsage(android.media.AudioAttributes.USAGE_MEDIA)
                    .setContentType(android.media.AudioAttributes.CONTENT_TYPE_MUSIC).build())
                .setAudioFormat(android.media.AudioFormat.Builder()
                    .setEncoding(android.media.AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(rate)
                    .setChannelMask(android.media.AudioFormat.CHANNEL_OUT_MONO).build())
                .setTransferMode(android.media.AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(samples.size * 2).build()
            track.write(samples, 0, samples.size)
            track.setLoopPoints(0, samples.size, -1)
            track.play()
            tone = track
        } catch (_: Exception) { /* diagnostics only */ }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        shareTicket?.let { (id, generation) ->
            outState.putString("shareCall", id)
            outState.putLong("shareGeneration", generation)
        }
        super.onSaveInstanceState(outState)
    }

    override fun onStart() { super.onStart(); calls.visibility(this, true); model.setForeground(true) }
    override fun onResume() {
        super.onResume()
        if (model.state.value.user != null) {
            offerIncomingCallAlerts()
            model.syncBackgroundMessages()
        }
    }
    override fun onStop() { model.setForeground(false); calls.visibility(this, false); super.onStop() }
    override fun onDestroy() { tone?.release(); tone = null; calls.detach(this, isFinishing); super.onDestroy() }

    internal fun offerIncomingCallAlerts() {
        if (Build.VERSION.SDK_INT < 33 || !lifecycle.currentState.isAtLeast(androidx.lifecycle.Lifecycle.State.STARTED)) return
        val permission = android.Manifest.permission.POST_NOTIFICATIONS
        if (checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return
        val preferences = getSharedPreferences("appearance", MODE_PRIVATE)
        if (preferences.getBoolean("askedIncomingCallAlerts", false)) return
        preferences.edit().putBoolean("askedIncomingCallAlerts", true).apply()
        alertPermission.launch(permission)
    }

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
