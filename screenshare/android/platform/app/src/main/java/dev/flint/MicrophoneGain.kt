package dev.flint

import android.media.AudioFormat
import io.livekit.android.audio.AudioBufferCallback
import io.livekit.android.audio.MixerAudioBufferCallback
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.roundToInt

/** Linear PCM amplitude, 0..1; one volatile snapshot per audio buffer, never changes mute. */
internal class MicrophoneGain : AudioBufferCallback {
    @Volatile private var retired = false
    @Volatile var muted = true
    @Volatile var percent = 100f
        set(value) { field = if (value.isFinite()) value.coerceIn(0f,100f) else 0f }

    // A retired Room's callback can outlive publication/Room teardown. Never
    // reopen it, even if a suspended old operation later writes muted=false.
    @Synchronized fun retire() { retired = true; muted = true }

    @Synchronized override fun onBuffer(buffer: ByteBuffer, audioFormat: Int, channelCount: Int,
                          sampleRate: Int, bytesRead: Int, captureTimeNs: Long): Long {
        val scale = if (retired || muted) 0f else percent / 100f
        val pcm = buffer.duplicate().order(ByteOrder.nativeOrder())
        val bytes = bytesRead.coerceIn(0,pcm.limit())
        when (audioFormat) {
            AudioFormat.ENCODING_DEFAULT, AudioFormat.ENCODING_PCM_16BIT -> {
                for (offset in 0 until bytes - 1 step 2) {
                    val value = (pcm.getShort(offset).toInt() * scale).roundToInt().coerceIn(-32768,32767)
                    pcm.putShort(offset,value.toShort())
                }
            }
            AudioFormat.ENCODING_PCM_FLOAT -> {
                for (offset in 0 until bytes - 3 step 4) {
                    val sample = pcm.getFloat(offset)
                    pcm.putFloat(offset, if (sample.isFinite()) (sample * scale).coerceIn(-1f,1f) else 0f)
                }
            }
            AudioFormat.ENCODING_PCM_8BIT -> {
                for (offset in 0 until bytes) {
                    val value = (((pcm.get(offset).toInt() and 255) - 128) * scale).roundToInt()
                    pcm.put(offset,(value.coerceIn(-128,127)+128).toByte())
                }
            }
            // Unknown input is never sent unattenuated or unmuted.
            else -> for (offset in 0 until bytes) pcm.put(offset,0)
        }
        return captureTimeNs
    }
}

/** Scale/gate only the ADM microphone bytes BEFORE LiveKit mixes playback into them. */
internal class MicrophoneMixer(
    private val microphone: MicrophoneGain,
    private val playback: MixerAudioBufferCallback,
) : MixerAudioBufferCallback() {
    override fun onBufferRequest(originalBuffer: ByteBuffer, audioFormat: Int, channelCount: Int,
                                 sampleRate: Int, bytesRead: Int, captureTimeNs: Long): BufferResponse? {
        microphone.onBuffer(originalBuffer,audioFormat,channelCount,sampleRate,bytesRead,captureTimeNs)
        return playback.onBufferRequest(originalBuffer,audioFormat,channelCount,sampleRate,bytesRead,captureTimeNs)
    }
}
