package dev.flint

import android.opengl.GLES20
import android.os.Handler
import android.os.HandlerThread
import livekit.org.webrtc.*
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicInteger

/** Per-call Android MediaCodec factories and bounded GPU readback workers. */
internal class AndroidVideoEngine @JvmOverloads constructor(remote: (ByteArray) -> Unit, local: (ByteArray) -> Unit,
    private val diagnostics: CleanupDiagnostics = CleanupDiagnostics()) {
    private val root = EglBase.create()
    val context: EglBase.Context get() = root.eglBaseContext
    fun rootEgl(): EglBase = root
    val encoderFactory: VideoEncoderFactory = object : VideoEncoderFactory {
        private val delegate = DefaultVideoEncoderFactory(context, true, true)
        override fun getSupportedCodecs() = delegate.supportedCodecs
        override fun createEncoder(info: VideoCodecInfo): VideoEncoder? = delegate.createEncoder(info)?.also {
            android.util.Log.i("FlintVideo", "encoder codec=${info.name} implementation=${it.javaClass.simpleName}")
        }
    }
    val decoderFactory: VideoDecoderFactory = object : VideoDecoderFactory {
        private val delegate = DefaultVideoDecoderFactory(context)
        override fun getSupportedCodecs() = delegate.supportedCodecs
        override fun createDecoder(info: VideoCodecInfo): VideoDecoder? = delegate.createDecoder(info)?.also {
            android.util.Log.i("FlintVideo", "decoder codec=${info.name} implementation=${it.javaClass.simpleName}")
        }
    }
    private val workers = AtomicInteger(2)
    private val framePool = FramePool()
    private fun workerClosed() { if (workers.decrementAndGet() == 0) root.release() }
    private val remoteWorker = GpuFrames("flint-video-receive", context, 960, 540, 16, remote, ::workerClosed, diagnostics, framePool)
    private val localWorker = GpuFrames("flint-video-preview", context, 480, 270, 100, local, ::workerClosed, diagnostics)
    fun receive(frame: VideoFrame) = remoteWorker.offer(frame)
    fun recycleFrame(buffer: ByteArray) = framePool.recycle(buffer)
    fun preview(frame: VideoFrame) = localWorker.offer(frame)
    private var closed = false
    @Synchronized fun close() {
        if (closed) return
        closed = true
        SdkCleanup(diagnostics).step("gpu.remote.close") { remoteWorker.close() }
            .step("gpu.local.close") { localWorker.close() }.run()
    }
}

/** Only the latest retained frame survives; no conversion or allocation on SDK callbacks. */
private class GpuFrames(name: String, shared: EglBase.Context, private val width: Int,
    private val height: Int, private val intervalMs: Long, private val emit: (ByteArray) -> Unit,
    private val finished: () -> Unit, private val diagnostics: CleanupDiagnostics,
    private val pool: FramePool? = null) {
    private val lock = Any()
    private var pending: VideoFrame? = null
    private var scheduled = false
    private var nextDrawAt = 0L
    private var closed = false
    private val thread = HandlerThread(name).apply { start() }
    private val handler = Handler(thread.looper)
    private var egl: EglBase? = null
    private var drawer: GlRectDrawer? = null
    private var frames: VideoFrameDrawer? = null
    private var target: GlTextureFrameBuffer? = null
    private val bytes = ByteBuffer.allocateDirect(width * height * 4)
    private val draw = Runnable { renderLatest() }
    init { handler.post {
        try {
            egl = EglBase.create(shared, EglBase.CONFIG_PIXEL_BUFFER).apply { createDummyPbufferSurface(); makeCurrent() }
            drawer = GlRectDrawer(); frames = VideoFrameDrawer()
            target = GlTextureFrameBuffer(GLES20.GL_RGBA).apply { setSize(this@GpuFrames.width, this@GpuFrames.height) }
        } catch (failure: Exception) { android.util.Log.e("FlintVideo", "GPU initialization failed: ${failure.javaClass.simpleName}: ${failure.message}") }
    } }
    fun offer(frame: VideoFrame) {
        synchronized(lock) {
            if (closed) return
            frame.retain(); pending?.release(); pending = frame
            if (!scheduled) { scheduled = true; handler.postDelayed(draw, maxOf(0L,nextDrawAt-android.os.SystemClock.elapsedRealtime())) }
        }
    }
    private fun renderLatest() {
        val started = android.os.SystemClock.elapsedRealtime()
        val frame = synchronized(lock) { if (closed) null else pending.also { pending = null } }
        if (frame != null) try {
            val gpu = egl; val fbo = target; val painter = drawer; val framePainter = frames
            if (gpu != null && fbo != null && painter != null && framePainter != null) {
                gpu.makeCurrent()
                GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, fbo.frameBufferId)
                GLES20.glViewport(0, 0, width, height)
                GLES20.glClearColor(0f, 0f, 0f, 1f); GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
                val scale = minOf(width.toFloat()/frame.rotatedWidth, height.toFloat()/frame.rotatedHeight)
                val w = maxOf(1,(frame.rotatedWidth*scale).toInt()); val h = maxOf(1,(frame.rotatedHeight*scale).toInt())
                framePainter.drawFrame(frame, painter, null, (width-w)/2, (height-h)/2, w, h)
                bytes.clear(); GLES20.glReadPixels(0, 0, width, height, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, bytes)
                val output = pool?.acquire(width*height*4) ?: ByteArray(width*height*4)
                copyFlippedRows(bytes, output, width, height)
                emit(output)
                GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, 0)
            }
        } catch (failure: Exception) {
            android.util.Log.e("FlintVideo", "Frame presentation failed: ${failure.javaClass.simpleName}")
        } catch (_: OutOfMemoryError) {
            android.util.Log.e("FlintVideo", "Frame skipped: presentation memory exhausted")
        } finally { frame.release() }
        synchronized(lock) {
            nextDrawAt = started + intervalMs
            if (!closed && pending != null) handler.postDelayed(draw, maxOf(0L,nextDrawAt-android.os.SystemClock.elapsedRealtime()))
            else scheduled = false
        }
    }
    fun close() {
        val frame = synchronized(lock) {
            if (closed) return
            closed = true
            pending.also { pending = null }
        }
        val finish = SdkCleanup(diagnostics).step("gpu.shared-egl") { finished() }
            .step("gpu.thread.quit") { thread.quitSafely() }
        var accepted = false
        SdkCleanup(diagnostics).step("gpu.pending.release") { frame?.release() }
            .step("gpu.cleanup.schedule") {
                accepted = handler.post {
                    // These objects belong to the GPU handler; never free them from JNI.
                    val oldTarget = target; target = null
                    val oldFrames = frames; frames = null
                    val oldDrawer = drawer; drawer = null
                    val oldEgl = egl; egl = null
                    SdkCleanup(diagnostics).step("gpu.target.release") { oldTarget?.release() }
                        .step("gpu.frames.release") { oldFrames?.release() }
                        .step("gpu.drawer.release") { oldDrawer?.release() }
                        .step("gpu.egl.release") { oldEgl?.release() }.run()
                    finish.run()
                }
                check(accepted) { "GPU cleanup handler unavailable" }
            }.run()
        // A rejected handler cannot be kept alive indefinitely. GPU objects are
        // uncertain in this case; diagnostics retain the failure, never claim release.
        if (!accepted) finish.run()
    }
}
