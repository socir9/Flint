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
    // Bridge/JNI callers and Main service callbacks share this transaction boundary.
    // Lock order: RealtimeBridge -> ownership -> CallLifecycle. Never call outward
    // (Bridge, JNI, Android IPC or deferred continuations) while holding ownership.
    private val ownership = Any()
    internal val cleanupDiagnostics = CleanupDiagnostics()
    private class Pending(val requestedAt: Long) { val ready = CompletableDeferred<Unit>() }
    // Rust supplies a fresh connection UUID per start (also used by Service and
    // immutable PendingIntent). Reconnect keeps this owner; a new call replaces it.
    private class Owner(val id: String) {
        var pending: Pending? = null
        var service: CallForegroundService? = null
    }
    private data class Cleanup(val owner: Owner, val pending: Pending?, val service: CallForegroundService?)
    private var owner: Owner? = null
    // Read from the WebRTC render thread on every frame: WeakReference.get() is
    // thread-safe, so @Volatile visibility is enough and the ownership lock is not taken.
    @Volatile private var activity = WeakReference<FlintActivity>(null)
    private val main = Handler(Looper.getMainLooper())
    private val sessions = SessionStore(applicationContext)
    init {
        applicationContext.getSystemService(android.app.AppOpsManager::class.java).startWatchingMode(
            android.app.AppOpsManager.OPSTR_RECORD_AUDIO, applicationContext.packageName
        ) { _, packageName ->
            if (packageName == applicationContext.packageName && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                val old = synchronized(ownership) { owner }
                main.post { endOwner(old) }
            }
        }
    }
    fun attach(value: FlintActivity) = synchronized(ownership) {
        activity = WeakReference(value); lifecycle.visibility(false)
    }
    fun visibility(value: FlintActivity, visible: Boolean) {
        val current = synchronized(ownership) {
            if (activity.get() !== value) return
            lifecycle.visibility(visible)
            owner
        }
        if (visible && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED)
            endOwner(current)
    }
    fun detach(value: FlintActivity, finishing: Boolean) {
        val current = synchronized(ownership) {
            if (activity.get() !== value) return
            lifecycle.visibility(false); activity.clear()
            owner
        }
        if (finishing) endOwner(current)
    }
    private fun currentActivity() = synchronized(ownership) { activity.get() }
    override fun isRtcPreviewVisible() = activity.get()?.isRtcPreviewVisible == true
    override fun inputDevice(id: String): AudioDeviceInfo? = applicationContext.getSystemService(AudioManager::class.java)
        .getDevices(AudioManager.GET_DEVICES_INPUTS).firstOrNull { it.id.toString() == id }
    override fun checkSelfPermission(permission: String) = applicationContext.checkSelfPermission(permission)
    override fun requestPermissions(permissions: Array<String>, code: Int) {
        main.post {
            val target = synchronized(ownership) { if (lifecycle.visible) activity.get() else null }
            target?.requestPermissions(permissions, code)
        }
    }
    override fun runOnUiThread(action: Runnable) { main.post(action) }
    override fun stopMicrophoneForCall() { currentActivity()?.stopMicrophoneForCall() }
    override fun requestRtcShare(id: String, generation: Long): Boolean {
        val target = synchronized(ownership) { if (lifecycle.visible) activity.get() else null }
        return target?.requestRtcShare(id, generation) == true
    }
    override fun displayMetrics(): DisplayMetrics {
        val display = applicationContext.getSystemService(android.hardware.display.DisplayManager::class.java)
            .getDisplay(android.view.Display.DEFAULT_DISPLAY)
        return if (display == null) applicationContext.resources.displayMetrics
            else DisplayMetrics().also { display.getRealMetrics(it) }
    }
    override fun callStarting(id: String) {
        val old = synchronized(ownership) {
            check(id.isNotEmpty() && lifecycle.visible) { "Open Flint to start a call." }
            val cleanup = detachOwnerLocked()
            lifecycle.start(id)
            owner = Owner(id)
            cleanup
        }
        // Replacement must retire the old Bridge/Room before finish can run on
        // Main, including when this call arrived synchronously from JNI.
        cleanup(old, closeMedia = true)
    }
    override suspend fun requireForeground(id: String) {
        // Permission and clock calls are outside the transaction; admission is
        // revalidated under the lock, and Android rechecks permission at IPC.
        val permission = checkSelfPermission(Manifest.permission.RECORD_AUDIO)
        val now = SystemClock.elapsedRealtime()
        val current: Owner
        val pending: Pending
        val start: Boolean
        synchronized(ownership) {
            current = owner?.takeIf { it.id == id } ?: error("Call ended.")
            check(permission == PackageManager.PERMISSION_GRANTED) { "Allow microphone access." }
            if (lifecycle.foreground) return
            check(lifecycle.visible) { "Return to Flint before starting the microphone service." }
            start = current.pending == null
            pending = current.pending ?: Pending(now).also { current.pending = it }
        }
        if (start) {
            try {
                applicationContext.startForegroundService(CallForegroundService.intent(applicationContext, id))
            } catch (failure: Exception) { pending.ready.completeExceptionally(failure) }
        }
        try {
            withTimeout(5_000) { pending.ready.await() }
            synchronized(ownership) {
                check(owner === current && lifecycle.foreground) { "Call ended before service acknowledgement." }
            }
        } catch (failure: Exception) {
            endOwner(current)
            throw failure
        }
    }
    fun serviceReady(id: String, value: CallForegroundService): Boolean {
        val pending = synchronized(ownership) {
            val current = owner?.takeIf { it.id == id } ?: return false
            val waiting = current.pending ?: return false
            if (!lifecycle.acknowledge(id)) return false
            current.service = value
            current.pending = null
            waiting
        }
        // Completing a deferred may immediately reenter Bridge; only complete
        // this owner's captured ACK, even if replacement/close already won.
        pending.ready.complete(Unit)
        android.util.Log.i("FlintCall", "foreground_ack_ms=${SystemClock.elapsedRealtime() - pending.requestedAt}")
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED)
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 76)
        return true
    }
    fun serviceFailed(id: String) {
        val old = synchronized(ownership) {
            if (owner?.id != id) return
            detachOwnerLocked()
        }
        cleanup(old, SecurityException("Microphone service unavailable"), closeMedia = true)
    }
    fun serviceDestroyed(id: String, value: CallForegroundService) {
        val old = synchronized(ownership) {
            if (owner?.id != id || owner?.service !== value) return
            detachOwnerLocked()
        }
        cleanup(old, closeMedia = true)
    }
    fun canStartService(id: String): Boolean {
        val permission = checkSelfPermission(Manifest.permission.RECORD_AUDIO)
        return synchronized(ownership) {
            owner?.let { it.id == id && it.pending != null && lifecycle.visible } == true &&
                permission == PackageManager.PERMISSION_GRANTED
        }
    }
    override fun microphoneChanged(id: String, enabled: Boolean) {
        val service = synchronized(ownership) {
            lifecycle.microphone(id, enabled)
            owner?.takeIf { it.id == id }?.service
        }
        service?.update(id, !enabled)
    }
    override fun transportChanged(id: String, reconnecting: Boolean) = synchronized(ownership) {
        if (reconnecting) lifecycle.reconnect(id) else lifecycle.reconnected(id)
    }
    fun state(): org.json.JSONObject = state(null)!!
    private fun state(id: String?): org.json.JSONObject? {
        val values = synchronized(ownership) {
            if (id != null && owner?.id != id) return null
            listOf(lifecycle.phase.name, lifecycle.transport.name, lifecycle.foreground, lifecycle.visible, lifecycle.muted)
        }
        return org.json.JSONObject().put("phase", values[0]).put("transport", values[1])
            .put("foregroundServiceRunning", values[2]).put("activityVisible", values[3]).put("muted", values[4])
    }
    // Called only under ownership. Detached resources retain their original token
    // and are cleaned exactly once; they can never be taken from a newer owner.
    private fun detachOwnerLocked(): Cleanup? {
        val old = owner ?: return null
        lifecycle.stop(old.id)
        owner = null
        return Cleanup(old, old.pending, old.service).also { old.pending = null; old.service = null }
    }
    private fun cleanup(old: Cleanup?, failure: Exception? = null, closeMedia: Boolean = false) {
        if (old == null) return
        val finish = SdkCleanup(cleanupDiagnostics).step("owner.service.finish") { old.service?.finish(old.owner.id) }
            // Never synchronously reenter Rust while native rtc.cancel holds a mutex.
            .step("owner.native.end") { main.post { nativeEndCall(old.owner.id) } }
        SdkCleanup(cleanupDiagnostics)
            .step("owner.pending") {
                if (failure == null) old.pending?.ready?.cancel() else old.pending?.ready?.completeExceptionally(failure)
            }
            .step("owner.media") {
                try {
                    if (closeMedia) bridge.closeIfOwned(old.owner.id) { finish.run() } else finish.run()
                } catch (failure: Exception) { finish.run(); throw failure }
            }
            .run()
    }
    override fun callClosed(id: String) {
        val old = synchronized(ownership) {
            if (owner?.id != id) return
            detachOwnerLocked()
        }
        cleanup(old)
    }
    private fun endOwner(expected: Owner?) {
        val current = expected ?: return
        val old = synchronized(ownership) {
            if (owner !== current) return
            detachOwnerLocked()
        }
        cleanup(old, closeMedia = true)
    }
    fun end(id: String) {
        val current = synchronized(ownership) { owner?.takeIf { it.id == id } }
        endOwner(current)
    }
    fun request(action: String, payload: String): String = try {
        when {
            action == "rtcState" -> org.json.JSONObject(bridge.request(action, payload)).also {
                state(payload)?.let { snapshot -> it.put("callLifecycle", snapshot) }
            }.toString()
            action.startsWith("rtc") -> bridge.request(action, payload)
            action == "audioRoute" -> bridge.selectInputDevice(payload)
            action == "files" -> applicationContext.filesDir.absolutePath
            action == "sessionRead" -> sessions.read()
            action == "sessionWrite" -> { sessions.write(payload); "OK" }
            action == "sessionClear" -> {
                val old = synchronized(ownership) { owner }
                main.post { endOwner(old) }; sessions.clear(); "OK"
            }
            else -> "ERROR:Unknown process service request."
        }
    } catch (failure: Exception) { "ERROR:${failure.javaClass.simpleName}: ${failure.message}" }
    fun frame(path: String, position: Long, width: Int, height: Int): ByteArray? =
        if (path == "rtc") bridge.frame() else bridge.localFrame()
}
