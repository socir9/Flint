package dev.flint

import android.app.Application
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import org.junit.Rule
import org.junit.Test

/**
 * Reproducible chat-scale scenarios: 100, 1000 and 10000 messages.
 *
 * These are debug-build numbers from the x86_64 emulator (software GPU). They are
 * useful for before/after comparisons on the same AVD, not for release FPS claims.
 * Each scenario prints one `CHAT_SCALE` line to logcat/stdout.
 *
 * Note: after text input the soft IME shifts the Compose root up, so an item that
 * is composed at the very top of the list may be outside the window. The second
 * scroll therefore asserts existence, while the first (no IME) asserts display.
 */
class ChatScaleTest {
    @get:Rule val compose = createComposeRule()

    private val me = Person("me", "sam", "Sam", "", "")
    private val other = Person("peer", "lee", "Lee", "", "")
    private val thread = Conversation("thread", other)

    private fun history(count: Int) = (0 until count).map {
        ChatMessage("msg-$it", if (it % 2 == 0) other.id else me.id, "History item $it",
            "2026-01-01T10:00:00Z", false, "", "", emptyList(), emptyList(), false)
    }

    private fun typeTen(count: Int, where: String): Long {
        val started = System.nanoTime()
        repeat(10) { compose.onNode(hasSetTextAction()).performTextInput("x") }
        compose.waitForIdle()
        val elapsed = (System.nanoTime() - started) / 1_000_000
        println("CHAT_SCALE count=$count typing_$where=`$elapsed`")
        return elapsed
    }

    private fun scenario(count: Int) {
        val modelStarted = System.nanoTime()
        val model = FlintModel(ApplicationProvider.getApplicationContext<Application>(),
            FlintState(restoring = false, user = me, page = Page.Chats, conversations = listOf(thread),
                active = thread, messages = history(count)))
        val modelMs = (System.nanoTime() - modelStarted) / 1_000_000
        val contentStarted = System.nanoTime()
        compose.setContent { FlintApp(model) {} }
        val contentMs = (System.nanoTime() - contentStarted) / 1_000_000
        val idleStarted = System.nanoTime()
        compose.waitForIdle()
        val idleMs = (System.nanoTime() - idleStarted) / 1_000_000
        val firstFrame = modelMs + contentMs + idleMs
        compose.onNodeWithText("History item ${count - 1}").assertIsDisplayed()

        val scrollStarted = System.nanoTime()
        compose.onNodeWithTag("chat-message-list").performScrollToIndex(count - 1)
        compose.waitForIdle()
        val toOldest = (System.nanoTime() - scrollStarted) / 1_000_000
        compose.onNodeWithText("History item 0").assertIsDisplayed()
        val atOldest = typeTen(count, "at_oldest")

        val backStarted = System.nanoTime()
        compose.onNodeWithTag("chat-message-list").performScrollToIndex(0)
        compose.waitForIdle()
        val backToLatest = (System.nanoTime() - backStarted) / 1_000_000
        compose.onNodeWithText("History item ${count - 1}").assertExists()
        val atBottom = typeTen(count, "at_bottom")

        println("CHAT_SCALE count=$count model_ms=$modelMs set_content_ms=$contentMs wait_idle_ms=$idleMs " +
            "first_frame_ms=$firstFrame scroll_to_oldest_ms=$toOldest " +
            "scroll_back_ms=$backToLatest typing_at_oldest_ms=$atOldest typing_at_bottom_ms=$atBottom")
    }

    @Test fun hundredMessages() = scenario(100)
    @Test fun thousandMessages() = scenario(1000)
    @Test fun tenThousandMessages() = scenario(10000)
}
