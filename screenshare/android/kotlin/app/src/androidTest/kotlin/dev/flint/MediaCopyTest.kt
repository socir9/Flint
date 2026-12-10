package dev.flint

import android.graphics.Bitmap
import androidx.test.platform.app.InstrumentationRegistry
import java.nio.ByteBuffer
import org.junit.Test

/**
 * Measures the cost of the pixel copy that the call preview performs on the UI
 * thread (`OtherScreens.kt` FramePreview). Debug build on the x86_64 emulator:
 * the number is a comparative baseline, not a device frame budget.
 */
class MediaCopyTest {
    @Test
    fun uiThreadCopyCostForTheRemoteFrame() {
        val width = 960
        val height = 540
        val pixels = ByteArray(width * height * 4)
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        repeat(20) { instrumentation.runOnMainSync { bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(pixels)) } }
        val started = System.nanoTime()
        repeat(200) { instrumentation.runOnMainSync { bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(pixels)) } }
        val micros = (System.nanoTime() - started) / 200 / 1000.0
        println("MEDIA_COPY 960x540 ui_thread_copy_us=${"%.1f".format(micros)}")
        bitmap.recycle()
    }
}
