package dev.flint

import android.graphics.Bitmap
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import java.io.File

class VideoAspectTest {
    @get:Rule val compose = createComposeRule()

    @Test fun portrait() = checkClip("preview-90x160.mp4", 9f / 16)
    @Test fun rotatedPortrait() = checkClip("preview-rotated.mp4", 9f / 16)
    @Test fun landscape() = checkClip("preview-test.mp4", 16f / 9)
    @Test fun square() = checkClip("preview-128x128.mp4", 1f)

    private fun checkClip(name: String, expected: Float) {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val video = instrumentation.context.assets.open(name).use { it.readBytes() }
        val thumbnail = checkNotNull(decodeVideoPreview(video.size.toLong(), 96) { start, count ->
            video.copyOfRange(start.toInt(), start.toInt() + count)
        })
        assertEquals("Decoded frame", expected, thumbnail.width.toFloat() / thumbnail.height, 0.01f)
        val playing = mutableStateOf(false)
        compose.setContent {
            if (!playing.value) {
                ChatVideoPreview(thumbnail, name, 304.dp, chatPalette()) { playing.value = true }
            } else {
                VideoSurface(Modifier.fillMaxSize(), local = null, sourceFactory = {
                    VideoRangeSource(video.size.toLong(), blockSize = 1024) { start, length ->
                        video.copyOfRange(start.toInt(), start.toInt() + length)
                    }
                }, downloading = false, downloadError = false, onDownload = null)
            }
        }
        val preview = compose.onNodeWithContentDescription("Preview of $name").assertIsDisplayed()
        val card = preview.fetchSemanticsNode().boundsInRoot
        assertEquals("Chat preview", expected, card.width / card.height, 0.01f)
        if (InstrumentationRegistry.getArguments().getString("savePreviews") == "true") {
            val file = File(instrumentation.targetContext.cacheDir, "$name.png")
            file.outputStream().use { preview.captureToImage().asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
        preview.performClick()
        compose.waitUntil(10000) {
            compose.onAllNodesWithTag("video-ready").fetchSemanticsNodes().isNotEmpty()
        }
        val surface = compose.onNodeWithTag("video-ready").assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        assertEquals("Player", expected, surface.width / surface.height, 0.01f)
    }
}
