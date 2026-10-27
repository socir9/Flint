package dev.flint

import android.media.AudioFormat
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder

class AudioProcessingSettingsTest {
    private fun frame(value: Int)=ByteBuffer.allocateDirect(960).order(ByteOrder.nativeOrder()).also { b ->
        for(i in 0 until 480) b.putShort(i*2,value.toShort())
    }
    private fun output(gain: MicrophoneGain, value: Int): Int {
        val buffer=frame(value)
        gain.onBuffer(buffer,AudioFormat.ENCODING_PCM_16BIT,1,48000,960,0)
        return buffer.getShort(958).toInt()
    }
    @Test fun preferencesSelectActualSdkFiltersWithoutNativeAutomaticGain() {
        val preferences=AudioProcessingSettings.from(JSONObject().put("echo_cancellation",false)
            .put("noise_suppression",true).put("high_pass_filter",true).put("auto_gain_control",true)
            .put("gate_threshold_db",100).put("gate_strength",200))
        val options=preferences.captureOptions()
        assertFalse(options.echoCancellation)
        assertTrue(options.noiseSuppression)
        assertFalse(options.highPassFilter)
        assertFalse(options.autoGainControl)
        assertEquals(-20f,preferences.gateThresholdDb)
        assertEquals(100f,preferences.gateStrength)
        assertFalse(AudioProcessingSettings.from(JSONObject()).noiseSuppression)
    }
    @Test fun gateStrengthChangesRealPcmAndZeroIsAnExactBypass() {
        val peaks=listOf(0f,50f,100f).map { strength ->
            val gain=MicrophoneGain().also { it.muted=false;it.processing=AudioProcessingSettings(
                gateEnabled=true,gateThresholdDb=-30f,gateStrength=strength) }
            var peak=0
            repeat(100) { peak=output(gain,100) }
            gain.processing=gain.processing.copy(gateStrength=0f)
            assertEquals(100,output(gain,100))
            peak
        }
        assertEquals(listOf(100,50,0),peaks)
    }
    @Test fun automaticGainCannotUndoTheUserVolumeAndCannotUnmute() {
        val gain=MicrophoneGain().also { it.muted=false;it.percent=25f
            it.processing=AudioProcessingSettings(autoGain=true,autoGainStrength=100f) }
        var sample=0
        repeat(300) { sample=output(gain,1000) }
        assertEquals(1000.0,sample.toDouble(),20.0)
        gain.percent=0f
        assertEquals(0,output(gain,1000))
        gain.muted=true;gain.percent=100f
        gain.processing=gain.processing.copy(gateEnabled=true,gateStrength=0f)
        assertEquals(0,output(gain,1000))
        assertTrue(gain.muted)
    }
    @Test fun gateKeepsSpeechTailsThroughShortPauses() {
        val gain=MicrophoneGain().also { it.muted=false;it.processing=AudioProcessingSettings(gateEnabled=true,gateStrength=100f) }
        assertEquals(10000,output(gain,10000))
        repeat(10) { assertEquals(10,output(gain,10)) }
        gain.processing=AudioProcessingSettings()
        assertEquals(10,output(gain,10))
    }
    @Test fun mixedTrackNeverEnablesSoftwareFiltersOnSharedMusic() {
        val options=AudioProcessingSettings(echoCancellation=true,noiseSuppression=true,highPass=true,autoGain=true).mixedCaptureOptions()
        assertTrue(options.echoCancellation);assertTrue(options.noiseSuppression)
        assertEquals(livekit.org.webrtc.audio.AudioProcessingMode.PLATFORM,options.echoCancellationMode)
        assertEquals(livekit.org.webrtc.audio.AudioProcessingMode.PLATFORM,options.noiseSuppressionMode)
        assertFalse(options.autoGainControl);assertFalse(options.highPassFilter)
    }
    @Test fun microphoneHighPassRemovesDcAndDisablingRestoresRawSamples() {
        val gain=MicrophoneGain().also { it.muted=false;it.processing=AudioProcessingSettings(highPass=true) }
        var sample=0
        repeat(100) { sample=output(gain,1000) }
        assertTrue(kotlin.math.abs(sample)<10)
        gain.processing=AudioProcessingSettings()
        assertEquals(1000,output(gain,1000))
    }
    @Test fun closedGateIsNotReamplifiedByAutomaticGain() {
        val gain=MicrophoneGain().also { it.muted=false;it.processing=AudioProcessingSettings(
            autoGain=true,autoGainStrength=100f,gateEnabled=true,gateThresholdDb=-20f,gateStrength=50f) }
        var sample=0
        repeat(300) { sample=output(gain,1000) }
        assertEquals(500.0,sample.toDouble(),1.0)
    }
    @Test fun muteResetsTrainedGainEvenWithoutMutedCallbacks() {
        val gain=MicrophoneGain().also { it.muted=false;it.processing=AudioProcessingSettings(autoGain=true,autoGainStrength=100f) }
        repeat(300) { output(gain,1000) }
        gain.muted=true
        // ADM may stop immediately; no muted PCM callbacks are guaranteed.
        gain.muted=false
        assertTrue(output(gain,12000)<13000)
    }
}
