package dev.flint

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.graphics.Rect
import android.media.MediaDataSource
import android.media.MediaMetadataRetriever
import android.util.LruCache
import java.io.File
import java.io.IOException
import kotlin.math.roundToInt

internal fun decodePhoto(file: File, edge: Int, square: Boolean = false, requireWebp: Boolean = false): Bitmap =
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
        if (requireWebp && info.mimeType != "image/webp") throw IOException("Invalid WebP attachment")
        val width = info.size.width
        val height = info.size.height
        val longest = maxOf(width, height)
        val shortest = minOf(width, height)
        val scale = if (square) minOf(1f, edge.toFloat() / shortest, 1024f / longest)
            else minOf(1f, edge.toFloat() / longest)
        val scaledWidth = (width * scale).roundToInt().coerceAtLeast(1)
        val scaledHeight = (height * scale).roundToInt().coerceAtLeast(1)
        decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE)
        decoder.setTargetSize(scaledWidth, scaledHeight)
        if (square) {
            val side = minOf(scaledWidth, scaledHeight)
            val left = (scaledWidth - side) / 2
            val top = (scaledHeight - side) / 2
            decoder.setCrop(Rect(left, top, left + side, top + side))
        }
    }

internal fun loadLocalPhoto(file: File, edge: Int): Bitmap? =
    try { decodePhoto(file, edge) }
    catch (_: IOException) { null }
    catch (_: RuntimeException) { null }

internal fun decodeVideoPreview(size: Long, edge: Int, read: (Long, Int) -> ByteArray): Bitmap? =
    VideoRangeSource(size, blockSize = 128 * 1024, byteBudget = 6 * 1024 * 1024, read = read).use { source ->
        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(source)
            retriever.getScaledFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, edge, edge)
        } finally {
            retriever.release()
        }
    }

internal class VideoRangeSource(
    private val length: Long, private val blockSize: Int, private val byteBudget: Long = Long.MAX_VALUE,
    private val onClose: () -> Unit = {}, private val read: (Long, Int) -> ByteArray
) : MediaDataSource() {
    private val blocks = LruCache<Long, ByteArray>(4)
    private var remaining = byteBudget
    @Volatile private var closed = false

    override fun getSize(): Long = length

    @Synchronized
    override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
        if (size == 0) return 0
        if (position < 0 || position >= length) return -1
        val requested = minOf(size.toLong(), length - position).toInt()
        var copied = 0
        while (copied < requested) {
            if (closed) throw IOException("Video source is closed")
            val cursor = position + copied
            val blockStart = cursor / blockSize * blockSize
            val block = blocks.get(blockStart) ?: run {
                val count = minOf(blockSize.toLong(), length - blockStart).toInt()
                if (count > remaining) throw IOException("Video preview limit reached")
                remaining -= count
                val bytes = read(blockStart, count)
                if (closed || bytes.size != count) throw IOException("Video range could not be read")
                blocks.put(blockStart, bytes)
                bytes
            }
            val start = (cursor - blockStart).toInt()
            val count = minOf(requested - copied, block.size - start)
            block.copyInto(buffer, offset + copied, start, start + count)
            copied += count
        }
        return copied
    }

    override fun close() {
        closed = true
        onClose()
        blocks.evictAll()
    }
}
