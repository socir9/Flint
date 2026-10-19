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
internal class StreamAudio @JvmOverloads constructor(private val activity: RtcHost, private val room: Room, private val microphoneGain: MicrophoneGain, private val callId: String, internal val cleanupDiagnostics: CleanupDiagnostics = CleanupDiagnostics(),
    private val playbackSupported: Boolean = Build.VERSION.SDK_INT >= 29,
    private val createCapturer: (VideoTrack) -> ScreenAudioCapturer? = { ScreenAudioCapturer.createFromScreenShareTrack(it) }) {
    private var capturer: ScreenAudioCapturer? = null
    @Volatile private var track: LocalAudioTrack? = null
    @Volatile private var closed = false
    private var publishing = false
    private var pendingOutput: SdkCleanup? = null
    private val cleanupErrors = mutableListOf<Exception>()
    private val closedGain = MicrophoneGain().also { it.retire() }
    private val captured = java.util.concurrent.atomic.AtomicLong(0)
    private val nonzero = java.util.concurrent.atomic.AtomicLong(0)
    @Volatile private var peak = 0
    @Volatile private var captureState = "starting"
    private var lastLog = 0L
    fun stats() = org.json.JSONObject().put("frames",captured.get()).put("nonzeroFrames",nonzero.get()).put("peakS16",peak).put("state",captureState)

    val active get() = track != null
    private val module get() = room.lkObjects.audioDeviceModule as JavaAudioDeviceModule

    suspend fun start(video: VideoTrack, microphone: Boolean, bitrate: Int) {
        check(playbackSupported) { "Application audio requires Android 10 or newer." }
        synchronized(this) { check(!closed) { "Screen audio was superseded." } }
        activity.requireForeground(callId)
        try {
            synchronized(this) { check(!closed) { "Screen audio was superseded." } }
            // One publication avoids sending the same SDK input mix twice.
            check(room.localParticipant.setMicrophoneEnabled(false))
            val output: LocalAudioTrack
            synchronized(this) {
                check(!closed) { "Screen audio was superseded." }
                module.setAudioRecordEnabled(microphone)
                val input = createCapturer(video)
                    ?: error("Screen audio projection unavailable")
                capturer = input
                output = room.localParticipant.createAudioTrack("screen-playback",
                    LocalAudioTrackOptions(noiseSuppression=false,echoCancellation=false,autoGainControl=false,highPassFilter=false,typingNoiseDetection=false))
                track = output
                output.setAudioBufferCallback(MicrophoneMixer(microphoneGain, object : io.livekit.android.audio.MixerAudioBufferCallback() {
                    override fun onBufferRequest(originalBuffer: java.nio.ByteBuffer, audioFormat: Int, channelCount: Int, sampleRate: Int, bytesRead: Int, captureTimeNs: Long): BufferResponse? {
                        if (closed) {
                            closedGain.onBuffer(originalBuffer,audioFormat,channelCount,sampleRate,bytesRead,captureTimeNs)
                            return null
                        }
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
            synchronized(this) { check(!closed) { "Screen audio was superseded." }; publishing = true }
            try {
                check(room.localParticipant.publishAudioTrack(output, AudioTrackPublishOptions(
                    source=Track.Source.SCREEN_SHARE_AUDIO, audioBitrate=bitrate.coerceIn(64000,320000), dtx=false, red=true)))
            } finally {
                synchronized(this) {
                    publishing = false
                    pendingOutput?.let { cleanupErrors.addAll(it.run()) }; pendingOutput = null
                }
            }
            synchronized(this) { check(!closed) { "Screen audio was superseded." } }
            android.util.Log.i("FlintAudio", "screen_audio_started microphone=$microphone")
        } catch (failure: Exception) {
            close().forEach { if (it !== failure && failure.suppressed.none { old -> old === it }) failure.addSuppressed(it) }
            throw failure
        }
    }
    @Synchronized fun microphone(enabled: Boolean) { if (!closed) module.setAudioRecordEnabled(enabled) }
    @Synchronized fun close(): List<Exception> {
        if (closed) return cleanupErrors.toList()
        closed = true
        val output = track; track = null
        val input = capturer; capturer = null
        // A screen-only stop must not retire the Room's shared microphone gate.
        // Replace this detached output's callback with its own irreversible zero gate.
        val cleanup = SdkCleanup(cleanupDiagnostics)
            .step("stream.callback", retry = true) { output?.setAudioBufferCallback(closedGain) }
        val unpublish = SdkCleanup(cleanupDiagnostics)
            .step("stream.unpublish") { if (output != null) room.localParticipant.unpublishTrack(output, true) }
        // Do not dispose a track under an in-flight publish or dispose it twice.
        // Its completion/finally owns the one late unpublish; Room teardown is fallback.
        if (publishing) pendingOutput = unpublish.step("stream.late.adm.disable", retry = true) {
            // Publication may have touched SDK recording state after close.
            // This idempotent fence still targets only the captured old Room.
            module.setAudioRecordEnabled(false)
        } else cleanup.step("stream.output") { cleanupErrors.addAll(unpublish.run()) }
        cleanup.step("stream.capturer") { input?.releaseAudioResources() }
            .step("stream.adm.disable", retry = true) { module.setAudioRecordEnabled(false) }
        cleanupErrors.addAll(cleanup.run())
        return cleanupErrors.toList()
    }
}
