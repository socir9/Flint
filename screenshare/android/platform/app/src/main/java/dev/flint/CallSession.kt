package dev.flint

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.DisplayMetrics
import kotlinx.coroutines.*
import java.lang.ref.WeakReference

/** Exactly one in-memory Room owner per process. Nothing here restores a call from disk. */
class CallSession private constructor(override val applicationContext: Context) : RtcHost {
    companion object {
        @Volatile private var instance: CallSession? = null
        @JvmStatic @Synchronized fun get(context: Context): CallSession = instance
            ?: CallSession(context.applicationContext).also { instance = it; nativeSetSession(it) }
        @JvmStatic fun peek(): CallSession? = instance
        @JvmStatic private external fun nativeSetSession(owner: CallSession)
        @JvmStatic private external fun nativeEndCall(id: String)
    }
    val bridge = RealtimeBridge(this)
    internal val lifecycle = CallLifecycle()
    private var activity = WeakReference<FlintActivity>(null)
    private val main = Handler(Looper.getMainLooper())
    private var ready: CompletableDeferred<Unit>? = null
    private var service: CallForegroundService? = null
    private var requestedAt = 0L
    private val sessions = SessionStore(applicationContext)
    init {
        applicationContext.getSystemService(android.app.AppOpsManager::class.java).startWatchingMode(
            android.app.AppOpsManager.OPSTR_RECORD_AUDIO, applicationContext.packageName
        ) { _, packageName ->
            if (packageName == applicationContext.packageName && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                val old = lifecycle.id
                main.post { end(old) }
            }
        }
    }
    fun attach(value: FlintActivity) { activity = WeakReference(value); lifecycle.visibility(false) }
    fun visibility(value: FlintActivity, visible: Boolean) {
        if (activity.get() !== value) return
        lifecycle.visibility(visible)
        if (visible && lifecycle.id.isNotEmpty() && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED)
            end(lifecycle.id)
    }
    fun detach(value: FlintActivity, finishing: Boolean) {
        if (activity.get() !== value) return
        lifecycle.visibility(false); activity.clear()
        if (finishing) end(lifecycle.id)
    }
    override fun isRtcPreviewVisible() = activity.get()?.isRtcPreviewVisible == true
    override fun inputDevice(id: String): AudioDeviceInfo? = applicationContext.getSystemService(AudioManager::class.java)
        .getDevices(AudioManager.GET_DEVICES_INPUTS).firstOrNull { it.id.toString() == id }
    override fun checkSelfPermission(permission: String) = applicationContext.checkSelfPermission(permission)
    override fun requestPermissions(permissions: Array<String>, code: Int) {
        main.post { if (lifecycle.visible) activity.get()?.requestPermissions(permissions, code) }
    }
    override fun runOnUiThread(action: Runnable) { main.post(action) }
    override fun stopMicrophoneForCall() { activity.get()?.stopMicrophoneForCall() }
    override fun requestRtcShare(id: String, generation: Long) = lifecycle.visible && activity.get()?.requestRtcShare(id, generation) == true
    override fun displayMetrics(): DisplayMetrics {
        val display = applicationContext.getSystemService(android.hardware.display.DisplayManager::class.java)
            .getDisplay(android.view.Display.DEFAULT_DISPLAY)
        return if (display == null) applicationContext.resources.displayMetrics
            else DisplayMetrics().also { display.getRealMetrics(it) }
    }
    override fun callStarting(id: String) {
        val old = lifecycle.id
        if (old.isNotEmpty()) callClosed(old)
        lifecycle.start(id)
    }
    override suspend fun requireForeground(id: String) {
        check(lifecycle.owns(id)) { "Call ended." }
        check(checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) { "Allow microphone access." }
        if (lifecycle.foreground) return
        check(lifecycle.visible) { "Return to Flint before starting the microphone service." }
        val pending = ready ?: CompletableDeferred<Unit>().also {
            ready = it; requestedAt = SystemClock.elapsedRealtime()
            try {
                applicationContext.startForegroundService(CallForegroundService.intent(applicationContext, id))
            } catch (failure: Exception) { it.completeExceptionally(failure) }
        }
        try {
            withTimeout(5_000) { pending.await() }
            check(lifecycle.owns(id) && lifecycle.foreground) { "Call ended before service acknowledgement." }
        } catch (failure: Exception) {
            if (lifecycle.owns(id)) end(id)
            throw failure
        }
    }
    fun serviceReady(id: String, value: CallForegroundService): Boolean {
        if (!lifecycle.acknowledge(id)) return false
        service = value; ready?.complete(Unit)
        android.util.Log.i("FlintCall", "foreground_ack_ms=${SystemClock.elapsedRealtime() - requestedAt}")
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED)
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 76)
        return true
    }
    fun serviceFailed(id: String) { if (lifecycle.owns(id)) { ready?.completeExceptionally(SecurityException("Microphone service unavailable")); end(id) } }
    fun serviceDestroyed(id: String, value: CallForegroundService) { if (service === value && lifecycle.owns(id)) end(id) }
    fun canStartService(id: String) = lifecycle.owns(id) && lifecycle.visible && ready != null &&
        checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
    override fun microphoneChanged(id: String, enabled: Boolean) {
        lifecycle.microphone(id, enabled)
        if (lifecycle.owns(id)) service?.update(id, !enabled)
    }
    override fun transportChanged(id: String, reconnecting: Boolean) {
        if (reconnecting) lifecycle.reconnect(id) else lifecycle.reconnected(id)
    }
    fun state(): org.json.JSONObject = org.json.JSONObject()
        .put("phase", lifecycle.phase.name).put("transport", lifecycle.transport.name)
        .put("foregroundServiceRunning", lifecycle.foreground).put("activityVisible", lifecycle.visible)
        .put("muted", lifecycle.muted)
    override fun callClosed(id: String) {
        if (!lifecycle.stop(id)) return
        ready?.cancel(); ready = null
        val old = service; service = null; old?.finish(id)
        // Never reenter Rust while a native rtc.cancel/session mutex is held.
        main.post { nativeEndCall(id) }
    }
    fun end(id: String) { if (lifecycle.owns(id)) bridge.closeIfOwned(id) }
    fun request(action: String, payload: String): String = try {
        when {
            action == "rtcState" -> org.json.JSONObject(bridge.request(action, payload)).also {
                if (lifecycle.owns(payload)) it.put("callLifecycle", state())
            }.toString()
            action.startsWith("rtc") -> bridge.request(action, payload)
            action == "audioRoute" -> bridge.selectInputDevice(payload)
            action == "files" -> applicationContext.filesDir.absolutePath
            action == "sessionRead" -> sessions.read()
            action == "sessionWrite" -> { sessions.write(payload); "OK" }
            action == "sessionClear" -> { val old = lifecycle.id; main.post { end(old) }; sessions.clear(); "OK" }
            else -> "ERROR:Unknown process service request."
        }
    } catch (failure: Exception) { "ERROR:${failure.javaClass.simpleName}: ${failure.message}" }
    fun frame(path: String, position: Long, width: Int, height: Int): ByteArray? =
        if (path == "rtc") bridge.frame() else bridge.localFrame()
}
