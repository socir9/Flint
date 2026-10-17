package dev.flint

import org.junit.Assert.*
import org.junit.Test

class CallLifecycleTest {
    private fun active() = CallLifecycle().also { it.visibility(true); it.start("first"); assertTrue(it.acknowledge("first")) }
    @Test fun homeAndScreenLockPreserveForegroundAndMicrophoneIntent() {
        val call = active(); call.microphone("first", true); call.visibility(false)
        assertEquals(CallLifecycle.Phase.BackgroundActive, call.phase)
        assertTrue(call.foreground); assertFalse(call.muted)
        call.visibility(true)
        assertEquals(CallLifecycle.Phase.Active, call.phase); assertFalse(call.muted)
    }
    @Test fun mutedCallStaysMutedAcrossUiRecreation() {
        val call = active(); call.visibility(false); call.visibility(true)
        assertTrue(call.muted); assertTrue(call.foreground); assertEquals("first", call.id)
    }
    @Test fun startAndDelayedAcknowledgementCannotAcquireMicrophoneInBackground() {
        val call = CallLifecycle()
        try { call.start("first"); fail("background start") } catch (_: IllegalStateException) {}
        call.visibility(true); call.start("first"); call.visibility(false)
        assertFalse(call.acknowledge("first")); assertFalse(call.foreground)
    }
    @Test fun endInvalidatesPendingServiceAndOldNotificationCannotStopNextCall() {
        val call = active(); assertTrue(call.stop("first")); call.start("second")
        assertFalse(call.acknowledge("first")); assertFalse(call.stop("first"))
        assertTrue(call.acknowledge("second")); assertEquals("second", call.id)
        assertTrue(call.stop("second")); assertFalse(call.foreground); assertTrue(call.muted)
        assertEquals(CallLifecycle.Phase.Idle, call.phase)
    }
    @Test fun reconnectRequiresFreshUserUnmuteEvenWithServiceRunning() {
        val call = active(); call.microphone("first", true); call.visibility(false); call.reconnect("first")
        assertTrue(call.muted); assertTrue(call.foreground)
        call.reconnected("first"); assertTrue(call.muted)
    }
    @Test fun newProcessHasNoCallOrForegroundPermission() {
        val call = CallLifecycle(); assertEquals("", call.id); assertFalse(call.foreground)
        assertFalse(call.acknowledge("saved-session")); assertTrue(call.muted)
    }
    @Test fun repeatedCallsLeaveNoServiceLease() {
        val call = CallLifecycle(); call.visibility(true)
        repeat(100) { val id = "call-$it"; call.start(id); assertTrue(call.acknowledge(id)); assertTrue(call.stop(id)) }
        assertEquals(CallLifecycle.Phase.Idle, call.phase); assertFalse(call.foreground)
    }
}
