package dev.flint

import android.content.Context
import android.media.AudioDeviceInfo
import android.util.DisplayMetrics

/** Process-owned RTC capabilities; implementations must not retain an Activity strongly. */
interface RtcHost {
    val applicationContext: Context
    fun isRtcPreviewVisible(): Boolean
    fun inputDevice(id: String): AudioDeviceInfo?
    fun checkSelfPermission(permission: String): Int
    fun requestPermissions(permissions: Array<String>, code: Int)
    fun runOnUiThread(action: Runnable)
    fun stopMicrophoneForCall()
    fun requestRtcShare(id: String, generation: Long): Boolean
    fun displayMetrics(): DisplayMetrics
    fun callStarting(id: String)
    suspend fun requireForeground(id: String)
    fun microphoneChanged(id: String, enabled: Boolean)
    fun transportChanged(id: String, reconnecting: Boolean)
    fun callClosed(id: String)
}
