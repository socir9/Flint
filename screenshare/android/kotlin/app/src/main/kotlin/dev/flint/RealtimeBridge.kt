package dev.flint

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import io.livekit.android.LiveKit
import io.livekit.android.LiveKitOverrides
import io.livekit.android.AudioOptions
import io.livekit.android.RoomOptions
import io.livekit.android.room.participant.AudioTrackPublishDefaults
import io.livekit.android.room.participant.VideoTrackPublishDefaults
import io.livekit.android.room.track.CameraPosition
import io.livekit.android.room.track.LocalVideoTrack
import io.livekit.android.room.track.LocalVideoTrackOptions
import io.livekit.android.room.track.VideoCaptureParameter
import io.livekit.android.room.track.VideoEncoding
import io.livekit.android.events.RoomEvent
import io.livekit.android.events.collect
import io.livekit.android.room.Room
import io.livekit.android.room.track.AudioTrack
import io.livekit.android.room.track.Track
import io.livekit.android.room.track.VideoTrack
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import io.livekit.android.room.track.screencapture.ScreenCaptureParams
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import livekit.org.webrtc.VideoSink
import livekit.org.webrtc.DefaultVideoDecoderFactory
import livekit.org.webrtc.DefaultVideoEncoderFactory
import livekit.org.webrtc.EglBase
import livekit.org.webrtc.audio.JavaAudioDeviceModule
import livekit.org.webrtc.audio.restoreSystemInput
import io.livekit.android.room.track.LocalAudioTrack

private fun nativeEncoderCodecs(@Suppress("UNUSED_PARAMETER") camera: Boolean): List<String> {
    val egl = EglBase.create()
    return try {
        // Report what the publish path can actually encode: the Room is created with
        // DefaultVideoEncoderFactory, which prefers hardware codecs and falls back to
        // software ones. Listing hardware-only codecs refused screen sharing on devices
        // without a hardware H.264 encoder even though software encoding was available.
        DefaultVideoEncoderFactory(egl.eglBaseContext,true,true)
            .supportedCodecs.map { it.name.lowercase() }
    } finally { egl.release() }
}

/** Credentials remain in memory, and every command is scoped to one Rust call id. */
class RealtimeBridge @JvmOverloads constructor(private val activity: RtcHost,
    private val encoderCodecs: (Boolean) -> List<String> = ::nativeEncoderCodecs) {
    // The encoder codec list only depends on the capture kind: cache it per bridge.
    private val encoderCodecCache = HashMap<Boolean, List<String>>()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    // Room disconnect/release can block the caller for tens of milliseconds. They run on
    // this single worker when close() is called from the main thread; state detach and the
    // cleanup ordering stay synchronous (the owner waits on the retired deferred).
    private val teardownExecutor = java.util.concurrent.Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, "flint-rtc-teardown").apply { isDaemon = true }
    }
    // A close may have detached fields while screen-audio publish still owns a
    // native track. Later End must join that same teardown before finishing FGS.
    private val retiringMedia = java.util.concurrent.ConcurrentHashMap<String, CompletableDeferred<Unit>>()
    // One running and one conflated pending operation per control; never one waiting job per click.
    private val controls = listOf("camera","screen","microphone","volumes","processing","bitrate").associateWith {
        Channel<suspend () -> Unit>(Channel.CONFLATED)
    }
    init {
        controls.values.forEach { queue -> scope.launch {
            for (operation in queue) {
                try { operation() }
                catch (cancelled: CancellationException) { currentCoroutineContext().ensureActive() }
                // Operations catch SDK errors with their original session fence.
                catch (_: Exception) { /* A failed operation cannot kill a reusable controller. */ }
            }
        } }
    }
    @Volatile private var room: Room? = null
    @Volatile private var id = ""
    @Volatile private var closedId = ""
    @Volatile private var connected = false
    @Volatile private var remoteVideo = false
    @Volatile private var remoteAudioTracks = 0
    @Volatile private var error = ""
    private val frame = AtomicReference<ByteArray?>(null)
    @Volatile private var videoEngine: AndroidVideoEngine? = null
    @Volatile private var video: VideoTrack? = null
    private var remoteSink: VideoSink? = null
    private val remoteVideos = linkedMapOf<VideoTrack, Track.Source>()
    private var localVideo: VideoTrack? = null
    @Volatile private var localFrame: ByteArray? = null
    private val localFrames = AtomicLong(0)
    // Keep ownership validation and frame publication atomic with engine detachment.
    private val frameLock = Any()
    private val lastLocalFrame = AtomicLong(0)
    private var localSink: VideoSink? = null
    private val previewEpoch = AtomicLong(0)
    private fun detachLocalPreview() {
        previewEpoch.incrementAndGet()
        localSink?.let { sink -> localVideo?.removeRenderer(sink) }; localSink = null; localVideo = null
        synchronized(frameLock) { localFrame = null; localFrames.set(0); lastLocalFrame.set(0) }
    }
    private fun attachLocalPreview(track: VideoTrack) {
        detachLocalPreview()
        val epoch = previewEpoch.get()
        val engine = videoEngine
        val sink = VideoSink { input ->
            if (epoch == previewEpoch.get() && activity.isRtcPreviewVisible()) engine?.preview(input)
        }
        localVideo = track; localSink = sink; track.addRenderer(sink)
    }
    private fun selectRemoteVideo() {
        val next = remoteVideos.entries.firstOrNull { it.value == Track.Source.SCREEN_SHARE }?.key
            ?: remoteVideos.keys.firstOrNull()
        if (video !== next) {
            remoteSink?.let { sink -> video?.removeRenderer(sink) }
            video = next; frame.set(null)
            val engine = videoEngine
            val sink = next?.let { owner ->
                VideoSink { input ->
                    if (video === owner && activity.isRtcPreviewVisible()) engine?.receive(input)
                }
            }
            remoteSink = sink
            if (sink != null) next?.addRenderer(sink)
        }
        remoteVideo = next != null
    }
    internal fun remoteVideoSubscribed(track: VideoTrack, source: Track.Source) {
        remoteVideos[track] = source; selectRemoteVideo()
    }
    internal fun remoteVideoUnsubscribed(track: VideoTrack) {
        remoteVideos.remove(track); selectRemoteVideo()
    }
    private val lastFrame = AtomicLong(0)
    private var screenJob: Job? = null
    private var screenTargetFps = 30
    @Volatile private var streamAudio: StreamAudio? = null
    @Volatile private var drainingStreamAudio: StreamAudio? = null
    private var drainingAudioJob: Job? = null
    internal var screenAudioFactory: (Room, MicrophoneGain, String) -> StreamAudio = { current, gain, callId ->
        StreamAudio(activity, current, gain, callId, cleanupDiagnostics)
    }
    private data class PendingScreenAudio(val generation: Long, val track: VideoTrack, val bitrate: Int)
    private var pendingScreenAudio: PendingScreenAudio? = null
    @Volatile private var microphoneWanted = false
    private var captureAudio = false
    private var screenAudioBitrate = 128000
    private val receivedScreenFrames = AtomicLong(0)
    private val receivedScreenNonzero = AtomicLong(0)
    private val screenAudioSink = livekit.org.webrtc.AudioTrackSink { buffer, bits, _, _, _, _ ->
        receivedScreenFrames.incrementAndGet()
        if(bits==16) { val pcm=buffer.duplicate().order(java.nio.ByteOrder.nativeOrder()).asShortBuffer()
            var audible=false
            while(pcm.hasRemaining()) { if(kotlin.math.abs(pcm.get().toInt())>128) { audible=true;break } }
            if(audible)receivedScreenNonzero.incrementAndGet()
        }
    }
    private var screenGain = 1.0
    private var voiceGain = 1.0
    private val remoteSound = mutableMapOf<AudioTrack, Track.Source>()
    private fun applyVolumes() { remoteSound.forEach { (track, source) ->
        (track as? io.livekit.android.room.track.RemoteAudioTrack)?.setVolume(if(source == Track.Source.SCREEN_SHARE_AUDIO) screenGain else voiceGain)
    } }
    private fun retireStreamAudio(): StreamAudio? = synchronized(this) {
        pendingScreenAudio = null
        val old = streamAudio ?: return@synchronized null
        if (old === drainingStreamAudio) return@synchronized null
        // Keep the owner discoverable by End until native disposal has finished.
        old.stopAcceptingCallbacks()
        drainingStreamAudio = old
        old
    }

    private suspend fun startStreamAudio(current: Room, callId: String, track: VideoTrack, bitrate: Int) {
        val audio = synchronized(this) {
            if (room !== current || id != callId) return
            screenAudioFactory(current, microphoneGain, callId).also { streamAudio = it }
        }
        audio.start(track, microphoneWanted, bitrate)
    }

    private fun drainStreamAudio(current: Room, old: StreamAudio) {
        teardownExecutor.execute { old.close() }
        val resume = scope.launch(start = CoroutineStart.LAZY) {
            old.awaitClosed()
            mediaMutex.withLock {
                val next = synchronized(this@RealtimeBridge) {
                    if (room !== current || streamAudio !== old) return@withLock
                    streamAudio = null
                    drainingStreamAudio = null
                    pendingScreenAudio.also { pendingScreenAudio = null }
                }
                if (next != null && screenOwner == next.generation && captures.live("screen", next.generation)) {
                    try {
                        startStreamAudio(current, id, next.track, next.bitrate)
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (failure: Exception) {
                        if (room === current && captures.owns("screen", next.generation)) {
                            failScreenCapture(current, next.generation, failure)
                        }
                    }
                } else {
                    try {
                        applyMicrophone(current, microphoneWanted && !microphoneRequiresUserAction)
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (_: Exception) {
                        synchronized(this@RealtimeBridge) {
                            if (room === current) {
                                microphoneWanted = false
                                microphoneGain.muted = true
                                activity.microphoneChanged(id, false)
                                error = "Could not restore the microphone after screen sharing."
                            }
                        }
                    }
                }
            }
        }
        synchronized(this) {
            if (room !== current || streamAudio !== old) {
                resume.cancel()
                return
            }
            drainingAudioJob = resume
        }
        resume.invokeOnCompletion {
            synchronized(this) { if (drainingAudioJob === resume) drainingAudioJob = null }
        }
        resume.start()
    }
    @Volatile private var captures = CaptureFence()
    private val mediaMutex = Mutex()
    internal val cleanupDiagnostics = CleanupDiagnostics()
    private var cameraOwner = 0L
    private var screenOwner = 0L
    @Volatile private var microphoneGain = MicrophoneGain()

    private suspend fun applyMicrophone(current: Room, enabled: Boolean) {
        val owner: String; val epoch: Long; val intent: Long; val gain: MicrophoneGain
        synchronized(this) {
            check(room === current) { "Microphone request was superseded." }
            owner = id; epoch = connectionEpoch.get(); intent = microphoneIntent.get(); gain = microphoneGain
        }
        fun owns() = room === current && id == owner && epoch == connectionEpoch.get() && intent == microphoneIntent.get()
        if (enabled) activity.requireForeground(owner)
        synchronized(this) {
            check(owns()) { "Microphone request was superseded." }
            if (!enabled) gain.muted = true
            // Serialize the final enable with synchronous teardown, not just
            // the check before a JNI worker can replace this Room.
            (current.lkObjects.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(enabled)
            if (enabled) current.localParticipant.getOrCreateDefaultAudioTrack().also {
                it.applyOptions(gain.processing.captureOptions()).getOrThrow()
                it.setAudioBufferCallback(gain)
            }
        }
        val published = current.localParticipant.setMicrophoneEnabled(enabled)
        val stale = synchronized(this) {
            (!owns()).also { stale -> if (stale) {
                if (room !== current || epoch != connectionEpoch.get()) gain.retire() else gain.muted = true
                (current.lkObjects.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
            } }
        }
        if (stale) {
            // Only the captured Room: a late SDK completion must not touch new.
            current.localParticipant.setMicrophoneEnabled(false)
            return
        }
        check(published) { "Microphone publication failed" }
    }

    /** Final startup admission; no suspended ACK/publication may restore revoked intent. */
    internal suspend fun completeStartup(current: Room, owner: String, epoch: Long,
        microphone: Boolean, transport: Long, intent: Long) {
        fun owns() = room === current && id == owner && epoch == connectionEpoch.get()
        fun unchanged() = transport == transportEpoch.get() && intent == microphoneIntent.get()
        activity.requireForeground(owner)
        if (!owns()) return
        var enabled = microphone && unchanged() && !microphoneRequiresUserAction
        applyMicrophone(current, enabled)
        if (!owns()) return
        if (enabled && !unchanged()) {
            enabled = false
            applyMicrophone(current, false)
            if (!owns()) return
        }
        synchronized(this) {
            if (!owns()) return
            if (enabled && !unchanged()) return
            microphoneWanted = enabled; microphoneGain.muted = !enabled
            activity.microphoneChanged(owner, enabled)
            // A reconnect interrupted startup must finish through Reconnected.
            if (transport == transportEpoch.get()) connected = true
        }
    }

    private fun refreshPreview(current: Room) {
        val source = if (screenOwner != 0L) Track.Source.SCREEN_SHARE else Track.Source.CAMERA
        val track = current.localParticipant.getTrackPublication(source)?.track as? VideoTrack
        if (track != null && track === localVideo && (screenOwner != 0L || cameraOwner != 0L)) return
        detachLocalPreview()
        if (track != null && (screenOwner != 0L || cameraOwner != 0L)) attachLocalPreview(track)
    }

    private suspend fun stopSource(current: Room, source: String) {
        if (source == "camera") {
            check(current.localParticipant.setCameraEnabled(false))
            cameraOwner = 0
        } else {
            val audio = retireStreamAudio()
            try {
                check(current.localParticipant.setScreenShareEnabled(false))
                screenOwner = 0
            } finally {
                // Video publication and the media mutex must not wait for PCM.
                if (audio != null) drainStreamAudio(current, audio)
            }
        }
        refreshPreview(current)
    }
    private val connectionEpoch = AtomicLong(0)
    private val transportEpoch = AtomicLong(0)
    private var eventJob: Job? = null
    @Volatile private var senderStats = "{}"
    @Volatile private var receiverStats = "{}"
    @Volatile private var fallback = ""
    private var lastStats = 0L
    @Volatile private var microphoneRequiresUserAction = false
    private val microphonePrivacyEpoch = AtomicLong(0)
    private var microphonePermission: CompletableDeferred<Boolean>? = null
    private var microphoneCancellation = CompletableDeferred<Unit>()
    private val microphoneIntent = AtomicLong(0)
    @Volatile private var microphoneFailureRequest = 0L
    @Volatile private var selectedInputId = ""
    @Volatile private var appliedInputId = ""

    private fun applyInputDevice(current: Room, deviceId: String) {
        if (deviceId.isEmpty() && appliedInputId.isEmpty()) return
        val module = current.lkObjects.audioDeviceModule as? JavaAudioDeviceModule
            ?: throw IllegalStateException("Microphone routing is unavailable.")
        if (deviceId.isEmpty()) module.restoreSystemInput()
        else module.setPreferredInputDevice(activity.inputDevice(deviceId)
            ?: throw IllegalArgumentException("Selected microphone is no longer available."))
        appliedInputId = deviceId
    }

    fun selectInputDevice(deviceId: String): String {
        if (deviceId.isNotEmpty() && activity.inputDevice(deviceId) == null)
            return "ERROR:Selected microphone is no longer available."
        selectedInputId = deviceId
        val current = room
        if (current != null && connected) {
            scope.launch {
                if (room !== current || selectedInputId != deviceId) return@launch
                try { applyInputDevice(current, deviceId) }
                catch (_: Exception) { error = "Selected microphone could not be applied." }
            }
        }
        return "OK"
    }


    private suspend fun ensureMicrophonePermission(cancelled: Deferred<Unit>? = null): Boolean {
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) return true
        val pending = microphonePermission ?: CompletableDeferred<Boolean>().also {
            microphonePermission = it
            activity.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 75)
        }
        return try {
            withTimeoutOrNull(60_000) {
                if (cancelled == null) pending.await() else select<Boolean> {
                    pending.onAwait { it }
                    cancelled.onAwait { false }
                }
            } == true
        } finally {
            if (pending.isCompleted && microphonePermission === pending) microphonePermission = null
        }
    }

    fun microphonePermissionResult() {
        microphonePermission?.complete(
            activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        )
    }

    // Codec lists are fixed per device; enumerating them creates an EGL context and media
    // codec factories, which must not happen on every join from the main thread.
    @Volatile private var cachedCodecs: String? = null

    fun codecs(): String {
        cachedCodecs?.let { return it }
        LiveKit.init(activity.applicationContext)
        val egl = EglBase.create()
        return try {
            org.json.JSONArray(DefaultVideoDecoderFactory(egl.eglBaseContext).supportedCodecs
                .map { it.name.lowercase() }.distinct()).toString().also { cachedCodecs = it }
        } finally { egl.release() }
    }
    @Synchronized fun request(action: String, payload: String): String {
        if (action == "rtcCodecs") return codecs()
        if (action == "rtcState") return if (payload != id) {
            if (payload.isNotEmpty() && payload == closedId) JSONObject().put("connected", false)
                .put("microphoneEnabled", false).put("error", "Call ended.").toString() else "{}"
        } else JSONObject()
            .put("localVideoFrames",localFrames.get()).put("connected", connected).put("remoteVideo", remoteVideo).put("remoteAudioTracks",remoteAudioTracks).put("error", error.ifEmpty { streamAudio?.processingStatus().orEmpty() })
            .put("microphoneEnabled", microphoneWanted && !microphoneGain.muted &&
                (streamAudio?.active == true || room?.localParticipant?.isMicrophoneEnabled == true))
            .put("screenAudioActive",streamAudio?.active == true)
            .put("camera", captureState("camera")).put("screen", captureState("screen"))
            .put("staleCaptureCallbacks", captures.rejected).put("inputGainPercent",microphoneGain.percent)
            .put("screenAudioCapture",streamAudio?.stats() ?: JSONObject()).put("screenTargetFps",screenTargetFps)
            .put("microphonePrivacyEpoch", microphonePrivacyEpoch.get())
            .put("microphoneRequiresUserAction", microphoneRequiresUserAction)
            .put("microphoneFailureRequest", microphoneFailureRequest)
            .put("screenAudioFrames",receivedScreenFrames.get()).put("screenAudioNonzero",receivedScreenNonzero.get()).put("screenVolume",screenGain)
            .put("sender", JSONObject(senderStats)).put("receiver", JSONObject(receiverStats)).put("fallback", fallback).toString().also {
                if(System.nanoTime()-lastStats > 1_000_000_000) {
                    lastStats=System.nanoTime(); val current=room
                    current?.getPublisherRTCStats { report -> if(room === current) senderStats=stats(report,true) }
                    current?.getSubscriberRTCStats { report -> if(room === current) receiverStats=stats(report,false) }
                }
            }
        val data = if (payload.startsWith("{")) JSONObject(payload) else JSONObject().put("id", payload)
        val commandId = data.getString("id")
        if (action == "rtcConnect") {
            // Reject malformed requests before retiring a valid existing call.
            check(commandId.isNotEmpty() && data.getString("url").isNotBlank() && data.getString("token").isNotBlank()) { "Invalid media connection." }
            activity.callStarting(commandId)
            connected = false
            val microphone = data.optBoolean("microphone", false)
            microphoneRequiresUserAction = !microphone
            val startingTransport = transportEpoch.get()
            microphoneGain.muted = true; microphoneWanted = false
            (room?.lkObjects?.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
            val epoch = connectionEpoch.incrementAndGet()
            id = commandId
            scope.launch {
                synchronized(this@RealtimeBridge) {
                    if (epoch != connectionEpoch.get()) return@launch
                    releaseResources()
                    captures = CaptureFence(); microphoneGain = MicrophoneGain().also {
                        it.processing = AudioProcessingSettings.from(data.optJSONObject("processing") ?: JSONObject())
                        it.percent = data.optDouble("inputVolume",100.0).toFloat()
                    }
                    id = commandId; error = ""
                }
                val startingIntent = microphoneIntent.get()
                if (!ensureMicrophonePermission()) {
                    synchronized(this@RealtimeBridge) {
                        if (epoch == connectionEpoch.get() && id == commandId) {
                            close(); id = commandId; error = "Microphone permission was denied or timed out."
                        }
                    }
                    return@launch
                }
                if (epoch != connectionEpoch.get() || id != commandId) return@launch
                microphoneWanted = microphone
                activity.stopMicrophoneForCall()
                LiveKit.init(activity.applicationContext)
                lateinit var engine: AndroidVideoEngine
                engine = AndroidVideoEngine(remote = { pixels ->
                    synchronized(frameLock) { if (videoEngine === engine) frame.set(pixels) }
                }, local = { pixels ->
                    synchronized(frameLock) {
                        if (videoEngine === engine) {
                            localFrame = pixels
                            localFrames.incrementAndGet()
                        }
                    }
                },
                    diagnostics = cleanupDiagnostics)
                val next = try { LiveKit.create(activity.applicationContext, overrides = LiveKitOverrides(
                    eglBase = engine.rootEgl(),
                    videoEncoderFactory = engine.encoderFactory,
                    videoDecoderFactory = engine.decoderFactory,
                    audioOptions = AudioOptions(javaAudioDeviceModuleCustomizer = { builder ->
                        builder.setUseLowLatency(true)
                    })
                ), options = RoomOptions(
                    audioTrackCaptureDefaults=microphoneGain.processing.captureOptions(),
                    audioTrackPublishDefaults=AudioTrackPublishDefaults(audioBitrate=data.optInt("bitrate",128000).coerceIn(64000,320000),dtx=false,red=true),
                    videoTrackPublishDefaults=VideoTrackPublishDefaults(videoCodec="h264",simulcast=false),
                    screenShareTrackPublishDefaults=VideoTrackPublishDefaults(videoCodec="h264",simulcast=false))) }
                catch (_: Exception) {
                    engine.close()
                    synchronized(this@RealtimeBridge) {
                        if (epoch == connectionEpoch.get() && id == commandId) error = "Android media engine could not start."
                    }
                    return@launch
                }
                synchronized(this@RealtimeBridge) {
                    if (epoch != connectionEpoch.get() || id != commandId) {
                        next.release(); engine.close(); return@launch
                    }
                    (next.lkObjects.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
                    room = next
                    synchronized(frameLock) { videoEngine = engine }
                }
                eventJob = scope.launch {
                    next.events.collect { event ->
                        handleRoomEvent(next, commandId, epoch, event)
                    }
                }
                try {
                    next.connect(data.getString("url"), data.getString("token"))
                    synchronized(this@RealtimeBridge) {
                        if (room !== next || id != commandId || epoch != connectionEpoch.get()) { next.disconnect(); return@launch }
                        val input = data.optString("device").ifEmpty { selectedInputId }
                        if (input.isNotEmpty()) selectedInputId = input
                        applyInputDevice(next, input)
                    }
                    completeStartup(next, commandId, epoch, microphone, startingTransport, startingIntent)
                } catch (_: Exception) {
                    synchronized(this@RealtimeBridge) {
                        if (room === next && id == commandId && epoch == connectionEpoch.get()) {
                            close(); id = commandId
                            error = "Android media connection failed. Reconnect the call."
                        } else next.disconnect()
                    }
                }
            }
            return "OK"
        }
        if (id != commandId) return "ERROR:Call is no longer active."
        if (action == "rtcClose") {
            val closingEpoch = connectionEpoch.incrementAndGet()
            microphoneGain.retire(); captures.close(); microphoneWanted = false
            val closingRoom = room
            SdkCleanup(cleanupDiagnostics).step("adm.disable", retry = true) {
                (closingRoom?.lkObjects?.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
            }.run()
            scope.launch { synchronized(this@RealtimeBridge) {
                if (closingEpoch == connectionEpoch.get() && id == commandId) { closedId = commandId; close() }
            } }
            return "OK"
        }
        val commandEpoch = connectionEpoch.get()
        val commandRoom = room ?: return "ERROR:Wait for the media connection."
        if (!connected && action !in listOf("rtcVideoStop","rtcInputGain","rtcVolumes","rtcProcessing","rtcBitrate") &&
            !(action == "rtcMute" && data.optBoolean("muted"))) return "ERROR:Call is disconnected."
        val commandTransport = transportEpoch.get()
        if (action == "rtcInputGain") {
            microphoneGain.percent = data.optDouble("percent",100.0).toFloat()
            return "OK"
        }
        val source = if (action == "rtcVideo") {
            if (data.getBoolean("camera")) "camera" else "screen"
        } else data.optString("source")
        val requestGeneration = data.optLong("generation")
        if (action in listOf("rtcCaptureRequest", "rtcVideoStop") && source !in listOf("camera", "screen"))
            return "ERROR:Capture source is required."
        if (action == "rtcCaptureRequest") {
            captures.request(source, requestGeneration)
            return "OK"
        }
        if (action == "rtcVideoStop" && !captures.stop(source, requestGeneration)) return "OK"
        if (action == "rtcVideo" && !captures.start(source, requestGeneration)) return "OK"
        val muteIntent = if (action == "rtcMute") {
            microphoneCancellation.complete(Unit); microphoneCancellation = CompletableDeferred()
            microphoneIntent.incrementAndGet()
        } else microphoneIntent.get()
        val permissionCancellation = if (action == "rtcVideo") captures.cancellation(source,requestGeneration) else microphoneCancellation
        if (action == "rtcMute" && data.getBoolean("muted")) microphoneGain.muted = true
        if (action == "rtcVideo" && source == "camera" &&
            activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            captures.complete(source, requestGeneration, "failed")
            activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.CAMERA), 74) }
            return "ERROR:Allow camera access, then tap Camera again."
        }
        if(action == "rtcVideo") {
            val current=room ?: return "ERROR:Wait for the media connection."
            val camera = data.optBoolean("camera")
            val send = encoderCodecCache.getOrPut(camera) { encoderCodecs(camera) }
            val requested=data.getString("codec")
            val receivers=current.remoteParticipants.values.map { peer ->
                peer.attributes["orbitchat_video_receive_codecs"]?.split(',') ?: if(requested=="h264") listOf("h264") else emptyList()
            }
            fun common(codec:String)=codec in send && (receivers.isEmpty() || receivers.all{codec in it})
            // Prefer the requested codec, then the remaining widely supported ones. Devices
            // without a hardware H.264 encoder (emulators) can still publish VP8/VP9.
            val selected=listOf(requested,"h264","vp8","vp9").distinct().firstOrNull(::common) ?: run {
                captures.complete(source, requestGeneration, "failed")
                return "ERROR:No confirmed common codec. Select H.264 or update the receiver."
            }
            fallback=if(selected!=requested) "Requested codec is unavailable; using ${selected.uppercase()}." else ""
            data.put("selectedCodec",selected)
        }
        val operation: suspend () -> Unit = operation@ {
            if (id != commandId || commandEpoch != connectionEpoch.get() || room !== commandRoom) return@operation
            // Permission awaits stay outside the media lock. Completion is fenced again below.
            val needsAudio = action == "rtcVideo" && source == "screen" && data.optBoolean("captureAudio",false)
            val needsMic = action == "rtcMute" && !data.getBoolean("muted")
            if ((needsAudio || needsMic) && !ensureMicrophonePermission(permissionCancellation)) {
                if (permissionCancellation.isCompleted) return@operation
                if (id == commandId && commandEpoch == connectionEpoch.get()) {
                    if (needsAudio && captures.owns(source,requestGeneration)) {
                        mediaMutex.withLock {
                            if (room === commandRoom && captures.owns(source,requestGeneration)) {
                                stopSource(commandRoom,source)
                                captures.complete(source,requestGeneration,"failed")
                            }
                        }
                    }
                    if (needsMic && muteIntent == microphoneIntent.get()) microphoneFailureRequest = data.optLong("muteRequest")
                    error = "Microphone/audio permission was denied or timed out."
                }
                return@operation
            }
            mediaMutex.withLock {
                if (id != commandId || commandEpoch != connectionEpoch.get() || room !== commandRoom) return@withLock
                val current = commandRoom
                try {
                    when(action) {
                        "rtcClose" -> close()
                        "rtcMute" -> {
                            if (muteIntent != microphoneIntent.get()) return@operation
                            microphoneFailureRequest = 0L
                            error = ""
                            val enabled = !data.getBoolean("muted")
                            if (enabled) {
                                activity.requireForeground(commandId)
                                if (room !== current || commandEpoch != connectionEpoch.get() || muteIntent != microphoneIntent.get() || commandTransport != transportEpoch.get()) return@withLock
                                activity.stopMicrophoneForCall()
                            }
                            val audio=streamAudio
                            if(audio?.active==true) audio.microphone(enabled)
                            else if (drainingStreamAudio == null) applyMicrophone(current, enabled)
                            if (room !== current || commandEpoch != connectionEpoch.get() || muteIntent != microphoneIntent.get()) return@withLock
                            if (enabled && commandTransport != transportEpoch.get()) {
                                microphoneGain.muted = true
                                if (audio?.active == true) audio.microphone(false)
                                else if (drainingStreamAudio == null) applyMicrophone(current,false)
                                microphoneWanted = false
                                microphoneFailureRequest = data.optLong("muteRequest")
                                error = "Call reconnected during microphone activation. Tap Unmute again."
                                return@withLock
                            }
                            synchronized(this@RealtimeBridge) {
                                if (room !== current || commandEpoch != connectionEpoch.get() || muteIntent != microphoneIntent.get() ||
                                    (enabled && commandTransport != transportEpoch.get())) return@withLock
                                microphoneWanted = enabled
                                microphoneGain.muted = !enabled
                                if (enabled) microphoneRequiresUserAction = false
                                activity.microphoneChanged(commandId, enabled)
                            }
                        }
                        "rtcBitrate" -> changeBitrate(current, data.getInt("bitrate").coerceIn(64000, 320000))
                        "rtcVolumes" -> {
                            screenGain=data.optDouble("screen",1.0).coerceIn(0.0,1.0)
                            voiceGain=data.optDouble("voice",1.0).coerceIn(0.0,1.0)
                            applyVolumes()
                        }
                        "rtcProcessing" -> {
                            val settings = AudioProcessingSettings.from(data.getJSONObject("settings"))
                            // Do not create or start a microphone just to change preferences.
                            val audio=streamAudio
                            if(audio?.active==true) audio.processing(settings,microphoneWanted)
                            else {
                                (current.localParticipant.getTrackPublication(Track.Source.MICROPHONE)?.track as? io.livekit.android.room.track.LocalAudioTrack)
                                    ?.applyOptions(settings.captureOptions())?.getOrThrow()
                                microphoneGain.processing = settings
                            }
                        }
                        "rtcCameraSwitch" -> {
                            if (!connected || commandTransport != transportEpoch.get() ||
                                !activity.isRtcPreviewVisible() ||
                                !captures.owns("camera", requestGeneration) ||
                                captures.state("camera").phase != "active") return@withLock
                            val track = current.localParticipant.getTrackPublication(Track.Source.CAMERA)
                                ?.track as? LocalVideoTrack ?: return@withLock
                            val position = if (track.options.position == CameraPosition.FRONT)
                                CameraPosition.BACK else CameraPosition.FRONT
                            track.switchCamera(position = position)
                        }
                        "rtcVideo" -> {
                            if (!captures.starting(source, requestGeneration)) return@withLock
                            // Replacement is explicit and limited to this source; the other source stays published.
                            stopSource(current, source)
                            if (room !== current || commandEpoch != connectionEpoch.get() || !captures.starting(source,requestGeneration)) return@withLock
                            val camera = source == "camera"
                            if (!camera) {
                                captureAudio = data.optBoolean("captureAudio", false)
                                screenAudioBitrate = data.optInt("audioBitrate",128000)
                            }
                            val dimensions = data.getString("resolution").split('x').map { it.toIntOrNull() }
                            val fps = data.getInt("fps").coerceIn(1, 120)
                            var width = dimensions.getOrNull(0) ?: if (camera) 1280 else 0
                            var height = dimensions.getOrNull(1) ?: if (camera) 720 else 0
                            val adaptOutput = width > 0 && height > 0
                            if (!camera) {
                                screenTargetFps = fps
                                if (!adaptOutput) {
                                    // LiveKit needs positive dimensions to select sender encodings.
                                    // Its screen capturer takes longest side first and handles rotation.
                                    val display = activity.displayMetrics()
                                    val hasDisplaySize = display.widthPixels > 0 && display.heightPixels > 0
                                    width = if (hasDisplaySize) maxOf(display.widthPixels, display.heightPixels) else 1280
                                    height = if (hasDisplaySize) minOf(display.widthPixels, display.heightPixels) else 720
                                }
                            }
                            val capture=LocalVideoTrackOptions(isScreencast=!camera,
                                deviceId=data.optString("device").takeIf{camera&&it.isNotEmpty()},
                                position=if(data.optString("position")=="back") io.livekit.android.room.track.CameraPosition.BACK else io.livekit.android.room.track.CameraPosition.FRONT,
                                captureParams=VideoCaptureParameter(width, height, fps, adaptOutput))
                            val publish=VideoTrackPublishDefaults(videoCodec=data.getString("selectedCodec"),simulcast=false,
                                videoEncoding=VideoEncoding(data.optInt("bitrate").takeIf{it>0} ?: 5000000,fps))
                            if(camera){current.localParticipant.videoTrackCaptureDefaults=capture;current.localParticipant.videoTrackPublishDefaults=publish}
                            else {current.localParticipant.screenShareTrackCaptureDefaults=capture;current.localParticipant.screenShareTrackPublishDefaults=publish}
                            if (camera) {
                                cameraOwner = requestGeneration
                                check(current.localParticipant.setCameraEnabled(true)) { "Camera publication rejected" }
                                if (room !== current || commandEpoch != connectionEpoch.get()) return@withLock
                                if (!captures.starting(source, requestGeneration)) {
                                    stopSource(current, source)
                                    if (captures.state(source).phase == "stopping") captures.complete(source,requestGeneration,"idle")
                                    return@withLock
                                }
                                // isCameraEnabled mirrors an asynchronously updated StateFlow and is
                                // still false right after a successful publication: check the
                                // synchronous publication instead.
                                check(current.localParticipant.getTrackPublication(Track.Source.CAMERA)?.track != null) { "Camera is not published" }
                                captures.complete(source, requestGeneration, "active")
                                refreshPreview(current)
                            } else {
                                check(activity.requestRtcShare(commandId, requestGeneration)) { "Another screen consent is pending" }
                            }
                        }
                        "rtcVideoStop" -> {
                            if (!captures.owns(source,requestGeneration) || captures.state(source).phase != "stopping") return@withLock
                            stopSource(current, source)
                            if (room === current && commandEpoch == connectionEpoch.get()) captures.complete(source,requestGeneration,"idle")
                        }
                    }
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (_: Exception) {
                    if (id == commandId && commandEpoch == connectionEpoch.get() && room === current &&
                        (action != "rtcMute" || muteIntent == microphoneIntent.get())) {
                        if (action == "rtcVideo" || action == "rtcVideoStop") {
                            if (!captures.owns(source,requestGeneration)) return@withLock
                            try { stopSource(current,source) }
                            catch (_: Exception) {
                                synchronized(this@RealtimeBridge) {
                                    if (id == commandId && commandEpoch == connectionEpoch.get() && room === current) close()
                                }
                            }
                            synchronized(this@RealtimeBridge) {
                                if (id == commandId && commandEpoch == connectionEpoch.get() && room === current)
                                    captures.complete(source,requestGeneration,"failed")
                            }
                        }
                        error = "Android media action failed. Retry after checking permissions."
                        if (action == "rtcMute") {
                            microphoneGain.muted = true; microphoneWanted = false
                            (current.lkObjects.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
                            microphoneFailureRequest = data.optLong("muteRequest")
                        }
                    }
                }
            }
        }
        val control = when (action) {
            "rtcVideo", "rtcVideoStop" -> source
            "rtcCameraSwitch" -> "camera"
            "rtcMute" -> "microphone"
            "rtcBitrate" -> "bitrate"
            "rtcVolumes" -> "volumes"
            "rtcProcessing" -> "processing"
            else -> return "ERROR:Unknown RTC action."
        }
        val guardedOperation: suspend () -> Unit = {
            try { operation() }
            catch (failure: MicrophoneProcessingUnavailable) {
                if(id==commandId && commandEpoch==connectionEpoch.get() && room===commandRoom) {
                    error=failure.message ?: "Microphone filters are unavailable."
                    if(action=="rtcMute") {
                        microphoneGain.muted=true;microphoneWanted=false
                        (commandRoom.lkObjects.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
                        microphoneFailureRequest=data.optLong("muteRequest")
                    }
                }
            }
            catch (cancelled: CancellationException) {
                currentCoroutineContext().ensureActive()
                if (id == commandId && commandEpoch == connectionEpoch.get() && room === commandRoom) {
                    if (action in listOf("rtcVideo","rtcVideoStop") && captures.owns(source,requestGeneration)) {
                        mediaMutex.withLock { stopSource(commandRoom,source) }
                        captures.complete(source,requestGeneration,"failed")
                        error = "Capture was cancelled by Android. Tap the source again to retry."
                    }
                    if (action == "rtcMute" && muteIntent == microphoneIntent.get()) {
                        microphoneGain.muted = true; microphoneWanted = false
                        (commandRoom.lkObjects.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
                        microphoneFailureRequest = data.optLong("muteRequest")
                        error = "Microphone activation was cancelled. Tap Unmute again to retry."
                    }
                }
            }
            catch (_: Exception) {
                synchronized(this@RealtimeBridge) {
                    if (id == commandId && commandEpoch == connectionEpoch.get() && room === commandRoom) {
                        close(); error = "Android media control failed. Reconnect the call."
                    }
                }
            }
        }
        if (controls.getValue(control).trySend(guardedOperation).isFailure) return "ERROR:Media controller is closed."
        return "OK"
    }
    private fun captureState(source: String): JSONObject {
        val state = captures.state(source)
        return JSONObject().put("generation",state.generation).put("phase",state.phase)
    }
    fun screenResult(callId: String, request: Long, result: Int, data: Intent?) {
        val epoch = connectionEpoch.get()
        val current = room ?: return
        if (callId != id || !connected || !captures.starting("screen",request)) { captures.reject(); return }
        if (screenJob?.isActive == true) { captures.reject(); return }
        screenJob = scope.launch {
            mediaMutex.withLock {
                if (callId != id || epoch != connectionEpoch.get() || room !== current || !captures.starting("screen",request)) return@withLock
                if (result != Activity.RESULT_OK || data == null) {
                    captures.complete("screen",request,"failed")
                    error = "Screen sharing permission declined."
                    return@withLock
                }
                try {
                    screenOwner = request
                    check(current.localParticipant.setScreenShareEnabled(true, ScreenCaptureParams(data,onStop={
                        scope.launch {
                            mediaMutex.withLock {
                                if(room === current && callId == id && epoch == connectionEpoch.get() && screenOwner == request) {
                                    stopSource(current,"screen")
                                    captures.complete("screen",request,"idle")
                                }
                            }
                        }
                    }))) { "Screen publication rejected" }
                    if (room !== current || epoch != connectionEpoch.get()) return@withLock
                    if (!captures.starting("screen",request)) {
                        stopSource(current,"screen")
                        if (captures.state("screen").phase == "stopping") captures.complete("screen",request,"idle")
                        return@withLock
                    }
                    val track = current.localParticipant.getTrackPublication(Track.Source.SCREEN_SHARE)?.track as? VideoTrack
                        ?: error("Screen track unavailable")
                    if(captureAudio) {
                        val deferred = synchronized(this@RealtimeBridge) {
                            if (room !== current || epoch != connectionEpoch.get()) return@withLock
                            if (drainingStreamAudio == null) false else {
                                pendingScreenAudio = PendingScreenAudio(request, track, screenAudioBitrate)
                                true
                            }
                        }
                        if (!deferred) startStreamAudio(current, callId, track, screenAudioBitrate)
                        if (room !== current || epoch != connectionEpoch.get()) return@withLock
                        if (!captures.starting("screen",request)) {
                            stopSource(current,"screen")
                            captures.complete("screen",request,"idle")
                            return@withLock
                        }
                    }
                    captures.complete("screen",request,"active")
                    refreshPreview(current)
                    error = ""
                } catch (cancelled: CancellationException) { throw cancelled }
                catch (failure: Exception) {
                    if(room === current && epoch == connectionEpoch.get()) {
                        failScreenCapture(current, request, failure)
                    }
                }
            }
        }
    }

    private suspend fun failScreenCapture(current: Room, request: Long, failure: Exception) {
        stopSource(current, "screen")
        captures.complete("screen", request, "failed")
        error = if (failure is MicrophoneProcessingUnavailable) failure.message.orEmpty()
            else "Screen sharing audio/video could not start. Check capture and audio permissions."
    }
    // Validate and dispatch together: an old callback waiting for this monitor
    // must not apply close/reconnect to a replacement that acquired it first.
    internal fun handleRoomEvent(next: Room, commandId: String, epoch: Long, event: RoomEvent) {
        // A synchronous SDK callback must unwind its current unpublish/dispose
        // before it may close the Room/FGS. Dispatch before taking Bridge as a
        // worker may still hold StreamAudio's monitor. Revalidate when dispatched.
        if (SdkCleanup.onSdkStack()) {
            scope.launch(Dispatchers.Main) { yield(); handleRoomEvent(next, commandId, epoch, event) }
            return
        }
        synchronized(this) {
            if (room !== next || id != commandId || epoch != connectionEpoch.get()) return
            when (event) {
                is RoomEvent.TrackSubscribed -> if (event.track is VideoTrack) {
                    remoteVideoSubscribed(event.track as VideoTrack,event.publication.source)
                }
                else if(event.track is AudioTrack){remoteAudioTracks++;remoteSound[event.track as AudioTrack]=event.publication.source;if(event.publication.source==Track.Source.SCREEN_SHARE_AUDIO)(event.track as AudioTrack).addSink(screenAudioSink);applyVolumes()}
                is RoomEvent.TrackUnsubscribed -> if (event.track is VideoTrack) {
                    remoteVideoUnsubscribed(event.track as VideoTrack)
                }
                else if(event.track is AudioTrack){remoteAudioTracks=maxOf(0,remoteAudioTracks-1);(event.track as AudioTrack).removeSink(screenAudioSink);remoteSound.remove(event.track)}
                is RoomEvent.Reconnecting -> reconnecting()
                is RoomEvent.Reconnected -> reconnected()
                is RoomEvent.Disconnected -> close()
                else -> Unit
            }
        }
    }
    @Synchronized internal fun reconnecting() {
        connected = false
        microphoneRequiresUserAction = true
        microphonePrivacyEpoch.incrementAndGet()
        microphoneWanted = false; microphoneGain.muted = true
        microphoneIntent.incrementAndGet(); microphoneCancellation.complete(Unit)
        (room?.lkObjects?.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
        activity.microphoneChanged(id, false)
        activity.transportChanged(id, true)
        val reconnectRoom = room
        controls.getValue("microphone").trySend {
            mediaMutex.withLock { if (room === reconnectRoom && reconnectRoom != null) {
                streamAudio?.microphone(false) ?: applyMicrophone(reconnectRoom, false)
            } }
        }
        transportEpoch.incrementAndGet()
        val current = room
        val pending = listOf("camera","screen").map { it to captures.state(it) }
            .filter { it.second.phase == "requested" || it.second.phase == "starting" }
        captures.invalidatePending()
        pending.forEach { (source,state) -> controls.getValue(source).trySend {
            mediaMutex.withLock {
                if (current != null && room === current && captures.owns(source,state.generation) && captures.state(source).phase == "failed") stopSource(current,source)
            }
        } }
        microphonePermission?.complete(false)
    }
    @Synchronized internal fun reconnected() { if (room != null && id.isNotEmpty()) { connected = true; activity.transportChanged(id, false) } }
    fun isConnected(): Boolean = connected
    fun usesCallMicrophone() = connected && microphoneWanted && !microphoneGain.muted
    fun microphoneLevel() = microphoneGain.level()
    @Synchronized internal fun localVoiceInput(callId: String): LocalVoiceInput? =
        if (callId == id && usesCallMicrophone()) microphoneGain.listen() else null

    // LiveKit 2.29 exposes the existing WebRTC sender to its module. Adjust
    // its encodings in place without touching capture, mute or permission.
    @Suppress("INVISIBLE_MEMBER", "INVISIBLE_REFERENCE")
    private fun changeBitrate(current: Room, bitrate: Int) {
        current.audioTrackPublishDefaults = AudioTrackPublishDefaults(audioBitrate = bitrate, dtx = false, red = true)
        screenAudioBitrate = bitrate
        for (source in listOf(Track.Source.MICROPHONE, Track.Source.SCREEN_SHARE_AUDIO)) {
            val track = current.localParticipant.getTrackPublication(source)?.track as? LocalAudioTrack ?: continue
            val sender = track.sender ?: continue
            val parameters = sender.parameters
            parameters.encodings.forEach { it.maxBitrateBps = bitrate }
            check(sender.setParameters(parameters)) { "Audio bitrate change failed." }
        }
    }
    fun frame(): ByteArray? = frame.getAndSet(null)
    fun recycleFrame(buffer: ByteArray) { videoEngine?.recycleFrame(buffer) }
    fun localFrame(): ByteArray? {
        if (!activity.isRtcPreviewVisible()) return null
        // The same camera frame stays in the field until the next one arrives:
        // hand it out once so the caller does not re-copy identical pixels.
        // The counter pair is reset from other threads, so read it under a lock.
        synchronized(frameLock) {
            val current = localFrames.get()
            if (current == lastLocalFrame.get()) return null
            lastLocalFrame.set(current)
            return localFrame
        }
    }
    private fun onMainThread() = Thread.currentThread().name == "main"
    private fun logTeardown(message: String) {
        // Diagnostics must never break teardown (android.util.Log is not mocked on the JVM).
        try { android.util.Log.i("FlintCall", message) } catch (_: Exception) { }
    }
    private fun stats(report:livekit.org.webrtc.RTCStatsReport,sender:Boolean):String {
        val out=report.statsMap.values.firstOrNull{it.type==(if(sender)"outbound-rtp" else "inbound-rtp") && it.members["kind"]=="video"} ?: return "{}"
        val values=out.members;val codec=report.statsMap[values["codecId"] as? String]?.members?.get("mimeType")
        val result=JSONObject()
        if(codec is String)result.put("codec",codec)
        for(key in arrayOf("framesPerSecond","framesEncoded","framesDecoded","framesDropped","framesReceived","powerEfficientDecoder","frameWidth","frameHeight","packetsSent","packetsLost","jitter","encoderImplementation","decoderImplementation","powerEfficientEncoder")) {
            val value=values[key];if(value is Number||value is Boolean||value is String)result.put(key,value)
        }
        return result.toString()
    }
    @Synchronized fun closeIfOwned(owner: String) { if (owner.isNotEmpty() && id == owner) close() }
    @Synchronized internal fun closeIfOwned(owner: String, completed: () -> Unit) {
        if (owner.isNotEmpty() && id == owner) close(completed)
        else retiringMedia[owner]?.invokeOnCompletion { completed() } ?: completed()
    }
    @Synchronized fun close() = close {}
    private fun close(completed: () -> Unit) {
        val started = (System.nanoTime() / 1_000_000)
        val closing = id
        if (closing.isNotEmpty()) closedId = closing
        val retired = CompletableDeferred<Unit>()
        if (closing.isNotEmpty()) retiringMedia[closing] = retired
        connectionEpoch.incrementAndGet()
        microphoneIntent.incrementAndGet()
        releaseResources {
            SdkCleanup(cleanupDiagnostics).step("call.closed") { activity.callClosed(closing) }
                .step("media.complete") {
                    retired.complete(Unit)
                    if (closing.isNotEmpty()) retiringMedia.remove(closing, retired)
                }.step("owner.complete", action = completed).run()
            logTeardown("teardown_worker_ms=${(System.nanoTime() / 1_000_000) - started} " +
                "thread=${Thread.currentThread().name}")
        }
        logTeardown("teardown_main_ms=${(System.nanoTime() / 1_000_000) - started} " +
            "thread=${Thread.currentThread().name}")
    }
    private fun releaseResources(completed: () -> Unit = {}) {
        // Retire before any external operation. Detach ALL fields before SDK callbacks
        // can reenter: every action below closes only its captured old resource.
        microphoneGain.retire()
        microphoneIntent.incrementAndGet(); previewEpoch.incrementAndGet()
        val oldCaptures = captures
        val screen = screenJob; screenJob = null
        val deferredAudio = drainingAudioJob; drainingAudioJob = null
        val events = eventJob; eventJob = null
        val cancellation = microphoneCancellation; microphoneCancellation = CompletableDeferred()
        val permission = microphonePermission; microphonePermission = null
        val preview = localVideo; val previewSink = localSink; localVideo = null; localSink = null
        val remote = video; val sink = remoteSink; video = null; remoteSink = null
        val audio = streamAudio; streamAudio = null
        drainingStreamAudio = null
        pendingScreenAudio = null
        audio?.stopAcceptingCallbacks()
        val sound = remoteSound.keys.toList(); remoteSound.clear()
        val previousRoom = room; room = null
        val engine = synchronized(frameLock) {
            val retired = videoEngine
            videoEngine = null
            frame.set(null)
            localFrame = null
            localFrames.set(0)
            lastLocalFrame.set(0)
            retired
        }
        remoteVideos.clear()
        receivedScreenFrames.set(0); receivedScreenNonzero.set(0)
        microphoneWanted = false; microphoneFailureRequest = 0L; appliedInputId = ""
        connected = false; remoteVideo = false; remoteAudioTracks = 0
        id = ""; cameraOwner = 0; screenOwner = 0
        senderStats = "{}"; receiverStats = "{}"; fallback = ""
        var admDisabled = false
        var roomReleased = false
        val cleanup = SdkCleanup(cleanupDiagnostics)
            .step("adm.disable", retry = true) {
                (previousRoom?.lkObjects?.audioDeviceModule as? JavaAudioDeviceModule)?.setAudioRecordEnabled(false)
                admDisabled = true
            }
            .step("capture.invalidate") { oldCaptures.close() }
            .step("screen.cancel") { screen?.cancel() }
            .step("screen.audio.cancel") { deferredAudio?.cancel() }
            .step("microphone.cancel") { cancellation.complete(Unit) }
            .step("permission.cancel") { permission?.complete(false) }
            .step("events.cancel") { events?.cancel() }
            .step("preview.remove", retry = true) { if (previewSink != null) preview?.removeRenderer(previewSink) }
            .step("renderer.remove", retry = true) { if (sink != null) remote?.removeRenderer(sink) }
        sound.forEach { track -> cleanup.step("sink.remove", retry = true) { track.removeSink(screenAudioSink) } }
        cleanup.run()
        val release = SdkCleanup(cleanupDiagnostics).step("room.disconnect", retry = true) { previousRoom?.disconnect() }
            // release may partially dispose native state; one attempt, then engine fallback.
            .step("room.release") { previousRoom?.release(); roomReleased = true }
            .step("adm.mute.fallback", retry = true) {
                // Independent Java-side silence gate if disable/release was uncertain.
                // Never release an opaque native ADM pointer twice after partial failure.
                if (!admDisabled || !roomReleased)
                    (previousRoom?.lkObjects?.audioDeviceModule as? JavaAudioDeviceModule)?.setMicrophoneMute(true)
            }
            .step("engine.close") { engine?.close() }
            .step("media.complete", action = completed)
        // No Room/token or FGS teardown may overtake an accepted PCM callback
        // or an unfinished publication's disposal owner.
        val pending: () -> Unit = {
            var screenTrack: VideoTrack? = null
            var stopped = false
            SdkCleanup(cleanupDiagnostics)
                .step("screen.video.unpublish") {
                    previousRoom?.localParticipant?.let { participant ->
                        screenTrack = participant.getTrackPublication(Track.Source.SCREEN_SHARE)?.track as? VideoTrack
                        screenTrack?.let { participant.unpublishTrack(it, true) }
                    }
                    stopped = true
                }
                .step("screen.video.disable", retry = true) {
                    if (!stopped) screenTrack?.enabled = false
                }
                .step("stream.close") { audio?.close() }.run()
            if (audio == null) release.run() else audio.beforeRoomRelease { release.run() }
        }
        val syncStarted = (System.nanoTime() / 1_000_000)
        if (onMainThread()) teardownExecutor.execute(pending)
        else pending()
        logTeardown("teardown_sync_ms=${(System.nanoTime() / 1_000_000) - syncStarted} " +
            "offloaded=${onMainThread()}")
    }
    fun destroy() { close(); controls.values.forEach { it.close() }; scope.cancel() }
}
