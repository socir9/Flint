package dev.flint

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.DigestInputStream
import java.security.MessageDigest
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

internal const val VOICE_MESSAGE_NAME = "Voice message.wav"
internal const val LEGACY_VOICE_MESSAGE_NAME = "Voice message.m4a"
internal const val VOICE_MIME = "audio/wav"

private const val SAMPLE_RATE = 16_000
private const val BYTES_PER_SAMPLE = 2
private const val MAX_BYTES = 120 * SAMPLE_RATE * BYTES_PER_SAMPLE
private const val WAV_HEADER_BYTES = 44

@SuppressLint("MissingPermission")
internal suspend fun captureVoice(
    context: Context, finish: Deferred<Boolean>, onStarted: () -> Unit, accept: (StagedFile) -> Boolean
) = withContext(Dispatchers.IO) {
    val file = File.createTempFile("voice-", ".wav", context.cacheDir)
    var kept = false
    try {
        val minimum = AudioRecord.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
        if (minimum <= 0) throw IOException("The microphone does not support voice recording.")
        val samples = ShortArray(SAMPLE_RATE / 25)
        val pcm = ByteBuffer.allocate(samples.size * BYTES_PER_SAMPLE).order(ByteOrder.LITTLE_ENDIAN)
        val recorder = AudioRecord(MediaRecorder.AudioSource.MIC, SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT, maxOf(minimum, pcm.capacity() * 2))
        try {
            if (recorder.state != AudioRecord.STATE_INITIALIZED) throw IOException("Could not open the microphone.")
            if (finish.isCompleted) return@withContext
            recorder.startRecording()
            if (recorder.recordingState != AudioRecord.RECORDSTATE_RECORDING) throw IOException("Could not start recording.")
            withContext(Dispatchers.Main.immediate) { onStarted() }
            RandomAccessFile(file, "rw").use { output ->
                output.seek(WAV_HEADER_BYTES.toLong())
                var size = 0
                while (!finish.isCompleted && size < MAX_BYTES) {
                    ensureActive()
                    val count = recorder.read(samples, 0,
                        minOf(samples.size, (MAX_BYTES - size) / BYTES_PER_SAMPLE), AudioRecord.READ_BLOCKING)
                    if (count < 0) throw IOException("The microphone stopped recording.")
                    pcm.clear()
                    for (i in 0 until count) pcm.putShort(samples[i])
                    output.write(pcm.array(), 0, pcm.position())
                    size += pcm.position()
                }
                if (finish.isCompleted && !finish.await()) return@withContext
                if (size == 0) throw IOException("The recording was too short. Try again.")
                output.seek(0)
                output.write(wavHeader(size))
            }
        } finally {
            recorder.release()
        }
        val digest = MessageDigest.getInstance("SHA-256")
        DigestInputStream(file.inputStream(), digest).use { input ->
            val buffer = ByteArray(8192)
            while (input.read(buffer) != -1) ensureActive()
        }
        val staged = StagedFile(file, VOICE_MESSAGE_NAME, VOICE_MIME, digest.digest().hex(), recordedVoice = true)
        withContext(Dispatchers.Main.immediate) { kept = accept(staged) }
    } finally {
        if (!kept) file.delete()
    }
}

private fun wavHeader(size: Int): ByteArray = ByteBuffer.allocate(WAV_HEADER_BYTES).order(ByteOrder.LITTLE_ENDIAN)
    .put("RIFF".toByteArray()).putInt(size + 36).put("WAVEfmt ".toByteArray()).putInt(16)
    .putShort(1).putShort(1).putInt(SAMPLE_RATE).putInt(SAMPLE_RATE * BYTES_PER_SAMPLE)
    .putShort(BYTES_PER_SAMPLE.toShort()).putShort(16).put("data".toByteArray()).putInt(size).array()
