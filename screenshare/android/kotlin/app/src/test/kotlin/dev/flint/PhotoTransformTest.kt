package dev.flint

import androidx.compose.ui.geometry.Offset
import org.junit.Assert.assertEquals
import org.junit.Test

class PhotoTransformTest {
    @Test fun focusAndPanRespectFittedBounds() {
        val focus = Offset(75f, 50f)
        fun PhotoTransform.step(factor: Float, pan: Offset = Offset.Zero) =
            update(100f, 200f, 100f, 50f, focus, pan, factor)
        val enlarged = PhotoTransform().step(2f)
        assertEquals(-25f, enlarged.offset.x, 0.001f)
        assertEquals(0f, enlarged.offset.y, 0.001f)
        val moved = enlarged.step(1f, Offset(500f, 300f))
        assertEquals(50f, moved.offset.x, 0.001f)
        assertEquals(8f, moved.step(10f).scale, 0.001f)
        assertEquals(PhotoTransform(), moved.step(0.1f))
    }
}
