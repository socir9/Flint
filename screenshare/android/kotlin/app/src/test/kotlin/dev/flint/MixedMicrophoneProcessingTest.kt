package dev.flint

import io.livekit.android.room.track.LocalAudioTrack
import livekit.org.webrtc.AudioTrack
import livekit.org.webrtc.audio.AudioProcessingOptions
import livekit.org.webrtc.audio.AudioProcessingOptionsResult
import livekit.org.webrtc.audio.AudioProcessingMode
import livekit.org.webrtc.audio.JavaAudioDeviceModule
import org.junit.Assert.*
import org.junit.Test
import org.mockito.ArgumentCaptor
import org.mockito.Mockito.*

class MixedMicrophoneProcessingTest {
    private fun state(available: Boolean)=JavaAudioDeviceModule.PlatformAudioProcessingState(
        JavaAudioDeviceModule.PlatformAudioProcessingTopology.INDEPENDENT,
        JavaAudioDeviceModule.PlatformAudioProcessingComponentState(available,true,true),
        JavaAudioDeviceModule.PlatformAudioProcessingComponentState(available,true,true),
        JavaAudioDeviceModule.PlatformAudioProcessingComponentState(false,false,false))

    @Test fun nativePlatformOnlyOptionsAreAppliedWithoutStartingRecording() {
        val track=mock(LocalAudioTrack::class.java)
        val raw=mock(AudioTrack::class.java)
        val module=mock(JavaAudioDeviceModule::class.java)
        `when`(track.rtcTrack).thenReturn(raw)
        `when`(module.platformAudioProcessingState).thenReturn(state(true))
        `when`(raw.setAudioProcessingOptions(any(AudioProcessingOptions::class.java))).thenReturn(AudioProcessingOptionsResult.stored())
        applyMixedMicrophoneProcessing(track,module,AudioProcessingSettings(noiseSuppression=true,highPass=true,autoGain=true))
        val options=ArgumentCaptor.forClass(AudioProcessingOptions::class.java)
        verify(raw).setAudioProcessingOptions(options.capture())
        assertEquals(AudioProcessingMode.PLATFORM,options.value.echoCancellationMode)
        assertEquals(AudioProcessingMode.PLATFORM,options.value.noiseSuppressionMode)
        assertFalse(options.value.highPassFilter)
        assertFalse(options.value.autoGainControl)
        verify(module,never()).setAudioRecordEnabled(anyBoolean())
        verify(module,never()).prewarmRecording(any(AudioProcessingOptions::class.java))
    }

    @Test fun unavailableHardwareReportsFailureBeforeTouchingTheMixedSource() {
        val track=mock(LocalAudioTrack::class.java)
        val module=mock(JavaAudioDeviceModule::class.java)
        `when`(module.platformAudioProcessingState).thenReturn(state(false))
        val failure=runCatching { applyMixedMicrophoneProcessing(track,module,AudioProcessingSettings()) }.exceptionOrNull()
        assertTrue(failure is MicrophoneProcessingUnavailable)
        assertTrue(failure?.message.orEmpty().contains("sharing system audio"))
        verifyNoInteractions(track)
        verify(module,never()).setAudioRecordEnabled(anyBoolean())
    }
    @Test fun hardwareActivationMustBeConfirmedAfterOptionsAreStored() {
        val settings=AudioProcessingSettings(noiseSuppression=true)
        assertEquals("",mixedProcessingStatus(settings,state(true)))
        assertTrue(mixedProcessingStatus(settings,null).contains("not confirmed"))
        val unknown=JavaAudioDeviceModule.PlatformAudioProcessingComponentState(true,true,null)
        val failed=JavaAudioDeviceModule.PlatformAudioProcessingComponentState(true,true,false)
        val topology=JavaAudioDeviceModule.PlatformAudioProcessingTopology.INDEPENDENT
        assertTrue(mixedProcessingStatus(settings,JavaAudioDeviceModule.PlatformAudioProcessingState(topology,unknown,unknown,unknown)).contains("not confirmed"))
        assertTrue(mixedProcessingStatus(settings,JavaAudioDeviceModule.PlatformAudioProcessingState(topology,failed,failed,failed)).contains("could not activate"))
        assertEquals("",mixedProcessingStatus(AudioProcessingSettings(echoCancellation=false),null))
    }
}
