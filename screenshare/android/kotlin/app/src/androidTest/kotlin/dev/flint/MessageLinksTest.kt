package dev.flint

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.UriHandler
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.text.TextLayoutResult
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test

class MessageLinksTest {
    @get:Rule val compose = createComposeRule()

    @Test fun onlyWebAddressesAreInteractive() {
        val text = "Cześć 😊 (https://example.org/a_(b)).\nhttp://example.net/?x=1&y=2!"
        val opened = mutableListOf<String>()
        val handler = object : UriHandler {
            override fun openUri(uri: String) { opened += uri }
        }
        compose.setContent {
            CompositionLocalProvider(LocalUriHandler provides handler) {
                MessageBody(text, Color.Black, Color.White)
            }
        }
        val node = compose.onNodeWithText(text)
        val layout = mutableListOf<TextLayoutResult>()
        node.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layout) }
        val result = layout.single()
        fun tap(part: String) {
            val point = result.getBoundingBox(text.indexOf(part)).center
            node.performTouchInput { click(point) }
            compose.waitForIdle()
        }
        tap("Cześć")
        tap("example.org")
        tap("example.net")
        assertEquals(listOf("https://example.org/a_(b)", "http://example.net/?x=1&y=2"), opened)
    }

    @Test fun ignoresCredentialsSchemesAndDirectionOverrides() {
        val body = "javascript:x file:///a intent://a flint://friend/me https://host@elsewhere.org https://x/\u202eabc"
        val content = linkedMessage(body, Color.Blue) { fail() }
        assertEquals(body, content.text)
        assertTrue(content.getLinkAnnotations(0, content.length).isEmpty())
    }
}
