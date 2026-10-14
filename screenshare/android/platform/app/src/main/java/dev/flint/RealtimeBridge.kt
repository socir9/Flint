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
import io.livekit.android.room.track.screencapture.ScreenCaptureParams
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import livekit.org.webrtc.VideoFrame
import livekit.org.webrtc.VideoSink
import livekit.org.webrtc.DefaultVideoDecoderFactory
import livekit.org.webrtc.DefaultVideoEncoderFactory
import livekit.org.webrtc.EglBase
import livekit.org.webrtc.audio.JavaAudioDeviceModule

/** Credentials remain in memory, and every command is scoped to one Rust call id. */
class RealtimeBridge(private val activity: FlintActivity) : VideoSink {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    @Volatile private var room: Room? = null
    @Volatile private var id = ""
    @Volatile private var connected = false
    @Volatile private var remoteVideo = false
    @Volatile private var remoteAudioTracks = 0
    @Volatile private var error = ""
    private val frame = AtomicReference<ByteArray?>(null)
    private var videoEngine: AndroidVideoEngine? = null
    private var video: VideoTrack? = null
    private var localVideo: VideoTrack? = null
    @Volatile private var localFrame: ByteArray? = null
    private val localFrames = AtomicLong(0)
    private val lastLocalFrame = AtomicLong(0)
    private val localSink = VideoSink { input -> if(activity.isRtcPreviewVisible()) videoEngine?.preview(input) }
    private fun detachLocalPreview() {
        localVideo?.removeRenderer(localSink); localVideo = null
        localFrame = null; localFrames.set(0); lastLocalFrame.set(0)
    }
    private fun attachLocalPreview(track: VideoTrack) {
        detachLocalPreview(); localVideo = track; track.addRenderer(localSink)
    }
    private val lastFrame = AtomicLong(0)
    private var screenJob: Job? = null
    private var screenWarmup: Job? = null
    private var screenTargetFps = 30
    @Volatile private var screenWarmupComplete = false
    @Volatile private var streamAudio: StreamAudio? = null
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
    private suspend fun stopStreamAudio(current: Room) {
        val old=streamAudio; streamAudio=null
        if(old!=null) { old.close(); check(current.localParticipant.setMicrophoneEnabled(microphoneWanted)) }
    }
    private var generation = 0L
    private val connectionEpoch = AtomicLong(0)
    private var eventJob: Job? = null
    @Volatile private var senderStats = "{}"
    @Volatile private var receiverStats = "{}"
    @Volatile private var fallback = ""
    private var lastStats = 0L
    private var microphonePermission: CompletableDeferred<Boolean>? = null
    private val microphoneIntent = AtomicLong(0)
    @Volatile private var microphoneFailureRequest = 0L
    @Volatile private var selectedInputId = ""
    @Volatile private var appliedInputId = ""

    private fun applyInputDevice(current: Room, deviceId: String) {
        if (deviceId.isEmpty()) return
        val device = activity.inputDevice(deviceId)
            ?: throw IllegalArgumentException("Selected microphone is no longer available.")
        val module = current.lkObjects.audioDeviceModule as? JavaAudioDeviceModule
            ?: throw IllegalStateException("Microphone routing is unavailable.")
        module.setPreferredInputDevice(device)
        appliedInputId = deviceId
    }

    fun selectInputDevice(deviceId: String): String {
        if (deviceId.isNotEmpty() && activity.inputDevice(deviceId) == null)
            return "ERROR:Selected microphone is no longer available."
        if (connected && deviceId.isEmpty() && appliedInputId.isNotEmpty()) {
            selectedInputId = ""
            return "ERROR:Reconnect the call to return to the system microphone."
        }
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


    private suspend fun ensureMicrophonePermission(): Boolean {
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) return true
        val pending = microphonePermission ?: CompletableDeferred<Boolean>().also {
            microphonePermission = it
            activity.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 75)
        }
        return try {
            withTimeoutOrNull(60_000) { pending.await() } == true
        } finally {
            if (microphonePermission === pending) microphonePermission = null
        }
    }

    fun microphonePermissionResult() {
        microphonePermission?.complete(
            activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        )
    }

    fun codecs(): String {
        LiveKit.init(activity.applicationContext)
        val egl = EglBase.create()
        return try {
            org.json.JSONArray(DefaultVideoDecoderFactory(egl.eglBaseContext).supportedCodecs
                .map { it.name.lowercase() }.distinct()).toString()
        } finally { egl.release() }
    }
    fun request(action: String, payload: String): String {
        if (action == "rtcCodecs") return codecs()
        if (action == "rtcState") return if (payload != id) "{}" else JSONObject()
            .put("localVideoFrames",localFrames.get()).put("connected", connected).put("remoteVideo", remoteVideo).put("remoteAudioTracks",remoteAudioTracks).put("error", error)
            .put("microphoneEnabled", microphoneWanted).put("screenAudioActive",streamAudio?.active == true)
            .put("screenAudioCapture",streamAudio?.stats() ?: JSONObject()).put("screenWarmupComplete",screenWarmupComplete).put("screenTargetFps",screenTargetFps)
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
            val epoch = connectionEpoch.incrementAndGet()
            id = commandId
            scope.launch {
                if (epoch != connectionEpoch.get()) return@launch
                close()
                id = commandId; error = ""
                val microphone = data.optBoolean("microphone", true)
                if (microphone && !ensureMicrophonePermission()) {
                    if (epoch == connectionEpoch.get()) error = "Microphone permission was denied or timed out."
                    return@launch
                }
                if (epoch != connectionEpoch.get() || id != commandId) return@launch
                microphoneWanted = microphone
                activity.stopMicrophoneForCall()
                LiveKit.init(activity.applicationContext)
                lateinit var engine: AndroidVideoEngine
                engine = AndroidVideoEngine(remote = { pixels -> if (videoEngine === engine) frame.set(pixels) },
                    local = { pixels -> if (videoEngine === engine) { localFrame = pixels; localFrames.incrementAndGet() } })
                videoEngine = engine
                val next = LiveKit.create(activity.applicationContext, overrides = LiveKitOverrides(
                    eglBase = engine.rootEgl(),
                    videoEncoderFactory = engine.encoderFactory,
                    videoDecoderFactory = engine.decoderFactory,
                    audioOptions = AudioOptions(javaAudioDeviceModuleCustomizer = { builder ->
                        builder.setUseLowLatency(true)
                    })
                ), options = RoomOptions(
                    audioTrackPublishDefaults=AudioTrackPublishDefaults(audioBitrate=data.optInt("bitrate",48000).coerceIn(16000,128000),dtx=true,red=true),
                    videoTrackPublishDefaults=VideoTrackPublishDefaults(videoCodec="h264",simulcast=false),
                    screenShareTrackPublishDefaults=VideoTrackPublishDefaults(videoCodec="h264",simulcast=false)))
                room = next
                eventJob = scope.launch {
                    next.events.collect { event ->
                        if (room !== next) return@collect
                        when (event) {
                            is RoomEvent.TrackSubscribed -> if (event.track is VideoTrack) {
                                video?.removeRenderer(this@RealtimeBridge)
                                video = event.track as VideoTrack
                                video?.addRenderer(this@RealtimeBridge); remoteVideo = true
                            }
                            else if(event.track is AudioTrack){remoteAudioTracks++;remoteSound[event.track as AudioTrack]=event.publication.source;if(event.publication.source==Track.Source.SCREEN_SHARE_AUDIO)(event.track as AudioTrack).addSink(screenAudioSink);applyVolumes()}
                            is RoomEvent.TrackUnsubscribed -> if (event.track === video) {
                                video?.removeRenderer(this@RealtimeBridge); video = null; remoteVideo = false; frame.set(null)
                            }
                            else if(event.track is AudioTrack){remoteAudioTracks=maxOf(0,remoteAudioTracks-1);(event.track as AudioTrack).removeSink(screenAudioSink);remoteSound.remove(event.track)}
                            is RoomEvent.Disconnected -> { connected = false; remoteVideo = false; remoteAudioTracks = 0; frame.set(null) }
                            else -> Unit
                        }
                    }
                }
                try {
                    next.connect(data.getString("url"), data.getString("token"))
                    if (room !== next || id != commandId || epoch != connectionEpoch.get()) { next.disconnect(); return@launch }
                    val input = data.optString("device").ifEmpty { selectedInputId }
                    if (input.isNotEmpty()) selectedInputId = input
                    applyInputDevice(next, input)
                    check(next.localParticipant.setMicrophoneEnabled(microphone)) { "Microphone publication failed" }
                    if (room !== next || id != commandId || epoch != connectionEpoch.get()) {
                        next.disconnect()
                        return@launch
                    }
                    connected = true
                } catch (_: Exception) {
                    if (room === next) { error = "Android media connection failed. Reconnect the call."; connected = false }
                    next.disconnect()
                }
            }
            return "OK"
        }
        if (id != commandId) return "ERROR:Call is no longer active."
        if (action == "rtcClose") connectionEpoch.incrementAndGet()
        val muteIntent = if (action == "rtcMute") microphoneIntent.incrementAndGet() else microphoneIntent.get()
        if (action == "rtcVideo" && data.optBoolean("camera") &&
            activity.checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            activity.runOnUiThread { activity.requestPermissions(arrayOf(Manifest.permission.CAMERA), 74) }
            return "ERROR:Allow camera access, then tap Camera again."
        }
        if(action == "rtcVideo") {
            val current=room ?: return "ERROR:Wait for the media connection."
            val egl=EglBase.create()
            val send=try { (if(data.optBoolean("camera")) DefaultVideoEncoderFactory(egl.eglBaseContext,true,true) else livekit.org.webrtc.HardwareVideoEncoderFactory(egl.eglBaseContext,true,true)).supportedCodecs.map{it.name.lowercase()} }
                finally { egl.release() }
            val requested=data.getString("codec")
            val receivers=current.remoteParticipants.values.map { peer ->
                peer.attributes["orbitchat_video_receive_codecs"]?.split(',') ?: if(requested=="h264") listOf("h264") else emptyList()
            }
            fun common(codec:String)=receivers.isNotEmpty() && codec in send && receivers.all{codec in it}
            val selected=if(common(requested)) requested else if(common("h264")) "h264" else return "ERROR:No confirmed common codec. Select H.264 or update the receiver."
            fallback=if(selected!=requested) "Requested codec has no common Android hardware encoder; using H.264." else ""
            data.put("selectedCodec",selected)
        }
        scope.launch {
            if (id != commandId) return@launch
            try {
                val current = room ?: return@launch
                when(action) {
                    "rtcClose" -> close()
                    "rtcMute" -> {
                        if (muteIntent != microphoneIntent.get()) return@launch
                        microphoneFailureRequest = 0L
                        error = ""
                        val enabled = !data.getBoolean("muted")
                        if (enabled && !ensureMicrophonePermission()) {
                            if (room === current && id == commandId && muteIntent == microphoneIntent.get()) {
                                error = "Microphone permission was denied or timed out."
                                microphoneFailureRequest = data.optLong("muteRequest")
                            }
                            return@launch
                        }
                        if (room !== current || id != commandId || muteIntent != microphoneIntent.get()) return@launch
                        if (enabled) activity.stopMicrophoneForCall()
                        val audio=streamAudio
                        if(audio?.active==true) audio.microphone(enabled)
                        else check(current.localParticipant.setMicrophoneEnabled(enabled)) { "Microphone publication failed" }
                        microphoneWanted = enabled
                    }
                    "rtcVolumes" -> {
                        screenGain=data.optDouble("screen",1.0).coerceIn(0.0,1.0)
                        voiceGain=data.optDouble("voice",1.0).coerceIn(0.0,1.0)
                        applyVolumes()
                    }
                    "rtcVideo" -> {
                        stopStreamAudio(current)
                        captureAudio = !data.getBoolean("camera") && data.optBoolean("captureAudio", false)
                        screenAudioBitrate = data.optInt("audioBitrate",128000)
                        if(captureAudio && !ensureMicrophonePermission()) { error="Allow audio permission to share application sound."; return@launch }
                        if(room !== current || id != commandId) return@launch
                        screenWarmup?.cancel();screenWarmup=null
                        screenJob?.cancel(); screenJob = null
                        generation = data.getLong("generation")
                        val camera=data.getBoolean("camera")
                        val dimensions=data.getString("resolution").split('x').mapNotNull{it.toIntOrNull()}
                        val fps=data.getInt("fps").coerceIn(1,120)
                        screenTargetFps=fps;screenWarmupComplete=false
                        val width=dimensions.getOrNull(0) ?: if(camera)1280 else 0
                        val height=dimensions.getOrNull(1) ?: if(camera)720 else 0
                        val capture=LocalVideoTrackOptions(isScreencast=!camera,
                            deviceId=data.optString("device").takeIf{camera&&it.isNotEmpty()},
                            captureParams=VideoCaptureParameter(width,height,if(camera)fps else minOf(fps,15),width!=0))
                        val publish=VideoTrackPublishDefaults(videoCodec=data.getString("selectedCodec"),simulcast=false,
                            videoEncoding=VideoEncoding(data.optInt("bitrate").takeIf{it>0} ?: 5000000,fps))
                        if(camera){current.localParticipant.videoTrackCaptureDefaults=capture;current.localParticipant.videoTrackPublishDefaults=publish}
                        else {current.localParticipant.screenShareTrackCaptureDefaults=capture;current.localParticipant.screenShareTrackPublishDefaults=publish}
                        if (data.getBoolean("camera")) current.localParticipant.setCameraEnabled(true)
                        else activity.requestRtcShare(commandId, generation)
                    }
                    "rtcVideoStop" -> {
                        stopStreamAudio(current)
                        generation++
                        screenWarmup?.cancel();screenWarmup=null
                        screenJob?.cancel(); screenJob = null
                        detachLocalPreview()
                        current.localParticipant.setCameraEnabled(false)
                        current.localParticipant.setScreenShareEnabled(false)
                    }
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                if (id == commandId && (action != "rtcMute" || muteIntent == microphoneIntent.get())) {
                    error = "Android media action failed. Retry after checking permissions."
                    if (action == "rtcMute") microphoneFailureRequest = data.optLong("muteRequest")
                }
            }
        }
        return "OK"
    }
    fun screenResult(callId: String, request: Long, result: Int, data: Intent?) {
        if (callId != id || request != generation) return
        screenJob?.cancel()
        screenJob = scope.launch {
            if (callId != id || request != generation) return@launch
            if (result != Activity.RESULT_OK || data == null) { error = "Screen sharing permission declined."; return@launch }
            val current = room ?: return@launch
            try {
                check(current.localParticipant.setScreenShareEnabled(true, ScreenCaptureParams(data,onStop={
                    scope.launch { if(room === current && callId==id && request==generation) stopStreamAudio(current) }
                }))) { "Screen publication rejected" }
                if (room !== current || callId != id || request != generation) {
                    current.localParticipant.setScreenShareEnabled(false)
                    return@launch
                }
                val track = current.localParticipant.getTrackPublication(Track.Source.SCREEN_SHARE)?.track as? VideoTrack
                    ?: error("Screen track unavailable")
                attachLocalPreview(track)
                screenWarmup?.cancel()
                screenWarmup=scope.launch {
                    delay(2000)
                    if(room === current && callId==id && request==generation) {
                        val screen=track as? io.livekit.android.room.track.LocalVideoTrack
                        if(screen!=null) {
                            val metrics=android.util.DisplayMetrics()
                            activity.windowManager.defaultDisplay.getRealMetrics(metrics)
                            val parameters=screen.options.captureParams
                            val portrait=metrics.widthPixels<metrics.heightPixels
                            val width=if(parameters.width==0)metrics.widthPixels else if(portrait)parameters.height else parameters.width
                            val height=if(parameters.height==0)metrics.heightPixels else if(portrait)parameters.width else parameters.height
                            screen.options=screen.options.copy(captureParams=screen.options.captureParams.copy(maxFps=screenTargetFps))
                            screen.capturer.changeCaptureFormat(width,height,screenTargetFps)
                            screenWarmupComplete=true
                            android.util.Log.i("FlintVideo","screen_warmup_completed target_fps=$screenTargetFps")
                        }
                    }
                }
                if(captureAudio) {
                    val audio=StreamAudio(activity,current);streamAudio=audio
                    audio.start(track,microphoneWanted,screenAudioBitrate)
                    if(room !== current || callId != id || request != generation) { audio.close(); if(streamAudio===audio)streamAudio=null; return@launch }
                }
                error = ""
            }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (failure: Exception) {
                if(room === current && callId == id) {
                    stopStreamAudio(current)
                    current.localParticipant.setScreenShareEnabled(false)
                    error = "Screen sharing audio/video could not start. Check capture and audio permissions."
                    android.util.Log.e("FlintAudio","screen_audio_start_failed: ${failure.javaClass.simpleName}")
                }
            }
        }
    }
    fun isConnected(): Boolean = connected
    fun frame(): ByteArray? = frame.getAndSet(null)
    fun localFrame(): ByteArray? = if(activity.isRtcPreviewVisible()) localFrame else null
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
    override fun onFrame(input: VideoFrame) { if(activity.isRtcPreviewVisible()) videoEngine?.receive(input) }
    fun close() {
        screenWarmup?.cancel();screenWarmup=null
                        screenJob?.cancel(); screenJob = null
        microphoneIntent.incrementAndGet(); microphoneFailureRequest = 0L; appliedInputId = ""
        microphonePermission?.complete(false); microphonePermission = null
        eventJob?.cancel(); eventJob = null
        detachLocalPreview()
        video?.removeRenderer(this); video = null
        streamAudio?.close(); streamAudio=null; remoteSound.keys.forEach { it.removeSink(screenAudioSink) };remoteSound.clear();receivedScreenFrames.set(0);receivedScreenNonzero.set(0); microphoneWanted=false
        room?.disconnect(); room?.release(); room = null
        val engine = videoEngine; videoEngine = null; engine?.close()
        connected = false; remoteVideo = false; remoteAudioTracks = 0; frame.set(null); id = ""; generation++
        senderStats="{}";receiverStats="{}";fallback=""
    }
    fun destroy() { close(); scope.cancel() }
}
