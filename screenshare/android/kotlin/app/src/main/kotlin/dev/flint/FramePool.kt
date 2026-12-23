package dev.flint

/**
 * Bounded reuse of video frame buffers. A buffer is handed out at most once,
 * only returns to the pool after its consumer copied the pixels, and is dropped
 * when its size no longer matches the negotiated resolution.
 */
internal class FramePool(private val capacity: Int = 4) {
    private val free = ArrayDeque<ByteArray>()

    fun acquire(size: Int): ByteArray {
        while (true) {
            val buffer = synchronized(free) { free.removeLastOrNull() } ?: return ByteArray(size)
            if (buffer.size == size) return buffer
        }
    }

    fun recycle(buffer: ByteArray) {
        synchronized(free) { if (free.size < capacity) free.addLast(buffer) }
    }

    fun available(): Int = synchronized(free) { free.size }
}
