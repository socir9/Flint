package dev.flint

import java.io.Closeable
import java.io.IOException
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withTimeoutOrNull

/** A bounded, single-use 16 kHz microphone feed. The RTC callback must never
 * wait on WAV writes or the settings screen. */
internal class LocalVoiceInput : Closeable {
    private val blocks = Channel<ShortArray>(12)
    @Volatile var closed = false
        private set

    fun offer(mono: ShortArray, sampleRate: Int) {
        if (closed || mono.isEmpty() || sampleRate < 16000) return
        val samples = ShortArray(mono.size * 16000 / sampleRate) { i ->
            val start = i * sampleRate / 16000
            val end = (i + 1) * sampleRate / 16000
            var sum = 0
            for (j in start until end) sum += mono[j]
            (sum / (end - start)).toShort()
        }
        blocks.trySend(samples)
    }

    suspend fun read(): ShortArray = withTimeoutOrNull(1500) {
        blocks.receiveCatching().getOrNull()
    } ?: throw IOException("The microphone input changed. Try again.")

    override fun close() {
        closed = true
        blocks.cancel()
    }
}
