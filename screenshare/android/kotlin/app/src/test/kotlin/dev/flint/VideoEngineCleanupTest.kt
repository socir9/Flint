package dev.flint

import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import livekit.org.webrtc.*
import org.junit.Assert.*
import org.junit.Test
import org.mockito.Mockito.*

/** Real engine/worker close methods, detached synthetic resources; no constructor/EGL/host GPU. */
class VideoEngineCleanupTest {
    private class Egl(private val close: () -> Unit) : EglBase {
        override fun release() = close()
        override fun createSurface(surface: android.view.Surface) {}
        override fun createSurface(surface: android.graphics.SurfaceTexture) {}
        override fun createDummyPbufferSurface() {}
        override fun createPbufferSurface(width: Int, height: Int) {}
        override fun getEglBaseContext(): EglBase.Context? = null
        override fun hasSurface() = false
        override fun surfaceWidth() = 0
        override fun surfaceHeight() = 0
        override fun releaseSurface() {}
        override fun makeCurrent() {}
        override fun detachCurrent() {}
        override fun swapBuffers() {}
        override fun swapBuffers(timestamp: Long) {}
    }
    private fun set(value:Any,name:String,data:Any) {value.javaClass.getDeclaredField(name).also{it.isAccessible=true}.set(value,data)}
    private fun engine(fault:String,reject:Boolean=false) {
        mockStatic(Log::class.java).use {
            val diagnostics=CleanupDiagnostics();val order=mutableListOf<String>();val counts=mutableMapOf<String,Int>()
            fun hit(name:String) {order.add(name);counts[name]=(counts[name]?:0)+1;if(name.substringBefore('.')==fault)throw IllegalStateException(fault)}
            val engine=mock(AndroidVideoEngine::class.java,CALLS_REAL_METHODS)
            set(engine,"diagnostics",diagnostics);set(engine,"workers",java.util.concurrent.atomic.AtomicInteger(2))
            set(engine,"root",Egl{hit("root")})
            val completed=engine.javaClass.getDeclaredMethod("workerClosed").also{it.isAccessible=true}
            val queue=java.util.ArrayDeque<Runnable>()
            @Suppress("UNCHECKED_CAST") val workerClass=Class.forName("dev.flint.GpuFrames") as Class<Any>
            val threads=mutableListOf<HandlerThread>()
            for(index in 0..1) {
                val worker=mock(workerClass,CALLS_REAL_METHODS)
                val thread=mock(HandlerThread::class.java);threads.add(thread)
                val handler=mock(Handler::class.java)
                doAnswer{if(reject)false else {queue.add(it.getArgument(0));true}}.`when`(handler).post(any())
                val target=mock(GlTextureFrameBuffer::class.java);val frames=mock(VideoFrameDrawer::class.java);val drawer=mock(GlRectDrawer::class.java)
                doAnswer{hit("target.$index");null}.`when`(target).release()
                doAnswer{hit("frames.$index");null}.`when`(frames).release()
                doAnswer{hit("drawer.$index");null}.`when`(drawer).release()
                doAnswer{hit("quit.$index");true}.`when`(thread).quitSafely()
                for((name,value) in listOf("lock" to Any(),"thread" to thread,"handler" to handler,"diagnostics" to diagnostics,
                    "finished" to {completed.invoke(engine);Unit},"target" to target,"frames" to frames,"drawer" to drawer,"egl" to Egl{hit("egl.$index")})) set(worker,name,value)
                set(engine,if(index==0)"remoteWorker" else "localWorker",worker)
            }
            engine.close();engine.close()
            while(queue.isNotEmpty())queue.removeFirst().run()
            threads.forEach{verify(it,times(1)).quitSafely()}
            assertEquals(1,counts["root"])
            for(index in 0..1) {
                assertEquals(1,counts["quit.$index"])
                if(!reject) {
                    for(name in listOf("target","frames","drawer","egl"))assertEquals("$name/$index",1,counts["$name.$index"])
                    assertTrue(order.indexOf("target.$index")<order.indexOf("frames.$index"))
                    assertTrue(order.indexOf("frames.$index")<order.indexOf("drawer.$index"))
                    assertTrue(order.indexOf("drawer.$index")<order.indexOf("egl.$index"))
                    assertTrue(order.indexOf("egl.$index")<order.indexOf("quit.$index"))
                }
            }
            assertEquals(if(fault=="root")1L else 2L,diagnostics.total)
            assertTrue(diagnostics.failures().all{it.uncertain})
        }
    }
    @Test fun eachGpuReleaseFailureStillReleasesOtherObjectsAndQuitsBothThreads() {
        for(fault in listOf("target","frames","drawer","egl","root"))engine(fault)
    }
    @Test fun rejectedCleanupHandlerStillQuitsAndRecordsUncertainGpuRelease() {engine("schedule",reject=true)}
}
