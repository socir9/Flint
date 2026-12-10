package dev.flint

import android.media.MediaPlayer
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.widget.MediaController
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.io.File
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
internal fun VideoPlayback(file: Attachment, model: FlintModel, modifier: Modifier) {
    var local by remember(file) { mutableStateOf<File?>(null) }
    var downloadRequested by remember(file) { mutableStateOf(false) }
    var downloadError by remember(file) { mutableStateOf(false) }
    LaunchedEffect(file, downloadRequested) {
        if (!downloadRequested) return@LaunchedEffect
        try {
            local = model.videoFile(file)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            downloadError = true
        } finally {
            downloadRequested = false
        }
    }
    key(file, local) {
        VideoSurface(modifier, local, sourceFactory = { model.videoSource(file) },
            downloading = downloadRequested, downloadError = downloadError, onDownload = if (local == null) {
                { downloadError = false; downloadRequested = true }
            } else null)
    }
}

@Composable
internal fun VideoSurface(
    modifier: Modifier, local: File?, sourceFactory: () -> VideoRangeSource,
    downloading: Boolean, downloadError: Boolean, onDownload: (() -> Unit)?
) {
    val context = LocalContext.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var surface by remember { mutableStateOf<SurfaceHolder?>(null) }
    var view by remember { mutableStateOf<SurfaceView?>(null) }
    var player by remember { mutableStateOf<MediaPlayer?>(null) }
    var activeSource by remember { mutableStateOf<VideoRangeSource?>(null) }
    var ratio by remember { mutableFloatStateOf(16f / 9f) }
    var loading by remember { mutableStateOf(true) }
    var failed by remember { mutableStateOf(false) }
    val controller = remember(context) { MediaController(context) }
    DisposableEffect(controller) { onDispose(controller::hide) }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { player?.let { runCatching { it.pause() } } }

    LaunchedEffect(surface, view) {
        val holder = surface ?: return@LaunchedEffect
        val anchor = view ?: return@LaunchedEffect
        val released = CompletableDeferred<Unit>()
        val media = MediaPlayer()
        var source: VideoRangeSource? = null
        loading = true
        failed = false
        try {
            media.setDisplay(holder)
            media.setOnVideoSizeChangedListener { _, width, height ->
                if (width > 0 && height > 0) ratio = width.toFloat() / height
            }
            media.setOnPreparedListener {
                player = it
                controller.setAnchorView(anchor)
                controller.setMediaPlayer(VideoControls(it))
                controller.isEnabled = true
                if (lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) it.start()
                else loading = false
            }
            media.setOnCompletionListener { controller.show(0) }
            media.setOnInfoListener { _, what, _ ->
                when (what) {
                    MediaPlayer.MEDIA_INFO_BUFFERING_START -> loading = true
                    MediaPlayer.MEDIA_INFO_BUFFERING_END, MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START -> loading = false
                }
                false
            }
            media.setOnErrorListener { _, _, _ ->
                failed = true
                released.complete(Unit)
                true
            }
            if (local == null) {
                source = sourceFactory()
                activeSource = source
            }
            withContext(Dispatchers.IO) {
                if (source != null) media.setDataSource(source) else media.setDataSource(checkNotNull(local).path)
                media.prepareAsync()
            }
            released.await()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            failed = true
        } finally {
            source?.close()
            if (activeSource === source) activeSource = null
            if (player === media) player = null
            controller.hide()
            media.release()
            loading = false
        }
    }

    BoxWithConstraints(modifier, contentAlignment = Alignment.Center) {
        val width = minOf(maxWidth, maxHeight * ratio)
        AndroidView(
            factory = { host ->
                SurfaceView(host).apply {
                    setOnClickListener {
                        if (player != null) {
                            if (controller.isShowing) controller.hide() else controller.show()
                        }
                    }
                    holder.addCallback(object : SurfaceHolder.Callback {
                        override fun surfaceCreated(holder: SurfaceHolder) { surface = holder }
                        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit
                        override fun surfaceDestroyed(holder: SurfaceHolder) {
                            activeSource?.close()
                            if (surface === holder) surface = null
                        }
                    })
                    view = this
                }
            },
            modifier = Modifier.size(width, width / ratio)
                .testTag(if (loading || failed) "video-surface" else "video-ready"),
            onRelease = { activeSource?.close(); view = null }
        )
        when {
            downloading || loading && !failed -> CircularProgressIndicator()
            failed -> Column(horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(if (downloadError) "Couldn’t download the video." else "This video couldn’t stream.")
                if (onDownload != null) Button(onDownload) { Text("Download and play") }
            }
        }
    }
}

private class VideoControls(private val player: MediaPlayer) : MediaController.MediaPlayerControl {
    override fun start() = player.start()
    override fun pause() = player.pause()
    override fun getDuration() = player.duration
    override fun getCurrentPosition() = player.currentPosition
    override fun seekTo(position: Int) = player.seekTo(position)
    override fun isPlaying() = player.isPlaying
    override fun getBufferPercentage() = 0
    override fun canPause() = true
    override fun canSeekBackward() = true
    override fun canSeekForward() = true
    override fun getAudioSessionId() = player.audioSessionId
}
