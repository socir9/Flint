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

internal fun decodePhoto(file: File, edge: Int, square: Boolean = false): Bitmap =
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, info, _ ->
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
    VideoPreviewSource(size, read).use { source ->
        val retriever = MediaMetadataRetriever()
        try {
            retriever.setDataSource(source)
            retriever.getScaledFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, edge, edge)
        } finally {
            retriever.release()
        }
    }

private class VideoPreviewSource(private val length: Long, private val read: (Long, Int) -> ByteArray) : MediaDataSource() {
    private val blocks = LruCache<Long, ByteArray>(4)
    private var remaining = 6 * 1024 * 1024
    private var closed = false

    override fun getSize(): Long = length

    @Synchronized
    override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
        if (closed) throw IOException("Preview source is closed")
        if (position < 0 || position >= length) return -1
        if (size == 0) return 0
        val blockSize = 256 * 1024
        val blockStart = position / blockSize * blockSize
        val block = blocks.get(blockStart) ?: run {
            val count = minOf(blockSize.toLong(), length - blockStart).toInt()
            if (count > remaining) throw IOException("Video preview limit reached")
            remaining -= count
            read(blockStart, count).also { blocks.put(blockStart, it) }
        }
        val start = (position - blockStart).toInt()
        val count = minOf(size, block.size - start)
        block.copyInto(buffer, offset, start, start + count)
        return count
    }

    @Synchronized
    override fun close() {
        closed = true
        blocks.evictAll()
    }
}
