package dev.flint

import android.os.Build
import io.livekit.android.audio.ScreenAudioCapturer
import io.livekit.android.room.Room
import io.livekit.android.room.participant.AudioTrackPublishOptions
import io.livekit.android.room.track.LocalAudioTrack
import io.livekit.android.room.track.LocalAudioTrackOptions
import io.livekit.android.room.track.VideoTrack
import io.livekit.android.room.track.Track
import livekit.org.webrtc.audio.JavaAudioDeviceModule

/** Android's ADM supplies one input mix. Keep its microphone gate independent of screen audio. */
internal class StreamAudio(private val activity: RtcHost, private val room: Room, private val microphoneGain: MicrophoneGain, private val callId: String) {
    private var capturer: ScreenAudioCapturer? = null
    @Volatile private var track: LocalAudioTrack? = null
    private var closed = false
    private val captured = java.util.concurrent.atomic.AtomicLong(0)
    private val nonzero = java.util.concurrent.atomic.AtomicLong(0)
    @Volatile private var peak = 0
    @Volatile private var captureState = "starting"
    private var lastLog = 0L
    fun stats() = org.json.JSONObject().put("frames",captured.get()).put("nonzeroFrames",nonzero.get()).put("peakS16",peak).put("state",captureState)

    val active get() = track != null
    private val module get() = room.lkObjects.audioDeviceModule as JavaAudioDeviceModule

    suspend fun start(video: VideoTrack, microphone: Boolean, bitrate: Int) {
        check(Build.VERSION.SDK_INT >= 29) { "Application audio requires Android 10 or newer." }
        activity.requireForeground(callId)
        try {
            // One publication avoids sending the same SDK input mix twice.
            check(room.localParticipant.setMicrophoneEnabled(false))
            val output: LocalAudioTrack
            synchronized(this) {
                check(!closed) { "Screen audio was superseded." }
                module.setAudioRecordEnabled(microphone)
                val input = ScreenAudioCapturer.createFromScreenShareTrack(video)
                    ?: error("Screen audio projection unavailable")
                capturer = input
                output = room.localParticipant.createAudioTrack("screen-playback",
                    LocalAudioTrackOptions(noiseSuppression=false,echoCancellation=false,autoGainControl=false,highPassFilter=false,typingNoiseDetection=false))
                track = output
                output.setAudioBufferCallback(MicrophoneMixer(microphoneGain, object : io.livekit.android.audio.MixerAudioBufferCallback() {
                    override fun onBufferRequest(originalBuffer: java.nio.ByteBuffer, audioFormat: Int, channelCount: Int, sampleRate: Int, bytesRead: Int, captureTimeNs: Long): BufferResponse? {
                        val response = try { input.onBufferRequest(originalBuffer,audioFormat,channelCount,sampleRate,bytesRead,captureTimeNs) }
                            catch (_: Exception) { captureState="unavailable"; null }
                        val pcm=response?.byteBuffer?.duplicate()?.order(java.nio.ByteOrder.nativeOrder())
                        if(pcm!=null) {
                            captured.incrementAndGet();var maximum=0
                            if(audioFormat==android.media.AudioFormat.ENCODING_PCM_16BIT) {
                                val samples=pcm.asShortBuffer();while(samples.hasRemaining())maximum=maxOf(maximum,kotlin.math.abs(samples.get().toInt()))
                            } else if(audioFormat==android.media.AudioFormat.ENCODING_PCM_FLOAT) {
                                val samples=pcm.asFloatBuffer();while(samples.hasRemaining())maximum=maxOf(maximum,(kotlin.math.abs(samples.get())*32768).toInt())
                            }
                            peak=maximum
                            if(maximum>128) {nonzero.incrementAndGet();captureState="capturing"} else captureState="silent"
                        }
                        val now=android.os.SystemClock.elapsedRealtime()
                        if(now-lastLog>5000) {lastLog=now;android.util.Log.i("FlintAudio","screen_capture frames=${captured.get()} nonzero=${nonzero.get()} peak=$peak state=$captureState")}
                        return response
                    }
                }))
            }
            check(room.localParticipant.publishAudioTrack(output, AudioTrackPublishOptions(
                source=Track.Source.SCREEN_SHARE_AUDIO, audioBitrate=bitrate.coerceIn(64000,320000), dtx=false, red=true)))
            synchronized(this) {
                if (closed) {
                    room.localParticipant.unpublishTrack(output, true)
                    error("Screen audio was superseded.")
                }
            }
            android.util.Log.i("FlintAudio", "screen_audio_started microphone=$microphone")
        } catch (failure: Exception) { close(); throw failure }
    }
    @Synchronized fun microphone(enabled: Boolean) { if (!closed) module.setAudioRecordEnabled(enabled) }
    @Synchronized fun close() {
        if (closed) return
        closed = true
        track?.setAudioBufferCallback(microphoneGain)
        track?.let { room.localParticipant.unpublishTrack(it, true) }; track = null
        capturer?.releaseAudioResources(); capturer = null
        module.setAudioRecordEnabled(false)
    }
}
