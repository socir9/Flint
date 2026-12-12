package dev.flint

import androidx.compose.ui.geometry.Offset

internal data class PhotoTransform(val scale: Float = 1f, val offset: Offset = Offset.Zero) {
    fun update(
        width: Float, height: Float, fittedWidth: Float, fittedHeight: Float,
        focus: Offset, pan: Offset, factor: Float
    ): PhotoTransform {
        val next = (scale * factor).coerceIn(1f, 8f)
        if (next == 1f) return PhotoTransform()
        // Keep the touched point stationary and center any axis that still fits.
        val anchor = focus - Offset(width / 2, height / 2)
        val moved = anchor + (offset - anchor) * (next / scale) + pan
        val x = ((fittedWidth * next - width) / 2).coerceAtLeast(0f)
        val y = ((fittedHeight * next - height) / 2).coerceAtLeast(0f)
        return PhotoTransform(next, Offset(moved.x.coerceIn(-x, x), moved.y.coerceIn(-y, y)))
    }
}
