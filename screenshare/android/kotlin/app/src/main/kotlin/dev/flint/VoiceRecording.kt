package dev.flint

import android.content.Context
import android.media.MediaRecorder
import android.os.Build
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

internal const val VOICE_MESSAGE_NAME = "Voice message.m4a"

@Suppress("DEPRECATION")
internal suspend fun captureVoice(
    context: Context, finish: Deferred<Boolean>, onStarted: () -> Unit, accept: (StagedFile) -> Boolean
) = withContext(Dispatchers.IO) {
    val file = File.createTempFile("voice-", ".m4a", context.cacheDir)
    var kept = false
    try {
        val recorder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) MediaRecorder(context) else MediaRecorder()
        try {
            recorder.setAudioSource(MediaRecorder.AudioSource.MIC)
            recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
            recorder.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
            recorder.setAudioChannels(1)
            recorder.setAudioSamplingRate(24_000)
            recorder.setAudioEncodingBitRate(48_000)
            recorder.setOutputFile(file)
            recorder.prepare()
            recorder.start()
            withContext(Dispatchers.Main.immediate) { onStarted() }
            val save = withTimeoutOrNull(120_000L) { finish.await() } ?: true
            if (!save) return@withContext
            try {
                recorder.stop()
            } catch (failure: RuntimeException) {
                throw IOException("The recording was too short. Try again.", failure)
            }
        } finally {
            recorder.release()
        }
        val digest = MessageDigest.getInstance("SHA-256")
        val buffer = ByteArray(8192)
        file.inputStream().use { input ->
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                digest.update(buffer, 0, count)
            }
        }
        val staged = StagedFile(file, VOICE_MESSAGE_NAME, "audio/mp4", digest.digest().hex())
        withContext(Dispatchers.Main.immediate) { kept = accept(staged) }
    } finally {
        if (!kept) file.delete()
    }
}
