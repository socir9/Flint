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

// During a live call use the microphone callback before the screen mixer.
// A muted call has its recorder disabled, so an explicit local recording
// can use AudioRecord without ever enabling the outgoing track.
@SuppressLint("MissingPermission")
internal suspend fun withLocalInput(
    context: Context, callId: String?, consume: suspend (suspend () -> ShortArray) -> Unit
) = withContext(Dispatchers.IO) {
    val bridge = callId?.let { CallSession.get(context).bridge }
    if (bridge != null && bridge.usesCallMicrophone()) {
        val input = bridge.localVoiceInput(callId) ?: throw IOException("The microphone input changed. Try again.")
        input.use { consume(input::read) }
        return@withContext
    }
    val minimum = AudioRecord.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
    if (minimum <= 0) throw IOException("The microphone does not support voice recording.")
    val samples = ShortArray(SAMPLE_RATE / 25)
    val recorder = AudioRecord(MediaRecorder.AudioSource.MIC, SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO,
        AudioFormat.ENCODING_PCM_16BIT, maxOf(minimum, samples.size * BYTES_PER_SAMPLE * 2))
    try {
        if (recorder.state != AudioRecord.STATE_INITIALIZED) throw IOException("Could not open the microphone.")
        ensureActive()
        recorder.startRecording()
        if (recorder.recordingState != AudioRecord.RECORDSTATE_RECORDING) throw IOException("Could not start recording.")
        consume {
            val count = recorder.read(samples, 0, samples.size, AudioRecord.READ_BLOCKING)
            if (count <= 0) throw IOException("The microphone stopped recording.")
            if (count == samples.size) samples else samples.copyOf(count)
        }
    } finally {
        recorder.release()
    }
}

internal suspend fun captureVoice(
    context: Context, callId: String?, finish: Deferred<Boolean>, onStarted: () -> Unit, accept: (StagedFile) -> Boolean
) = withContext(Dispatchers.IO) {
    if (finish.isCompleted) return@withContext
    val file = File.createTempFile("voice-", ".wav", context.cacheDir)
    var kept = false
    try {
        var size = 0
        withLocalInput(context, callId) { read ->
            withContext(Dispatchers.Main.immediate) { onStarted() }
            RandomAccessFile(file, "rw").use { output ->
                output.seek(WAV_HEADER_BYTES.toLong())
                val pcm = ByteBuffer.allocate(SAMPLE_RATE * BYTES_PER_SAMPLE).order(ByteOrder.LITTLE_ENDIAN)
                while (!finish.isCompleted && size < MAX_BYTES) {
                    ensureActive()
                    val samples = read()
                    val count = minOf(samples.size, (MAX_BYTES - size) / BYTES_PER_SAMPLE)
                    pcm.clear()
                    for (i in 0 until count) pcm.putShort(samples[i])
                    output.write(pcm.array(), 0, pcm.position())
                    size += pcm.position()
                }
                output.seek(0)
                output.write(wavHeader(size))
            }
        }
        if (finish.isCompleted && !finish.await()) return@withContext
        if (size == 0) throw IOException("The recording was too short. Try again.")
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
