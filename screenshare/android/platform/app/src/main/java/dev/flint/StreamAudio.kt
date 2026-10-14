package dev.flint

import android.content.Intent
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
internal class StreamAudio(private val activity: FlintActivity, private val room: Room) {
    private var capturer: ScreenAudioCapturer? = null
    private var track: LocalAudioTrack? = null
    val active get() = track != null
    private val module get() = room.lkObjects.audioDeviceModule as JavaAudioDeviceModule

    suspend fun start(video: VideoTrack, microphone: Boolean, bitrate: Int) {
        check(Build.VERSION.SDK_INT >= 29) { "Application audio requires Android 10 or newer." }
        activity.startForegroundService(Intent(activity, ScreenAudioService::class.java))
        try {
            // One publication avoids sending the same SDK input mix twice.
            check(room.localParticipant.setMicrophoneEnabled(false))
            module.setAudioRecordEnabled(microphone)
            val input = ScreenAudioCapturer.createFromScreenShareTrack(video)
                ?: error("Screen audio projection unavailable")
            capturer = input
            val output = room.localParticipant.createAudioTrack("screen-playback",
                LocalAudioTrackOptions(noiseSuppression=false,echoCancellation=false,autoGainControl=false,highPassFilter=false,typingNoiseDetection=false))
            track = output
            output.setAudioBufferCallback(input)
            check(room.localParticipant.publishAudioTrack(output, AudioTrackPublishOptions(
                source=Track.Source.SCREEN_SHARE_AUDIO, audioBitrate=bitrate.coerceIn(64000,320000), dtx=false, red=true)))
            android.util.Log.i("FlintAudio", "screen_audio_started microphone=$microphone")
        } catch (failure: Exception) { close(); throw failure }
    }
    fun microphone(enabled: Boolean) { module.setAudioRecordEnabled(enabled) }
    fun close() {
        track?.setAudioBufferCallback(null)
        track?.let { room.localParticipant.unpublishTrack(it, true) }; track = null
        capturer?.releaseAudioResources(); capturer = null
        module.setAudioRecordEnabled(true)
        activity.stopService(Intent(activity, ScreenAudioService::class.java))
    }
}
