package dev.flint

import android.media.AudioDeviceInfo
import org.junit.Assert.*
import org.junit.Test

class CallMicrophoneTest {
    @Test fun onlyExplicitCallCanRequestInputOnce() {
        val intent = CallMicrophone()
        assertFalse(intent.consume("unsolicited", true))
        intent.request("outgoing")
        assertFalse(intent.consume("different", true))
        assertTrue(intent.consume("outgoing", true))
        assertFalse(intent.consume("outgoing", true))
        intent.request("accepted")
        intent.clear()
        assertFalse(intent.consume("accepted", true))
    }

    @Test fun missingPhoneInputDoesNotOpenAnotherMicrophone() {
        val intent = CallMicrophone()
        intent.request("accepted")
        assertFalse(intent.consume("accepted", false))
        assertFalse(intent.consume("accepted", true))
        assertTrue(isPhoneMic(true, AudioDeviceInfo.TYPE_BUILTIN_MIC))
        assertFalse(isPhoneMic(false, AudioDeviceInfo.TYPE_BUILTIN_MIC))
        assertFalse(isPhoneMic(true, AudioDeviceInfo.TYPE_BLUETOOTH_SCO))
        assertFalse(isPhoneMic(true, AudioDeviceInfo.TYPE_USB_HEADSET))
    }
}
