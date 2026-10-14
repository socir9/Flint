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
    @Volatile private var frame: ByteArray? = null
    private var video: VideoTrack? = null
    private var localVideo: VideoTrack? = null
    @Volatile private var localFrame: ByteArray? = null
    private val localFrames = AtomicLong(0)
    private val lastLocalFrame = AtomicLong(0)
    private val localSink = VideoSink { input ->
        val now = System.nanoTime()
        if (now - lastLocalFrame.get() >= 100_000_000) {
            lastLocalFrame.set(now)
            localFrame = preview(input)
            if (localFrames.incrementAndGet() == 1L) android.util.Log.i("FlintMedia", "screen_preview_first_frame width=${input.buffer.width} height=${input.buffer.height}")
        }
    }
    private fun detachLocalPreview() {
        localVideo?.removeRenderer(localSink); localVideo = null
        localFrame = null; localFrames.set(0); lastLocalFrame.set(0)
    }
    private fun attachLocalPreview(track: VideoTrack) {
        detachLocalPreview(); localVideo = track; track.addRenderer(localSink)
    }
    private val lastFrame = AtomicLong(0)
    private var screenJob: Job? = null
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
        val probe = LiveKit.create(activity.applicationContext)
        val egl = EglBase.create()
        return try {
            org.json.JSONArray(DefaultVideoDecoderFactory(egl.eglBaseContext).supportedCodecs
                .map { it.name.lowercase() }.distinct()).toString()
        } finally { egl.release(); probe.release() }
    }
    fun request(action: String, payload: String): String {
        if (action == "rtcCodecs") return codecs()
        if (action == "rtcState") return if (payload != id) "{}" else JSONObject()
            .put("localVideoFrames",localFrames.get()).put("connected", connected).put("remoteVideo", remoteVideo).put("remoteAudioTracks",remoteAudioTracks).put("error", error)
            .put("microphoneEnabled", room?.localParticipant?.isMicrophoneEnabled == true)
            .put("microphoneFailureRequest", microphoneFailureRequest)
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
                activity.stopMicrophoneForCall()
                val next = LiveKit.create(activity.applicationContext, overrides = LiveKitOverrides(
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
                            else if(event.track is AudioTrack){remoteAudioTracks++}
                            is RoomEvent.TrackUnsubscribed -> if (event.track === video) {
                                video?.removeRenderer(this@RealtimeBridge); video = null; remoteVideo = false; frame = null
                            }
                            else if(event.track is AudioTrack){remoteAudioTracks=maxOf(0,remoteAudioTracks-1)}
                            is RoomEvent.Disconnected -> { connected = false; remoteVideo = false; remoteAudioTracks = 0; frame = null }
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
            val send=try { DefaultVideoEncoderFactory(egl.eglBaseContext,true,true).supportedCodecs.map{it.name.lowercase()} }
                finally { egl.release() }
            val requested=data.getString("codec")
            val receivers=current.remoteParticipants.values.map { peer ->
                peer.attributes["orbitchat_video_receive_codecs"]?.split(',') ?: if(requested=="h264") listOf("h264") else emptyList()
            }
            fun common(codec:String)=receivers.isNotEmpty() && codec in send && receivers.all{codec in it}
            val selected=if(common(requested)) requested else if(common("h264")) "h264" else return "ERROR:No confirmed common codec. Select H.264 or update the receiver."
            fallback=if(selected!=requested) "Requested codec unavailable; using H.264." else ""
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
                        check(current.localParticipant.setMicrophoneEnabled(enabled)) { "Microphone publication failed" }
                    }
                    "rtcVideo" -> {
                        screenJob?.cancel(); screenJob = null
                        generation = data.getLong("generation")
                        val camera=data.getBoolean("camera")
                        val dimensions=data.getString("resolution").split('x').mapNotNull{it.toIntOrNull()}
                        val fps=data.getInt("fps").coerceIn(1,120)
                        val width=dimensions.getOrNull(0) ?: if(camera)1280 else 0
                        val height=dimensions.getOrNull(1) ?: if(camera)720 else 0
                        val capture=LocalVideoTrackOptions(isScreencast=!camera,
                            deviceId=data.optString("device").takeIf{camera&&it.isNotEmpty()},
                            captureParams=VideoCaptureParameter(width,height,fps,width!=0))
                        val publish=VideoTrackPublishDefaults(videoCodec=data.getString("selectedCodec"),simulcast=false,
                            videoEncoding=VideoEncoding(data.optInt("bitrate").takeIf{it>0} ?: 5000000,fps))
                        if(camera){current.localParticipant.videoTrackCaptureDefaults=capture;current.localParticipant.videoTrackPublishDefaults=publish}
                        else {current.localParticipant.screenShareTrackCaptureDefaults=capture;current.localParticipant.screenShareTrackPublishDefaults=publish}
                        if (data.getBoolean("camera")) current.localParticipant.setCameraEnabled(true)
                        else activity.requestRtcShare(commandId, generation)
                    }
                    "rtcVideoStop" -> {
                        generation++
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
                check(current.localParticipant.setScreenShareEnabled(true, ScreenCaptureParams(data))) { "Screen publication rejected" }
                if (room !== current || callId != id || request != generation) {
                    current.localParticipant.setScreenShareEnabled(false)
                    return@launch
                }
                val track = current.localParticipant.getTrackPublication(Track.Source.SCREEN_SHARE)?.track as? VideoTrack
                    ?: error("Screen track unavailable")
                attachLocalPreview(track)
                error = ""
            }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (_: Exception) { error = "Screen sharing could not start." }
        }
    }
    fun isConnected(): Boolean = connected
    fun frame(): ByteArray? = frame
    fun localFrame(): ByteArray? = localFrame
    private fun stats(report:livekit.org.webrtc.RTCStatsReport,sender:Boolean):String {
        val out=report.statsMap.values.firstOrNull{it.type==(if(sender)"outbound-rtp" else "inbound-rtp") && it.members["kind"]=="video"} ?: return "{}"
        val values=out.members;val codec=report.statsMap[values["codecId"] as? String]?.members?.get("mimeType")
        val result=JSONObject()
        if(codec is String)result.put("codec",codec)
        for(key in arrayOf("framesPerSecond","framesEncoded","framesDecoded","frameWidth","frameHeight","packetsSent","packetsLost","jitter","encoderImplementation","decoderImplementation","powerEfficientEncoder")) {
            val value=values[key];if(value is Number||value is Boolean||value is String)result.put(key,value)
        }
        return result.toString()
    }
    override fun onFrame(input: VideoFrame) {
        val now = System.nanoTime()
        if (now - lastFrame.get() < 100_000_000 || !lastFrame.compareAndSet(lastFrame.get(), now)) return
        frame = preview(input)
    }
    // UI thumbnails only. The encoder continues to consume the original track.
    private fun preview(input: VideoFrame): ByteArray? {
        val rotatedInput = input.rotation == 90 || input.rotation == 270
        val source = input.buffer
        val fit = minOf(1.0, (if (rotatedInput) 270.0 else 480.0) / source.width,
            (if (rotatedInput) 480.0 else 270.0) / source.height)
        val scaledWidth = maxOf(2, (source.width * fit).toInt() and -2)
        val scaledHeight = maxOf(2, (source.height * fit).toInt() and -2)
        val scaled = source.cropAndScale(0, 0, source.width, source.height, scaledWidth, scaledHeight)
        val buffer = try { scaled.toI420() } finally { scaled.release() } ?: return null
        try {
            val output = ByteArray(480 * 270 * 4)
            for (i in 3 until output.size step 4) output[i] = 255.toByte()
            val rotated = input.rotation == 90 || input.rotation == 270
            val rw = if (rotated) buffer.height else buffer.width
            val rh = if (rotated) buffer.width else buffer.height
            if (rw <= 0 || rh <= 0) return null
            val scale = minOf(480.0 / rw, 270.0 / rh)
            val dw = maxOf(1,(rw * scale).toInt()); val dh = maxOf(1,(rh * scale).toInt())
            val left = (480-dw)/2; val top = (270-dh)/2
            for (y in 0 until dh) for (x in 0 until dw) {
                val rx = x * rw / dw; val ry = y * rh / dh
                val sx: Int; val sy: Int
                when (input.rotation) {
                    90 -> { sx = ry; sy = buffer.height - 1 - rx }
                    180 -> { sx = buffer.width - 1 - rx; sy = buffer.height - 1 - ry }
                    270 -> { sx = buffer.width - 1 - ry; sy = rx }
                    else -> { sx = rx; sy = ry }
                }
                val yy = (buffer.dataY.get(sy * buffer.strideY + sx).toInt() and 255) - 16
                val u = (buffer.dataU.get(sy / 2 * buffer.strideU + sx / 2).toInt() and 255) - 128
                val v = (buffer.dataV.get(sy / 2 * buffer.strideV + sx / 2).toInt() and 255) - 128
                val i = ((y + top) * 480 + x + left) * 4
                output[i] = ((298 * yy + 409 * v + 128) shr 8).coerceIn(0,255).toByte()
                output[i+1] = ((298 * yy - 100 * u - 208 * v + 128) shr 8).coerceIn(0,255).toByte()
                output[i+2] = ((298 * yy + 516 * u + 128) shr 8).coerceIn(0,255).toByte()
            }
            return output
        } finally { buffer.release() }
    }
    fun close() {
        screenJob?.cancel(); screenJob = null
        microphoneIntent.incrementAndGet(); microphoneFailureRequest = 0L; appliedInputId = ""
        microphonePermission?.complete(false); microphonePermission = null
        eventJob?.cancel(); eventJob = null
        detachLocalPreview()
        video?.removeRenderer(this); video = null
        room?.disconnect(); room?.release(); room = null
        connected = false; remoteVideo = false; remoteAudioTracks = 0; frame = null; id = ""; generation++
        senderStats="{}";receiverStats="{}";fallback=""
    }
    fun destroy() { close(); scope.cancel() }
}
