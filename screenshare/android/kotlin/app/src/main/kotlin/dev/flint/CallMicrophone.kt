package dev.flint

import android.media.AudioDeviceInfo

/** Main-thread, one-shot consent tied to one explicit call action. Android's
 * RECORD_AUDIO and foreground service checks are enforced separately by the bridge. */
internal class CallMicrophone {
    private var requestedFor: String? = null

    fun request(call: String) {
        requestedFor = call
    }

    fun clear() {
        requestedFor = null
    }

    fun consume(call: String, hasPhoneMic: Boolean): Boolean {
        if (call.isBlank() || requestedFor != call) return false
        clear()
        return hasPhoneMic
    }
}

internal fun isPhoneMic(isSource: Boolean, type: Int): Boolean =
    isSource && type == AudioDeviceInfo.TYPE_BUILTIN_MIC
