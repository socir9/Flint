package dev.flint

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.sin

@Stable
internal class ChatAudioPlayer(
    context: Context, private val scope: CoroutineScope, private val load: suspend (Attachment) -> File
) {
    var selected by mutableStateOf<String?>(null)
        private set
    var loading by mutableStateOf(false)
        private set
    var playing by mutableStateOf(false)
        private set
    var failed by mutableStateOf(false)
        private set
    var position by mutableIntStateOf(0)
        private set
    private val durations = mutableStateMapOf<String, Int>()
    private val manager = context.getSystemService(AudioManager::class.java)
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()
    private val focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(attributes)
        .setOnAudioFocusChangeListener { change -> if (change < 0 && playing) pause() }.build()
    private var hasFocus = false
    private var player: MediaPlayer? = null
    private var loadJob: Job? = null
    private var ticker: Job? = null

    fun duration(id: String): Int = durations[id] ?: 0

    fun toggle(file: Attachment) {
        if (selected == file.id && !failed) {
            if (loading) close()
            else if (playing) pause()
            else player?.let(::start)
            return
        }
        close()
        selected = file.id
        loading = true
        loadJob = scope.launch {
            try {
                val source = load(file)
                val audio = MediaPlayer().also { player = it }
                audio.setAudioAttributes(attributes)
                audio.setDataSource(source.path)
                audio.setOnPreparedListener {
                    if (player !== it) return@setOnPreparedListener
                    loading = false
                    durations[file.id] = it.duration.coerceAtLeast(0)
                    start(it)
                }
                audio.setOnCompletionListener {
                    if (player === it) {
                        stopTicking()
                        position = 0
                    }
                }
                audio.setOnErrorListener { sourcePlayer, _, _ ->
                    if (player === sourcePlayer) fail()
                    true
                }
                audio.prepareAsync()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                fail()
            }
        }
    }

    fun seek(fraction: Float): Boolean {
        val duration = selected?.let(::duration) ?: return false
        if (loading || failed || duration <= 0) return false
        val audio = player ?: return false
        position = (fraction.coerceIn(0f, 1f) * duration).toInt()
        audio.seekTo(position)
        return true
    }

    private fun start(audio: MediaPlayer) {
        if (!hasFocus) hasFocus = manager?.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        if (manager != null && !hasFocus) return
        try {
            audio.start()
            playing = true
            ticker?.cancel()
            ticker = scope.launch {
                while (playing) {
                    position = audio.currentPosition
                    delay(40)
                }
            }
        } catch (_: IllegalStateException) {
            fail()
        }
    }

    fun pause() {
        if (loading) {
            close()
            return
        }
        if (playing) player?.pause()
        stopTicking()
    }

    private fun stopTicking() {
        playing = false
        ticker?.cancel()
        ticker = null
        if (hasFocus) manager?.abandonAudioFocusRequest(focus)
        hasFocus = false
    }

    private fun fail() {
        stopTicking()
        player?.release()
        player = null
        loading = false
        failed = true
    }

    fun close() {
        loadJob?.cancel()
        loadJob = null
        stopTicking()
        player?.release()
        player = null
        loading = false
        failed = false
        selected = null
        position = 0
    }
}

@Composable
internal fun InlineAudio(
    file: Attachment, player: ChatAudioPlayer, palette: ChatPalette, modifier: Modifier,
    onInteract: () -> Unit, save: @Composable () -> Unit
) {
    val colors = MaterialTheme.colorScheme
    val active = player.selected == file.id
    val playing = active && player.playing
    val loading = active && player.loading
    val failed = active && player.failed
    val playerDuration = player.duration(file.id)
    val duration = if (playerDuration > 0) playerDuration else file.voiceDurationMs ?: 0
    val name = if (file.voiceMessage) "Voice message" else file.name
    val seconds by remember(active, duration) {
        derivedStateOf { (if (active && player.position > 0) player.position else duration) / 1000 }
    }
    val fraction = remember(active, duration) {
        derivedStateOf { if (active && duration > 0) (player.position.toFloat() / duration).coerceIn(0f, 1f) else 0f }
    }
    val bars = remember(file.id) {
        val seed = (file.id.hashCode() and 127) * 0.07f
        FloatArray(23) { i -> 0.23f + 0.72f * abs(sin(i * 1.33f + seed) * sin(i * 0.61f + 1.2f)) }
    }
    Column(modifier.padding(start = 1.dp, end = 1.dp, top = 2.dp)) {
        if (!file.voiceMessage) Text(name, Modifier.padding(start = 4.dp, bottom = 3.dp),
            color = palette.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val label = when {
                loading -> "Cancel loading $name"
                playing -> "Pause $name"
                failed -> "Retry $name"
                else -> "Play $name"
            }
            FlintAction({ onInteract(); player.toggle(file) }, Modifier.size(37.dp), radius = 19, background = colors.primary) {
                if (loading) CircularProgressIndicator(Modifier.size(17.dp).semantics { contentDescription = label },
                    color = colors.onPrimary, strokeWidth = 2.dp)
                else FlintIcon(if (playing) R.drawable.flint_pause else R.drawable.flint_play,
                    label, Modifier.size(17.dp), colors.onPrimary)
            }
            Canvas(Modifier.weight(1f).height(36.dp)
                .then(if (active && playerDuration > 0 && !failed) Modifier
                    .pointerInput(player, file.id) {
                        detectTapGestures { point -> player.seek(point.x / size.width) }
                    }.semantics {
                        contentDescription = "Playback position"
                        progressBarRangeInfo = ProgressBarRangeInfo(fraction.value, 0f..1f)
                        setProgress { player.seek(it) }
                    } else Modifier)) {
                val progress = fraction.value
                val step = size.width / bars.size
                val head = progress * bars.size
                val phase = if (playing) player.position / 85f else 0f
                bars.forEachIndexed { index, base ->
                    val distance = abs(index - head)
                    val movement = if (playing && distance < 4f)
                        sin(phase + index * 0.9f) * 0.24f * (1f - distance / 4f) else 0f
                    val barHeight = (base + movement).coerceIn(0.13f, 1f) * size.height * 0.72f
                    val x = (index + 0.5f) * step
                    drawLine(if (index < head) colors.primary else palette.muted.copy(alpha = 0.62f),
                        Offset(x, (size.height - barHeight) / 2f), Offset(x, (size.height + barHeight) / 2f),
                        strokeWidth = minOf(2.4.dp.toPx(), step * 0.58f), cap = StrokeCap.Round)
                }
            }
            Text(if (duration > 0) "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}" else "–:––",
                color = palette.muted, fontSize = 11.sp, maxLines = 1)
            save()
        }
        if (failed) Text("Couldn’t play audio", color = colors.error, fontSize = 12.sp)
    }
}
