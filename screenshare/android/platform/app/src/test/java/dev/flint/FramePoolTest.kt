package dev.flint

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Test

class FramePoolTest {
    @Test
    fun a_buffer_is_reused_only_after_it_is_returned() {
        val pool = FramePool(capacity = 2)
        val first = pool.acquire(16)
        assertNotSame(first, pool.acquire(16))
        pool.recycle(first)
        assertSame(first, pool.acquire(16))
    }

    @Test
    fun buffers_of_a_previous_resolution_are_dropped() {
        val pool = FramePool()
        val old = pool.acquire(16)
        pool.recycle(old)
        val resized = pool.acquire(32)
        assertEquals(32, resized.size)
        assertEquals(0, pool.available())
    }

    @Test
    fun the_pool_is_bounded() {
        val pool = FramePool(capacity = 1)
        pool.recycle(ByteArray(4))
        pool.recycle(ByteArray(4))
        assertEquals(1, pool.available())
    }
}
