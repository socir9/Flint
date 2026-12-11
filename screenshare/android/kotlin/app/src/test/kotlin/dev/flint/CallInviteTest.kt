package dev.flint

import java.time.Instant
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CallInviteTest {
    private val now = Instant.parse("2026-12-10T00:00:00Z")
    private fun invite(expires: String) = CallInvite("call", "conversation", "caller", "ringing", expires)

    @Test
    fun anInvitationExpiresAtItsDeadline() {
        assertFalse(invite("2026-12-10T00:00:30Z").expired(now))
        assertTrue(invite("2026-12-09T23:59:59Z").expired(now))
    }

    @Test
    fun aMissingOrMalformedDeadlineNeverExpires() {
        assertFalse(invite("").expired(now))
        assertFalse(invite("not-a-time").expired(now))
    }
}
