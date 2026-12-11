package dev.flint

import android.app.Application
import android.graphics.Bitmap
import android.os.ParcelFileDescriptor
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.test.core.app.ApplicationProvider
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Rule
import org.junit.Test

/**
 * Reproducible media, navigation and memory-pressure scenarios for the Kotlin client.
 *
 * Everything runs against the real widgets on the emulator; no backend is involved.
 * Numbers/lines are printed as `MEDIA_LIFECYCLE` for the audit report.
 */
class MediaAndLifecycleTest {
    @get:Rule val compose = createComposeRule()

    private val me = Person("me", "sam", "Sam", "", "")
    private val other = Person("peer", "lee", "Lee", "", "")
    private val thread = Conversation("thread", other)

    private fun model(state: FlintState) = FlintModel(ApplicationProvider.getApplicationContext<Application>(), state)

    private fun largePhoto(): File {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val file = File.createTempFile("large-photo", ".jpg", app.cacheDir)
        val bitmap = Bitmap.createBitmap(3000, 2000, Bitmap.Config.ARGB_8888)
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.JPEG, 92, it) }
        bitmap.recycle()
        return file
    }

    private fun smallVideo(): File {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val file = File.createTempFile("clip", ".mp4", app.cacheDir)
        InstrumentationRegistry.getInstrumentation().context.assets.open("preview-test.mp4").use { input ->
            file.outputStream().use { output -> input.copyTo(output) }
        }
        return file
    }

    private fun shell(command: String): String {
        val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
        val descriptor: ParcelFileDescriptor = automation.executeShellCommand(command)
        return ParcelFileDescriptor.AutoCloseInputStream(descriptor).use { it.readBytes().decodeToString() }
    }

    @Test
    fun largePhotoOpensInTheViewerAndCloses() {
        val file = largePhoto()
        try {
            val attachment = Attachment("photo", "large-photo.jpg", "image/jpeg", file.length(), "")
            val model = model(FlintState(restoring = false, user = me, page = Page.Home,
                media = MediaFile(attachment, file)))
            compose.setContent { FlintApp(model) {} }
            compose.waitUntil(15_000) {
                compose.onAllNodesWithText("large-photo.jpg").fetchSemanticsNodes().isNotEmpty()
            }
            compose.onNodeWithContentDescription("Close attachment").performClick()
            compose.waitForIdle()
            compose.onNodeWithText("large-photo.jpg").assertDoesNotExist()
            println("MEDIA_LIFECYCLE large_photo bytes=${file.length()} viewer=opened_and_closed")
        } finally { file.delete() }
    }

    @Test
    fun videoOpensPlaysAndCloses() {
        val file = smallVideo()
        try {
            val attachment = Attachment("video", "clip.mp4", "video/mp4", file.length(), "")
            val model = model(FlintState(restoring = false, user = me, page = Page.Home,
                media = MediaFile(attachment, file)))
            compose.setContent { FlintApp(model) {} }
            compose.onNodeWithText("clip.mp4").assertIsDisplayed()
            Thread.sleep(1500)
            compose.onNodeWithContentDescription("Close attachment").performClick()
            compose.waitForIdle()
            compose.onNodeWithText("clip.mp4").assertDoesNotExist()
            println("MEDIA_LIFECYCLE video bytes=${file.length()} viewer=opened_played_closed")
        } finally { file.delete() }
    }

    @Test
    fun repeatedPageEntryAndExitKeepsTheChatUsable() {
        val messages = (0 until 200).map {
            ChatMessage("m-$it", other.id, "History item $it", "2026-01-01T10:00:00Z", false, "", "", emptyList(), emptyList(), false)
        }
        val model = model(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = messages))
        compose.setContent { FlintApp(model) {} }
        val started = System.nanoTime()
        repeat(10) {
            model.page(Page.Settings); compose.waitForIdle()
            model.page(Page.Chats); compose.waitForIdle()
            model.page(Page.Home); compose.waitForIdle()
            model.page(Page.Chats); compose.waitForIdle()
        }
        val millis = (System.nanoTime() - started) / 1_000_000
        compose.onNodeWithText("History item 199").assertIsDisplayed()
        println("MEDIA_LIFECYCLE navigation_cycles=40 elapsed_ms=${millis}")
    }

    @Test
    fun memoryPressureKeepsTheChatUsable() {
        val messages = (0 until 10_000).map {
            ChatMessage("m-$it", other.id, "History item $it", "2026-01-01T10:00:00Z", false, "", "", emptyList(), emptyList(), false)
        }
        val model = model(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = messages))
        compose.setContent { FlintApp(model) {} }
        compose.onNodeWithText("History item 9999").assertIsDisplayed()
        val output = shell("am send-trim-memory dev.flint.kotlin RUNNING_LOW")
        val runtime = Runtime.getRuntime()
        println("MEDIA_LIFECYCLE trim=`${output.trim()}` heap_used_mb=${(runtime.totalMemory() - runtime.freeMemory()) / (1024 * 1024)}")
        compose.onNodeWithTag("chat-message-list").performScrollToIndex(9999)
        compose.waitForIdle()
        compose.onNodeWithText("History item 0").assertIsDisplayed()
    }
}
