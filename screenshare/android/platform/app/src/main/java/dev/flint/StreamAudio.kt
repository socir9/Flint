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
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlin.coroutines.EmptyCoroutineContext

/** Android's ADM supplies one input mix. Keep its microphone gate independent of screen audio. */
internal class StreamAudio @JvmOverloads constructor(private val activity: RtcHost, private val room: Room, private val microphoneGain: MicrophoneGain, private val callId: String, internal val cleanupDiagnostics: CleanupDiagnostics = CleanupDiagnostics(),
    private val playbackSupported: Boolean = Build.VERSION.SDK_INT >= 29,
    private val createCapturer: (VideoTrack) -> ScreenAudioCapturer? = { ScreenAudioCapturer.createFromScreenShareTrack(it) },
    private val applyProcessing: (LocalAudioTrack, JavaAudioDeviceModule, AudioProcessingSettings) -> Unit = ::applyMixedMicrophoneProcessing) {
    private var capturer: ScreenAudioCapturer? = null
    @Volatile private var track: LocalAudioTrack? = null
    @Volatile private var closed = false
    private var publishing = false
    private var pendingOutput: SdkCleanup? = null
    private var closing = false
    private var finishingOutput = false
    private val outputClosed = CompletableDeferred<Unit>()
    private val cleanupErrors = mutableListOf<Exception>()
    private val closedGain = MicrophoneGain().also { it.retire() }
    private val acceptingCallbacks = AtomicBoolean(true)
    private val callbacksInFlight = java.util.concurrent.atomic.AtomicInteger()
    private val callbackCleanup = AtomicReference<Runnable?>()
    private val captured = java.util.concurrent.atomic.AtomicLong(0)
    private val nonzero = java.util.concurrent.atomic.AtomicLong(0)
    @Volatile private var peak = 0
    @Volatile private var captureState = "starting"
    private var lastLog = 0L
    fun stats() = org.json.JSONObject().put("frames",captured.get()).put("nonzeroFrames",nonzero.get()).put("peakS16",peak).put("state",captureState)

    val active get() = acceptingCallbacks.get() && track != null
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
                applyProcessing(output,module,if(microphone) microphoneGain.processing else AudioProcessingSettings(echoCancellation=false))
                output.setAudioBufferCallback(MicrophoneMixer(microphoneGain, object : io.livekit.android.audio.MixerAudioBufferCallback() {
                    override fun onBufferRequest(originalBuffer: java.nio.ByteBuffer, audioFormat: Int, channelCount: Int, sampleRate: Int, bytesRead: Int, captureTimeNs: Long): BufferResponse? {
                        if (!acceptingCallbacks.get()) {
                            closedGain.onBuffer(originalBuffer,audioFormat,channelCount,sampleRate,bytesRead,captureTimeNs)
                            return null
                        }
                        callbacksInFlight.incrementAndGet()
                        try {
                        if (!acceptingCallbacks.get()) {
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
                        } finally {
                            if (callbacksInFlight.decrementAndGet() == 0) dispatchCallbackCleanup()
                        }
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
                    if (!closing) finishOutputLocked()
                }
                signalClosed()
            }
            synchronized(this) { check(!closed) { "Screen audio was superseded." } }
            android.util.Log.i("FlintAudio", "screen_audio_started microphone=$microphone")
        } catch (failure: Exception) {
            close().forEach { if (it !== failure && failure.suppressed.none { old -> old === it }) failure.addSuppressed(it) }
            throw failure
        }
    }
    @Synchronized fun microphone(enabled: Boolean) { if (!closed) {
        track?.let { applyProcessing(it,module,if(enabled) microphoneGain.processing else AudioProcessingSettings(echoCancellation=false)) }
        module.setAudioRecordEnabled(enabled)
    } }
    @Synchronized fun processing(settings: AudioProcessingSettings, microphone: Boolean) {
        check(!closed) { "Screen audio was superseded." }
        track?.let { applyProcessing(it,module,if(microphone) settings else AudioProcessingSettings(echoCancellation=false)) }
        microphoneGain.processing=settings
    }
    fun processingStatus(): String {
        if(closed || !active || microphoneGain.muted) return ""
        return try { mixedProcessingStatus(microphoneGain.processing,module.platformAudioProcessingState) }
        catch (_: Exception) { "Microphone filters requested; activation is not confirmed yet." }
    }
    /** Room.release invalidates RTCThreadToken: it must wait for this output's last SDK use. */
    fun beforeRoomRelease(action: () -> Unit) { outputClosed.invokeOnCompletion { action() } }
    suspend fun awaitClosed() = outputClosed.await()

    fun stopAcceptingCallbacks() {
        acceptingCallbacks.set(false)
    }

    private fun finishOutputLocked() {
        val pending = pendingOutput ?: return
        pendingOutput = null // one disposal owner, including reentrant close/finally
        finishingOutput = true
        try { cleanupErrors.addAll(pending.run()) } finally { finishingOutput = false }
    }
    private fun signalClosed() {
        val ready = synchronized(this) { closed && !closing && !finishingOutput && !publishing && pendingOutput == null }
        // Continuations may close Room/FGS. Never invoke them under StreamAudio's monitor.
        if (ready) outputClosed.complete(Unit)
    }
    private fun dispatchCallbackCleanup() {
        callbackCleanup.getAndSet(null)?.let {
            Dispatchers.IO.dispatch(EmptyCoroutineContext, it)
        }
    }

    fun close(): List<Exception> {
        stopAcceptingCallbacks()
        val errors = synchronized(this) { closeLocked() }
        signalClosed()
        return errors
    }
    private fun closeLocked(): List<Exception> {
        if (closed) return cleanupErrors.toList()
        closed = true
        closing = true
        val output = track; track = null
        val input = capturer; capturer = null
        if (callbacksInFlight.get() == 0) {
            finishCloseLocked(output, input)
        } else {
            // The final accepted callback schedules disposal without occupying a
            // worker while it runs. The second check handles a concurrent exit.
            callbackCleanup.set(Runnable {
                synchronized(this) { finishCloseLocked(output, input) }
                signalClosed()
            })
            if (callbacksInFlight.get() == 0) dispatchCallbackCleanup()
        }
        return cleanupErrors.toList()
    }

    private fun finishCloseLocked(output: LocalAudioTrack?, input: ScreenAudioCapturer?) {
        // A screen-only stop must not retire the Room's shared microphone gate.
        // Replace this detached output's callback with its own irreversible zero gate.
        val cleanup = SdkCleanup(cleanupDiagnostics)
            .step("stream.callback", retry = true) { output?.setAudioBufferCallback(closedGain) }
        var unpublished = false
        val unpublish = SdkCleanup(cleanupDiagnostics)
            .step("stream.unpublish") {
                if (output != null) room.localParticipant.unpublishTrack(output, true)
                unpublished = true
            }
            .step("stream.stop.fallback", retry = true) {
                // SDK removes membership before removing its sender/stopping.
                // Either kind of unpublish failure must still silence that output,
                // including if the Room's ADM callback is later reused for voice.
                if (!unpublished && output != null && output.rtcTrack?.isDisposed != true) output.stop()
            }
            .step("stream.dispose") {
                if (output != null && output.rtcTrack?.isDisposed != true) {
                    // A failed unpublish may leave SDK ownership intact. Its cleanup
                    // then owns disposal; destroying a still registered output here
                    // would race its use and cause a second dispose during Room cleanup.
                    check(room.localParticipant.trackPublications.values.none { it.track === output }) {
                        "Screen audio remains SDK-owned; Room cleanup must retire it."
                    }
                    check(output.rtcThreadToken?.isDisposed != true) { "Screen audio RTC thread is unavailable." }
                    // SDK dispatches to its RTC executor and rechecks its token/native
                    // handle there. No raw native release and no retry after an exception.
                    output.dispose()
                }
            }
        // Do not dispose a track under an in-flight publish or dispose it twice.
        // Its completion/finally owns unpublish + dispose. Room teardown waits for
        // that owner instead of invalidating its RTC token under the suspended call.
        if (publishing) pendingOutput = unpublish.step("stream.late.adm.disable", retry = true) {
            // Publication may have touched SDK recording state after close.
            // This idempotent fence still targets only the captured old Room.
            module.setAudioRecordEnabled(false)
        } else cleanup.step("stream.output") { cleanupErrors.addAll(unpublish.run()) }
        cleanup.step("stream.capturer") { input?.releaseAudioResources() }
            .step("stream.adm.disable", retry = true) { module.setAudioRecordEnabled(false) }
        cleanupErrors.addAll(cleanup.run())
        closing = false
        if (!publishing) finishOutputLocked()
    }
}

/** Called under the output owner's lifetime lock, before screen PCM is mixed in. */
internal fun applyMixedMicrophoneProcessing(track: LocalAudioTrack, module: JavaAudioDeviceModule, settings: AudioProcessingSettings) {
    val state=module.platformAudioProcessingState
    if(settings.echoCancellation && state.echoCancellation.isAvailable!=true)
        throw MicrophoneProcessingUnavailable("This device cannot cancel microphone echo while sharing system audio. Disable echo cancellation or stop system audio sharing.")
    if(settings.noiseSuppression && state.noiseSuppression.isAvailable!=true)
        throw MicrophoneProcessingUnavailable("This device cannot suppress microphone noise while sharing system audio. Use the noise gate or stop system audio sharing.")
    check(track.rtcThreadToken?.isDisposed!=true && track.rtcTrack?.isDisposed!=true) { "Microphone processing track is unavailable." }
    // AudioTrackProxy marshals SetAudioProcessingOptions to the signaling thread.
    val result=track.rtcTrack.setAudioProcessingOptions(settings.mixedCaptureOptions())
    if(!result.isSuccess) throw MicrophoneProcessingUnavailable("Microphone filters could not be applied. Disable echo/noise suppression or stop system audio sharing.")
}

/** Poll actual hardware state; accepting options alone does not prove activation. */
internal fun mixedProcessingStatus(settings: AudioProcessingSettings, state: JavaAudioDeviceModule.PlatformAudioProcessingState?): String {
    if(!settings.echoCancellation && !settings.noiseSuppression) return ""
    if(state==null) return "Microphone filters requested; activation is not confirmed yet."
    val requested=listOf(settings.echoCancellation to state.echoCancellation,settings.noiseSuppression to state.noiseSuppression).filter { it.first }
    if(requested.any { !it.second.isAvailable || it.second.isActive==false })
        return "Microphone echo/noise processing could not activate while sharing system audio. Disable those filters or stop system audio sharing."
    if(requested.any { it.second.isActive!=true })
        return "Microphone filters requested; activation is not confirmed yet."
    return ""
}
