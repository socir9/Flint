package dev.flint

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CallSoundsTest {
    private val user = Person("me", "sam", "Sam", "", "")
    private val incoming = CallInvite("incoming", "chat", "peer", "ringing")
    private val outgoing = CallInvite("outgoing", "chat", user.id, "ringing")
    private val signedIn = FlintState(user = user, restoring = false)

    @Test
    fun ringsForIncomingAndOutgoingCallsWhileInForeground() {
        assertEquals(CallTone.Incoming, ringingCall(signedIn.copy(incoming = incoming), true)?.tone)
        assertEquals(CallTone.Outgoing, ringingCall(signedIn.copy(call = outgoing), true)?.tone)
        assertNull(ringingCall(signedIn.copy(incoming = incoming), false))
    }

    @Test
    fun stopsRingingWhenCallIsAnsweredOrConnected() {
        assertNull(ringingCall(signedIn.copy(incoming = incoming, call = incoming), true))
        assertNull(ringingCall(signedIn.copy(call = outgoing.copy(state = "accepted")), true))
        assertNull(ringingCall(signedIn.copy(call = outgoing, connected = true), true))
        assertNull(ringingCall(signedIn, true))
    }

    @Test
    fun unansweredAndConnectedCallsHaveDifferentEndingSounds() {
        assertEquals(CallTone.Busy, remoteCallEndTone(outgoing))
        assertEquals(CallTone.End, remoteCallEndTone(outgoing.copy(state = "accepted")))
    }
}
