package dev.flint

import android.opengl.GLES20
import android.os.Handler
import android.os.HandlerThread
import livekit.org.webrtc.*
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicInteger

/** Per-call Android MediaCodec factories and bounded GPU readback workers. */
internal class AndroidVideoEngine(remote: (ByteArray) -> Unit, local: (ByteArray) -> Unit) {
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
    private fun workerClosed() { if (workers.decrementAndGet() == 0) root.release() }
    private val remoteWorker = GpuFrames("flint-video-receive", context, 960, 540, 16, remote, ::workerClosed)
    private val localWorker = GpuFrames("flint-video-preview", context, 480, 270, 100, local, ::workerClosed)
    fun receive(frame: VideoFrame) = remoteWorker.offer(frame)
    fun preview(frame: VideoFrame) = localWorker.offer(frame)
    fun close() { remoteWorker.close(); localWorker.close() }
}

/** Only the latest retained frame survives; no conversion or allocation on SDK callbacks. */
private class GpuFrames(name: String, shared: EglBase.Context, private val width: Int,
    private val height: Int, private val intervalMs: Long, private val emit: (ByteArray) -> Unit,
    private val finished: () -> Unit) {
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
                val output = ByteArray(width*height*4)
                for (y in 0 until height) { bytes.position((height-1-y)*width*4); bytes.get(output,y*width*4,width*4) }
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
        synchronized(lock) { if (closed) return; closed = true; pending?.release(); pending = null }
        handler.post {
            try { target?.release(); frames?.release(); drawer?.release(); egl?.release() }
            finally { finished(); thread.quitSafely() }
        }
    }
}
