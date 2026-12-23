package dev.flint

import java.nio.ByteBuffer
import org.junit.Assert.assertArrayEquals
import org.junit.Test

class FlipRowsTest {
    private fun rows(height: Int, width: Int): Pair<ByteBuffer, ByteArray> {
        val stride = width * 4
        val source = ByteBuffer.allocateDirect(stride * height)
        for (y in 0 until height) {
            for (i in 0 until stride) source.put((y * 10 + i).toByte())
        }
        source.position(0)
        return source to ByteArray(stride * height)
    }

    @Test
    fun even_height_is_reversed() {
        val (source, target) = rows(height = 4, width = 2)
        copyFlippedRows(source, target, width = 2, height = 4)
        val stride = 8
        assertArrayEquals(ByteArray(stride) { (3 * 10 + it).toByte() }, target.copyOfRange(0, stride))
        assertArrayEquals(ByteArray(stride) { (2 * 10 + it).toByte() }, target.copyOfRange(stride, 2 * stride))
        assertArrayEquals(ByteArray(stride) { (1 * 10 + it).toByte() }, target.copyOfRange(2 * stride, 3 * stride))
        assertArrayEquals(ByteArray(stride) { (0 * 10 + it).toByte() }, target.copyOfRange(3 * stride, 4 * stride))
    }

    @Test
    fun odd_height_keeps_the_middle_row() {
        val (source, target) = rows(height = 3, width = 1)
        copyFlippedRows(source, target, width = 1, height = 3)
        val stride = 4
        assertArrayEquals(ByteArray(stride) { (2 * 10 + it).toByte() }, target.copyOfRange(0, stride))
        assertArrayEquals(ByteArray(stride) { (1 * 10 + it).toByte() }, target.copyOfRange(stride, 2 * stride))
        assertArrayEquals(ByteArray(stride) { (0 * 10 + it).toByte() }, target.copyOfRange(2 * stride, 3 * stride))
    }

    @Test
    fun a_single_row_is_unchanged() {
        val (source, target) = rows(height = 1, width = 3)
        copyFlippedRows(source, target, width = 3, height = 1)
        assertArrayEquals(ByteArray(12) { it.toByte() }, target)
    }
}
