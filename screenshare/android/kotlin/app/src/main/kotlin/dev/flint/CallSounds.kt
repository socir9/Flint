package dev.flint

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer

internal enum class CallTone(val resource: Int, val usage: Int, val loop: Boolean = false) {
    Incoming(R.raw.ring, AudioAttributes.USAGE_NOTIFICATION_RINGTONE, loop = true),
    Outgoing(R.raw.ring, AudioAttributes.USAGE_VOICE_COMMUNICATION_SIGNALLING, loop = true),
    Busy(R.raw.busy, AudioAttributes.USAGE_VOICE_COMMUNICATION_SIGNALLING),
    End(R.raw.callend, AudioAttributes.USAGE_VOICE_COMMUNICATION_SIGNALLING)
}

internal data class RingingCall(val id: String, val tone: CallTone)

internal fun ringingCall(state: FlintState, foreground: Boolean): RingingCall? {
    val user = state.user ?: return null
    if (!foreground || state.connected) return null
    val current = state.call
    val incoming = state.incoming
    if (incoming?.state == "ringing" && incoming.id != current?.id) return RingingCall(incoming.id, CallTone.Incoming)
    if (current?.state == "ringing" && current.caller == user.id) return RingingCall(current.id, CallTone.Outgoing)
    return null
}

internal fun remoteCallEndTone(invite: CallInvite) = if (invite.state == "ringing") CallTone.Busy else CallTone.End

internal class CallSounds(private val context: Context) {
    private var ringing: RingingCall? = null
    private var player: MediaPlayer? = null

    fun updateRing(requested: RingingCall?) {
        if (requested == ringing) return
        ringing = requested
        if (requested != null) play(requested.tone) else releasePlayer()
    }

    fun signal(tone: CallTone) {
        if (ringing == null) play(tone)
    }

    fun stop() {
        ringing = null
        releasePlayer()
    }

    private fun play(tone: CallTone) {
        releasePlayer()
        try {
            val next = MediaPlayer()
            player = next
            next.setAudioAttributes(AudioAttributes.Builder().setUsage(tone.usage)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
            context.resources.openRawResourceFd(tone.resource).use { audio ->
                next.setDataSource(audio.fileDescriptor, audio.startOffset, audio.length)
            }
            next.isLooping = tone.loop
            next.setOnPreparedListener {
                if (player === it) {
                    try { it.start() } catch (_: IllegalStateException) { releasePlayer() }
                }
            }
            next.setOnCompletionListener { if (player === it) releasePlayer() }
            next.setOnErrorListener { failed, _, _ ->
                if (player === failed) releasePlayer()
                true
            }
            next.prepareAsync()
        } catch (_: Exception) {
            releasePlayer()
        }
    }

    private fun releasePlayer() {
        val previous = player
        player = null
        previous?.release()
    }
}
