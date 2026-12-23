package dev.flint

import android.Manifest
import android.app.AppOpsManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.AtomicFile
import android.util.Log
import io.livekit.android.room.Room
import kotlinx.coroutines.*
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test
import org.mockito.Mockito.*
import java.io.File

/** Real process owner and 5s admission timeout; Android IPC is mocked, never device acceptance. */
@OptIn(ExperimentalCoroutinesApi::class)
class ReplacementMediaOrderTest {
    private suspend fun TestScope.owner(test: suspend TestScope.(CallSession, Context) -> Unit) {
        Dispatchers.setMain(StandardTestDispatcher(testScheduler))
        // The OS Intent envelope is IPC; retain the real session/token admission.
        val uriBuilder = mockConstruction(android.net.Uri.Builder::class.java, withSettings().defaultAnswer(RETURNS_SELF))
        val intent = mockConstruction(android.content.Intent::class.java, withSettings().defaultAnswer(RETURNS_SELF))
        try {
            mockStatic(Looper::class.java).use { loop ->
                loop.`when`<Looper> { Looper.getMainLooper() }.thenReturn(mock(Looper::class.java))
                mockStatic(SystemClock::class.java).use {
                    mockStatic(Log::class.java).use {
                        mockConstruction(Handler::class.java).use {
                            mockConstruction(AtomicFile::class.java).use {
                                val context = mock(Context::class.java)
                                `when`(context.applicationContext).thenReturn(context)
                                `when`(context.noBackupFilesDir).thenReturn(File("owned-test-session"))
                                `when`(context.getSystemService(AppOpsManager::class.java)).thenReturn(mock(AppOpsManager::class.java))
                                `when`(context.checkSelfPermission(Manifest.permission.RECORD_AUDIO)).thenReturn(PackageManager.PERMISSION_GRANTED)
                                val constructor = CallSession::class.java.getDeclaredConstructor(Context::class.java)
                                constructor.isAccessible = true
                                val session = constructor.newInstance(context)
                                session.lifecycle.visibility(true)
                                try { test(session, context) }
                                finally { session.bridge.destroy() }
                            }
                        }
                    }
                }
            }
        } finally { intent.close(); uriBuilder.close(); Dispatchers.resetMain() }
    }

    private fun withOwner(test: suspend TestScope.(CallSession, Context) -> Unit) = runTest {
        owner(test)
    }
    private fun CallSession.start(id: String) {
        callStarting(id)
        bridge.javaClass.getDeclaredField("id").also { it.isAccessible = true }.set(bridge, id)
    }

    private fun set(value: Any, name: String, data: Any) {
        value.javaClass.getDeclaredField(name).also { it.isAccessible = true }.set(value, data)
    }
    @Test fun changingAudioSettingsKeepsTheRoomAndDoesNotStartRecording() = withOwner { session, _ ->
        session.start("ongoing")
        val bridge = session.bridge
        val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
        val module = mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        val record = mock(module.javaClass.getField("audioInput").type)
        set(module, "audioInput", record)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        set(bridge, "room", room)
        set(bridge, "connected", true)
        set(bridge, "appliedInputId", "12")
        set(bridge, "selectedInputId", "12")
        assertEquals("OK", bridge.selectInputDevice(""))
        runCurrent()
        assertTrue(mockingDetails(record).invocations.any {
            it.method.name == "setPreferredDevice" && it.arguments.single() == null
        })
        assertEquals("OK", bridge.request("rtcBitrate", """{"id":"ongoing","bitrate":192000}"""))
        runCurrent()
        verify(room).audioTrackPublishDefaults = io.livekit.android.room.participant.AudioTrackPublishDefaults(
            audioBitrate = 192000, dtx = false, red = true)
        verify(module, never()).setAudioRecordEnabled(true)
        verify(room, never()).disconnect()
        assertTrue(bridge.isConnected())
    }

    private suspend fun TestScope.replacement(session: CallSession, worker: Boolean, closeOnly: Boolean = false, pauseDisable: Boolean = false, rejection: String? = null) {
        val bridge = session.bridge
        session.start("old")
        val admission = async { session.requireForeground("old") }; runCurrent()
        val service = mock(CallForegroundService::class.java)
        val handler = mock(Handler::class.java)
        val mainLooper = Looper.getMainLooper()
        `when`(Looper.myLooper()).thenReturn(mainLooper)
        set(service, "owner", "old"); set(service, "lastStart", 7); set(service, "main", handler)
        doCallRealMethod().`when`(service).finish(anyString())
        assertTrue(session.serviceReady("old", service)); runCurrent(); admission.await()
        val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
        val module = mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        val track = mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        `when`(room.localParticipant.getOrCreateDefaultAudioTrack()).thenReturn(track)
        set(bridge, "room", room); set(bridge, "connected", true)
        val recording = java.util.concurrent.atomic.AtomicBoolean(false)
        val published = java.util.concurrent.atomic.AtomicBoolean(false)
        val outgoing = java.util.concurrent.atomic.AtomicReference<io.livekit.android.audio.AudioBufferCallback>()
        val events = java.util.Collections.synchronizedList(mutableListOf<String>())
        val released = java.util.concurrent.atomic.AtomicBoolean(false)
        doAnswer { published.set(false); events.add("disconnect"); null }.`when`(room).disconnect()
        doAnswer { released.set(true); events.add("release"); null }.`when`(room).release()
        doAnswer { recording.set(it.getArgument(0)); events.add("adm="+recording.get()); null }.`when`(module).setAudioRecordEnabled(anyBoolean())
        doAnswer { outgoing.set(it.getArgument(0)); null }.`when`(track).setAudioBufferCallback(any())
        `when`(room.localParticipant.setMicrophoneEnabled(anyBoolean())).thenAnswer { published.set(it.getArgument(0)); true }
        `when`(room.localParticipant.isMicrophoneEnabled).thenAnswer { published.get() }
        fun sample(): Int {
            val bytes = java.nio.ByteBuffer.allocateDirect(2).order(java.nio.ByteOrder.nativeOrder()).putShort(0,16000)
            outgoing.get().onBuffer(bytes, 2, 1, 48000, 2, 0)
            return bytes.getShort(0).toInt()
        }
        // Establish actual explicit unmute through production Bridge, after real ACK.
        assertEquals("OK", bridge.request("rtcMute", """{"id":"old","muted":false,"muteRequest":1}"""))
        runCurrent()
        assertTrue(recording.get()); assertTrue(published.get()); assertEquals(16000,sample())
        events.clear()
        if (rejection != null) {
            if (rejection == "background") session.lifecycle.visibility(false)
            val bad = when (rejection) {
                "missing-url" -> """{"id":"new","token":"fixture"}"""
                "empty-token" -> """{"id":"new","url":"fixture","token":""}"""
                else -> """{"id":"new","url":"fixture","token":"fixture"}"""
            }
            assertTrue(session.request("rtcConnect",bad).startsWith("ERROR:"))
            assertEquals("old",session.lifecycle.id)
            assertTrue(recording.get()); assertTrue(published.get()); assertEquals(16000,sample())
            verify(room,never()).disconnect(); verify(room,never()).release(); verify(service,never()).finish(anyString())
            session.end("old"); assertNull(CallSession::class.java.getDeclaredField("owner").also {it.isAccessible=true}.get(session))
            return
        }
        val atStop = java.util.concurrent.atomic.AtomicReference<List<Any>>()
        val stopped = java.util.concurrent.atomic.AtomicInteger(0)
        doAnswer {
            events.add("stopForeground")
            stopped.incrementAndGet()
            atStop.set(listOf(recording.get(),published.get(),sample(),released.get()))
            println("REPRO worker=$worker stopForeground recording=${recording.get()} published=${published.get()} pcm=${sample()} lifecycle=${session.lifecycle.id} room_released=${released.get()}")
            null
        }.`when`(service).stopForeground(anyInt())
        val payload = """{"id":"new","url":"synthetic-unused","token":"synthetic-unused","microphone":false}"""
        fun command(): String = if (closeOnly) { session.end("old"); "OK" } else bridge.request("rtcConnect",payload)
        val beforeDisable = java.util.concurrent.CountDownLatch(1)
        val allowDisable = java.util.concurrent.CountDownLatch(1)
        if (pauseDisable) doAnswer {
            beforeDisable.countDown()
            check(allowDisable.await(10,java.util.concurrent.TimeUnit.SECONDS))
            recording.set(false); events.add("adm=false"); null
        }.`when`(module).setAudioRecordEnabled(false)
        if (!worker) {
            assertEquals("OK", command())
        } else {
            val queued = java.util.concurrent.atomic.AtomicReference<Runnable>()
            val posted = java.util.concurrent.CountDownLatch(1)
            val resume = java.util.concurrent.CountDownLatch(1)
            doAnswer {
                queued.set(it.getArgument(0)); posted.countDown()
                check(resume.await(10, java.util.concurrent.TimeUnit.SECONDS)); true
            }.`when`(handler).post(any())
            val executor = java.util.concurrent.Executors.newSingleThreadExecutor()
            val future = executor.submit(java.util.concurrent.Callable {
                mockStatic(Looper::class.java).use { loop ->
                    loop.`when`<Looper> { Looper.getMainLooper() }.thenReturn(mainLooper)
                    loop.`when`<Looper?> { Looper.myLooper() }.thenReturn(null)
                    command()
                }
            })
            try {
                if (pauseDisable) {
                    assertTrue(beforeDisable.await(10,java.util.concurrent.TimeUnit.SECONDS))
                    assertEquals(0,stopped.get()); assertEquals(1L,posted.count)
                    assertTrue(recording.get()) // preempted before the ADM disable takes effect
                    assertEquals(0,sample()) // PCM gate must already have completed
                    allowDisable.countDown()
                }
                assertTrue(posted.await(10, java.util.concurrent.TimeUnit.SECONDS))
                // Main handles the posted real Java finish while JNI worker is preempted.
                queued.get().run()
                // The worker is still preempted immediately after posting finish.
                assertNotNull(atStop.get())
            } finally { allowDisable.countDown(); resume.countDown() }
            try { assertEquals("OK",future.get(10,java.util.concurrent.TimeUnit.SECONDS)) }
            finally { executor.shutdownNow(); assertTrue(executor.awaitTermination(10,java.util.concurrent.TimeUnit.SECONDS)) }
        }
        assertEquals(1,stopped.get()); verify(service, times(1)).stopSelfResult(7)
        verify(service, never()).finish("new")
        assertFalse(recording.get()); assertEquals(0,sample())
        assertEquals(listOf(false,false,0,true),atStop.get())
        val order = inOrder(room,service)
        order.verify(room).disconnect(); order.verify(room).release(); order.verify(service).stopForeground(anyInt())
        verify(room,times(1)).disconnect(); verify(room,times(1)).release()
        // Worker finish posts a Runnable that calls the same Java method again.
        // Exactly one cleanup request and exactly one Android stop in either path.
        verify(service,times(if (worker) 2 else 1)).finish("old")
        assertFalse(published.get()); assertTrue(released.get())
        assertTrue(session.lifecycle.muted)
        // Cancel only the queued new-engine startup; the critical synchronous prefix ran for real.
        val scope = bridge.javaClass.getDeclaredField("scope").also { it.isAccessible=true }.get(bridge) as CoroutineScope
        scope.coroutineContext.cancelChildren()
        if (!closeOnly) {
            assertEquals("new",session.lifecycle.id)
            val fresh = async { session.requireForeground("new") }; runCurrent()
            assertFalse(fresh.isCompleted)
            val next = mock(CallForegroundService::class.java)
            assertTrue(session.serviceReady("new",next)); runCurrent(); fresh.await()
            assertTrue(session.lifecycle.muted)
            session.end("new"); verify(next,times(1)).finish("new"); verify(next,never()).finish("old")
        }
        assertEquals(CallLifecycle.Phase.Idle,session.lifecycle.phase)
        assertNull(CallSession::class.java.getDeclaredField("owner").also { it.isAccessible=true }.get(session))
        // Dispose deferred startup without entering synthetic-unrelated LiveKit engine code.
        // Dispatchers.Main stays paused only AFTER the synchronous defect is observed.
        bridge.destroy(); session.end("new")
        println("ORDER worker=$worker events=$events pending_startup_cancelled=true")
        println("MEDIA_ORDER worker=$worker close=$closeOnly at_stop=${atStop.get()} pending=0 old_finish=1 new_finish=${if(closeOnly)0 else 1}")
    }
    @Test fun mainReplacementMustGateOldAudioBeforeFgsStop() = withOwner { session, _ -> replacement(session, false) }
    @Test fun jniWorkerReplacementMustGateOldAudioBeforeFgsStop() = withOwner { session, _ -> replacement(session, true) }

    @Test fun preemptedWorkerCannotFinishFgsBeforeAdmGate() = withOwner { session, _ -> replacement(session,true,pauseDisable=true) }
    @Test fun oneHundredDeterministicReplacementAndCloseSchedules() = runTest {
        repeat(100) { round -> owner { session, _ -> replacement(session, round % 2 == 1, closeOnly=round % 4 >= 2) } }
        println("MEDIA_ORDER_STRESS rounds=100 replacement=50 close=50 main=50 worker=50 old_finish=100 new_finish=50 pending=0")
    }

    @Test fun invalidOrForbiddenConnectPreservesTheExistingCall() = runTest {
        for (reason in listOf("background","missing-url","empty-token")) owner { session, _ -> replacement(session,false,rejection=reason) }
    }
    @Test fun retiredGainAndScreenAudioCannotRestartOldAdm() = withOwner { session, _ ->
        val gain = MicrophoneGain().also { it.muted=false }
        gain.retire(); gain.muted=false // simulate a stale continuation after teardown
        val bytes=java.nio.ByteBuffer.allocateDirect(2).order(java.nio.ByteOrder.nativeOrder()).putShort(0,16000)
        gain.onBuffer(bytes,2,1,48000,2,0); assertEquals(0,bytes.getShort(0).toInt())
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val audio=StreamAudio(session,room,gain,"old")
        audio.close(); audio.microphone(true); audio.close()
        verify(module,times(1)).setAudioRecordEnabled(false)
        verify(module,never()).setAudioRecordEnabled(true)
    }
}
