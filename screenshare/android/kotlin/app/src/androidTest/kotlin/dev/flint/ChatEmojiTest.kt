package dev.flint

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatEmojiTest {
    @Test
    fun enlargesCompleteEmojiAndKeepsMixedTextInline() {
        for (body in listOf("🅱️", "🇸🇰", "👩🏽‍💻 👍", "7️⃣", "❤️"))
            assertTrue(body, isEmojiOnly(body))
        for (body in listOf("Sk 🇸🇰", "🅱️ hi", "7", "*", "  ", "🏽"))
            assertFalse(body, isEmojiOnly(body))
    }
}
