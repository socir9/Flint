package dev.flint

import io.livekit.android.room.track.LocalAudioTrackOptions
import org.json.JSONObject
import livekit.org.webrtc.audio.AudioProcessingComponentOptions
import livekit.org.webrtc.audio.AudioProcessingMode
import livekit.org.webrtc.audio.AudioProcessingOptions
import kotlin.math.*

internal data class AudioProcessingSettings(
    val echoCancellation: Boolean = true,
    val noiseSuppression: Boolean = false,
    val autoGain: Boolean = false,
    val autoGainStrength: Float = 50f,
    val highPass: Boolean = false,
    val gateEnabled: Boolean = false,
    val gateThresholdDb: Float = -50f,
    val gateStrength: Float = 75f,
) {
    // Automatic gain lives in the PCM callback before final input volume.
    fun captureOptions() = LocalAudioTrackOptions(echoCancellation = echoCancellation,
        noiseSuppression = noiseSuppression, autoGainControl = false,
        highPassFilter = false, typingNoiseDetection = false)

    // A mixed track must NEVER fall back to software processing of screen music.
    fun mixedCaptureOptions() = AudioProcessingOptions(
        AudioProcessingComponentOptions(echoCancellation, AudioProcessingMode.PLATFORM),
        AudioProcessingComponentOptions(noiseSuppression, AudioProcessingMode.PLATFORM),
        AudioProcessingComponentOptions(false, AudioProcessingMode.SOFTWARE),
        AudioProcessingComponentOptions(false, AudioProcessingMode.SOFTWARE))

    companion object {
        fun from(data: JSONObject) = AudioProcessingSettings(
            echoCancellation = data.optBoolean("echo_cancellation", true),
            noiseSuppression = data.optBoolean("noise_suppression", false),
            autoGain = data.optBoolean("auto_gain_control", false),
            autoGainStrength = finite(data.optDouble("auto_gain_strength",50.0),0f,100f,0f),
            highPass = data.optBoolean("high_pass_filter", false),
            gateEnabled = data.optBoolean("gate_enabled", false),
            gateThresholdDb = finite(data.optDouble("gate_threshold_db",-50.0),-80f,-20f,-50f),
            gateStrength = finite(data.optDouble("gate_strength",75.0),0f,100f,0f))
        private fun finite(value: Double, min: Float, max: Float, fallback: Float) =
            if(value.isFinite()) value.toFloat().coerceIn(min,max) else fallback
    }
}

internal class MicrophoneProcessingUnavailable(message: String) : IllegalStateException(message)

/** The microphone-only 80Hz filter runs before the screen mixer on every path. */
internal class MicrophoneHighPass {
    private var previousInput=DoubleArray(0)
    private var previousOutput=DoubleArray(0)
    // The 80 Hz coefficient only depends on the sample rate: never per sample.
    private var coefficientRate=-1
    private var coefficient=0.0
    fun reset() { previousInput.fill(0.0);previousOutput.fill(0.0) }
    fun sample(input: Double, channel: Int, channels: Int, sampleRate: Int, enabled: Boolean): Double {
        if(previousInput.size!=channels) {previousInput=DoubleArray(channels);previousOutput=DoubleArray(channels)}
        if(!enabled) {previousInput[channel]=0.0;previousOutput[channel]=0.0;return input}
        if(sampleRate!=coefficientRate) {
            coefficientRate=sampleRate
            coefficient=exp(-2.0*PI*80.0/sampleRate.coerceAtLeast(1))
        }
        val output=coefficient*(previousOutput[channel]+input-previousInput[channel])
        previousInput[channel]=input;previousOutput[channel]=output
        return output
    }
}

/** Mirrors the desktop soft gate and bounded automatic gain, before screen mixing. */
internal class MicrophoneDynamics {
    private var gateGain = 1f
    private var automaticGain = 1f
    private var holdSeconds = 0f

    private var envelope=FloatArray(0)
    fun gains(rms: Double, frames: Int, sampleRate: Int, settings: AudioProcessingSettings): FloatArray {
        val duration = frames.toFloat()/sampleRate
        val gate = settings.gateEnabled && settings.gateStrength > 0f
        if(!gate) { gateGain=1f;holdSeconds=0f }
        else if(rms >= 10.0.pow(settings.gateThresholdDb/20.0)) holdSeconds=0.15f
        else holdSeconds=(holdSeconds-duration).coerceAtLeast(0f)
        val gateTarget=if(!gate || holdSeconds>0f) 1f else 1f-settings.gateStrength/100f
        val gateTime=if(gateTarget>gateGain) 0.005 else 0.1
        val gateStep=(1-exp(-1.0/(sampleRate*gateTime))).toFloat()
        val agc=settings.autoGain && settings.autoGainStrength>0f
        if(!agc) automaticGain=1f
        // RMS after the gate approximates the desktop stage ordering.
        val gatedRms=rms*gateGain
        val allowBoost = !gate || holdSeconds>0f
        if(!allowBoost) automaticGain=automaticGain.coerceAtMost(1f)
        val gainTarget=if(!agc || gatedRms<0.003 || !allowBoost) 1f else (0.125/gatedRms).toFloat().coerceIn(0.1f,1f+3f*settings.autoGainStrength/100f)
        val gainStep=(1-exp(-1.0/(sampleRate*0.3))).toFloat()
        if(envelope.size!=frames) envelope=FloatArray(frames)
        for (index in envelope.indices) {
            gateGain+=(gateTarget-gateGain)*gateStep
            automaticGain+=(gainTarget-automaticGain)*gainStep
            envelope[index]=gateGain*automaticGain
        }
        return envelope
    }
    fun reset() { gateGain=1f;automaticGain=1f;holdSeconds=0f }
}
