package dev.flint

import java.nio.ByteBuffer

/**
 * Copies an RGBA frame out of the GL readback buffer (rows bottom-up) into a
 * top-down array with one bulk transfer, then reverses the rows in place.
 * The previous loop issued one bounded get per row; this issues one get and
 * `height / 2` intrinsic array copies.
 */
internal fun copyFlippedRows(source: ByteBuffer, target: ByteArray, width: Int, height: Int) {
    val stride = width * 4
    require(target.size == stride * height) { "target must match the RGBA geometry" }
    source.position(0)
    source.get(target)
    if (height < 2) return
    val row = ByteArray(stride)
    for (top in 0 until height / 2) {
        val bottom = height - 1 - top
        val a = top * stride
        val b = bottom * stride
        System.arraycopy(target, a, row, 0, stride)
        System.arraycopy(target, b, target, a, stride)
        System.arraycopy(row, 0, target, b, stride)
    }
}
