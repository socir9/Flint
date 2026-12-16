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
        @Synchronized set(value) {
            if (value) {
                voiceInput?.close()
                voiceInput = null
                inputRms = 0.0
            }
            if (field != value) { dynamics.reset(); highPass.reset() }
            field = value
        }
    @Volatile var processing = AudioProcessingSettings()
    private var voiceInput: LocalVoiceInput? = null
    @Synchronized fun listen(): LocalVoiceInput? {
        if (muted || retired) return null
        voiceInput?.close()
        return LocalVoiceInput().also { voiceInput = it }
    }

    @Volatile private var lastBufferNs = 0L
    @Volatile private var inputRms = 0.0
    fun level(): Double {
        val rms = inputRms
        if (retired || muted || System.nanoTime() - lastBufferNs > 250_000_000L || rms <= 0.000001) return 0.0
        return ((20 * kotlin.math.log10(rms) + 60) / 60 * 100).coerceIn(0.0, 100.0)
    }
    private val dynamics = MicrophoneDynamics()
    private val highPass = MicrophoneHighPass()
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
        val width = when(audioFormat) {
            AudioFormat.ENCODING_DEFAULT, AudioFormat.ENCODING_PCM_16BIT -> 2
            AudioFormat.ENCODING_PCM_FLOAT -> 4
            AudioFormat.ENCODING_PCM_8BIT -> 1
            else -> 0
        }
        val channels = channelCount.coerceAtLeast(1)
        val frames = if(width>0) bytes / width / channels else 0
        val settings=processing
        var energy=0.0
        var rawEnergy = 0.0
        // Explicit local recording taps only the microphone, before the screen
        // mixer. Never retain the SDK buffer beyond this callback.
        val voice = voiceInput?.takeUnless { it.closed }
        val mono = voice?.let { ShortArray(frames) }
        for(index in 0 until frames*channels) {
            val original=when(width) {
                2 -> pcm.getShort(index*2).toDouble()/32768
                4 -> pcm.getFloat(index*4).let { if(it.isFinite()) it.toDouble() else 0.0 }
                else -> ((pcm.get(index).toInt() and 255)-128).toDouble()/128
            }
            if (mono != null && index % channels == 0) {
                mono[index / channels] = (original.coerceIn(-1.0, 1.0) * 32767).roundToInt().toShort()
            }
            rawEnergy += original * original
            val sample=highPass.sample(original,index%channels,channels,sampleRate,settings.highPass)
            if(settings.highPass) when(width) {
                2 -> pcm.putShort(index*2,(sample*32768).roundToInt().coerceIn(-32768,32767).toShort())
                4 -> pcm.putFloat(index*4,sample.toFloat().coerceIn(-1f,1f))
                1 -> pcm.put(index,((sample*128).roundToInt().coerceIn(-128,127)+128).toByte())
            }
            energy+=sample*sample
        }
        if (mono != null) voice.offer(mono, sampleRate)
        inputRms = kotlin.math.sqrt(rawEnergy / (frames * channels).coerceAtLeast(1))
        lastBufferNs = System.nanoTime()
        if(retired || muted) dynamics.reset()
        val envelope=dynamics.gains(kotlin.math.sqrt(energy/(frames*channels).coerceAtLeast(1)),frames,sampleRate.coerceAtLeast(1),settings)
        fun gain(index: Int) = scale * envelope.getOrElse(index/channels){1f}
        when (audioFormat) {
            AudioFormat.ENCODING_DEFAULT, AudioFormat.ENCODING_PCM_16BIT -> {
                for (offset in 0 until bytes - 1 step 2) {
                    val value = (pcm.getShort(offset).toInt() * gain(offset/2)).roundToInt().coerceIn(-32768,32767)
                    pcm.putShort(offset,value.toShort())
                }
            }
            AudioFormat.ENCODING_PCM_FLOAT -> {
                for (offset in 0 until bytes - 3 step 4) {
                    val sample = pcm.getFloat(offset)
                    pcm.putFloat(offset, if (sample.isFinite()) (sample * gain(offset/4)).coerceIn(-1f,1f) else 0f)
                }
            }
            AudioFormat.ENCODING_PCM_8BIT -> {
                for (offset in 0 until bytes) {
                    val value = (((pcm.get(offset).toInt() and 255) - 128) * gain(offset)).roundToInt()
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
