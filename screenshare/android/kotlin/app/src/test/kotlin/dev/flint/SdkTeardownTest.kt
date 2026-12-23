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
class SdkTeardownTest {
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
    @Test fun disconnectFailureMustStillReleaseDetachedRoom() = withOwner { session, _ ->
        session.start("old")
        val ack = async { session.requireForeground("old") }; runCurrent()
        val service = mock(CallForegroundService::class.java)
        val mainLooper = Looper.getMainLooper()
        `when`(Looper.myLooper()).thenReturn(mainLooper)
        set(service, "owner", "old"); set(service, "lastStart", 7)
        doCallRealMethod().`when`(service).finish(anyString())
        assertTrue(session.serviceReady("old", service)); runCurrent(); ack.await()
        val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
        set(session.bridge, "room", room)
        doThrow(IllegalStateException("injected SDK disconnect failure")).`when`(room).disconnect()
        val failure = runCatching { session.end("old") }.exceptionOrNull()
        session.end("old") // idempotent retry cannot reach the detached Room
        val releases = mockingDetails(room).invocations.count { it.method.name == "release" }
        val finishes = mockingDetails(service).invocations.count { it.method.name == "finish" }
        println("SDK_FAILURE failure=${failure?.javaClass?.simpleName} release=$releases finish=$finishes real_java_finish=true phase=${session.lifecycle.phase} room=${roomField(session.bridge)}")
        verify(service, times(1)).finish("old")
        verify(service, times(1)).stopForeground(android.app.Service.STOP_FOREGROUND_REMOVE)
        verify(service, times(1)).stopSelfResult(7)
        assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        assertNull(roomField(session.bridge))
        verify(room, times(1)).release()
    }
    private fun roomField(bridge: RealtimeBridge): Any? = bridge.javaClass.getDeclaredField("room").also { it.isAccessible=true }.get(bridge)

    @Test fun unpublishFailureMustStillDisableStreamAudioAdm() = withOwner { session, _ ->
        val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
        val module = mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val track = mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        val audio = StreamAudio(session, room, MicrophoneGain(), "old")
        set(audio, "track", track)
        val participant = room.localParticipant
        doThrow(IllegalStateException("injected SDK unpublish failure")).`when`(participant).unpublishTrack(track, true)
        val failure = runCatching { audio.close() }.exceptionOrNull()
        audio.close()
        val disables = mockingDetails(module).invocations.count { it.method.name == "setAudioRecordEnabled" }
        println("STREAM_FAILURE failure=${failure?.javaClass?.simpleName} active=${audio.active} adm_disables=$disables retry_noop=true")
        verify(module, times(1)).setAudioRecordEnabled(false)
        assertFalse(audio.active)
    }

    @Test fun synchronousSdkEventsCannotReenterDetachedRoomCleanup() = withOwner { session, _ ->
        session.start("old")
        val ack = async { session.requireForeground("old") }; runCurrent()
        val service = mock(CallForegroundService::class.java)
        assertTrue(session.serviceReady("old", service)); runCurrent(); ack.await()
        val bridge = session.bridge
        val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
        set(bridge, "room", room)
        val counter = bridge.javaClass.getDeclaredField("connectionEpoch").also {it.isAccessible=true}.get(bridge) as java.util.concurrent.atomic.AtomicLong
        val epoch = counter.get()
        val event = io.livekit.android.events.RoomEvent.Disconnected(room, null, io.livekit.android.events.DisconnectReason.CLIENT_INITIATED)
        doAnswer { bridge.handleRoomEvent(room,"old",epoch,event); null }.`when`(room).disconnect()
        doAnswer { bridge.handleRoomEvent(room,"old",epoch,event); null }.`when`(room).release()
        session.end("old")
        verify(room, times(1)).disconnect(); verify(room, times(1)).release()
        verify(service, times(1)).finish("old")
        assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        println("REENTRANT_SDK disconnect=1 release=1 finish=1 idle=true")
    }
    private fun get(value: Any, name: String): Any? = value.javaClass.getDeclaredField(name).also { it.isAccessible=true }.get(value)
    private fun pcm(gain: MicrophoneGain): Int {
        gain.muted=false // late old continuation cannot reopen the retired gate
        val bytes=java.nio.ByteBuffer.allocateDirect(2).order(java.nio.ByteOrder.nativeOrder()).putShort(0,16000)
        gain.onBuffer(bytes,2,1,48000,2,0); return bytes.getShort(0).toInt()
    }
    private suspend fun TestScope.bridgeFault(session: CallSession, fault: String, worker: Boolean=false, permanent: Boolean=false, terminal: String="end") {
        session.start("old")
        val ack=async {session.requireForeground("old")}; runCurrent()
        val service=mock(CallForegroundService::class.java)
        val mainLooper=Looper.getMainLooper(); `when`(Looper.myLooper()).thenReturn(mainLooper)
        val handler=mock(Handler::class.java)
        set(service,"owner","old");set(service,"lastStart",7);set(service,"main",handler)
        doCallRealMethod().`when`(service).finish(anyString())
        assertTrue(session.serviceReady("old",service));runCurrent();ack.await()
        val bridge=session.bridge
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        val preview=mock(io.livekit.android.room.track.VideoTrack::class.java)
        val remote=mock(io.livekit.android.room.track.VideoTrack::class.java)
        val sound=mock(io.livekit.android.room.track.AudioTrack::class.java)
        val engine=mock(AndroidVideoEngine::class.java)
        val previewSink=mock(livekit.org.webrtc.VideoSink::class.java)
        val remoteSink=mock(livekit.org.webrtc.VideoSink::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        set(bridge,"room",room);set(bridge,"videoEngine",engine)
        set(bridge,"localVideo",preview);set(bridge,"localSink",previewSink)
        set(bridge,"video",remote);set(bridge,"remoteSink",remoteSink)
        @Suppress("UNCHECKED_CAST") val sounds=get(bridge,"remoteSound") as MutableMap<io.livekit.android.room.track.AudioTrack,io.livekit.android.room.track.Track.Source>
        sounds[sound]=io.livekit.android.room.track.Track.Source.MICROPHONE
        val gain=get(bridge,"microphoneGain") as MicrophoneGain;gain.muted=false
        val events=java.util.Collections.synchronizedList(mutableListOf<String>())
        val counts=java.util.concurrent.ConcurrentHashMap<String,Int>()
        fun hit(name: String) {
            events.add(name);val n=counts.merge(name,1,Int::plus)!!
            if (name==fault && (permanent || n==1)) throw IllegalStateException("injected $name")
        }
        doAnswer {hit("adm.disable");null}.`when`(module).setAudioRecordEnabled(false)
        doAnswer {hit("adm.mute.fallback");null}.`when`(module).setMicrophoneMute(true)
        doAnswer {hit("preview.remove");null}.`when`(preview).removeRenderer(previewSink)
        doAnswer {hit("renderer.remove");null}.`when`(remote).removeRenderer(remoteSink)
        val audioSink=get(bridge,"screenAudioSink") as livekit.org.webrtc.AudioTrackSink
        doAnswer {hit("sink.remove");null}.`when`(sound).removeSink(audioSink)
        doAnswer {hit("room.disconnect");null}.`when`(room).disconnect()
        doAnswer {hit("room.release");null}.`when`(room).release()
        doAnswer {hit("engine.close");null}.`when`(engine).close()
        doAnswer {assertEquals(0,pcm(gain));events.add("stop");null}.`when`(service).stopForeground(anyInt())
        fun terminate() { when(terminal) {
            "failed" -> session.serviceFailed("old")
            "destroyed" -> session.serviceDestroyed("old",service)
            "closed" -> bridge.close()
            else -> session.end("old")
        } }
        if (!worker) terminate() else {
            val posted=java.util.concurrent.CountDownLatch(1);val resume=java.util.concurrent.CountDownLatch(1)
            val runnable=java.util.concurrent.atomic.AtomicReference<Runnable>()
            doAnswer {runnable.set(it.getArgument(0));posted.countDown();check(resume.await(10,java.util.concurrent.TimeUnit.SECONDS));true}.`when`(handler).post(any())
            val executor=java.util.concurrent.Executors.newSingleThreadExecutor()
            val task=executor.submit(java.util.concurrent.Callable {
                mockStatic(Looper::class.java).use { loop ->
                    loop.`when`<Looper>{Looper.getMainLooper()}.thenReturn(mainLooper)
                    loop.`when`<Looper?>{Looper.myLooper()}.thenReturn(null)
                    terminate()
                }
            })
            try {
                assertTrue(posted.await(10,java.util.concurrent.TimeUnit.SECONDS))
                assertEquals(0,pcm(gain));verify(engine,times(1)).close()
                runnable.get().run()
            } finally {resume.countDown()}
            try {task.get(10,java.util.concurrent.TimeUnit.SECONDS)} finally {executor.shutdownNow();assertTrue(executor.awaitTermination(10,java.util.concurrent.TimeUnit.SECONDS))}
        }
        session.end("old"); bridge.closeIfOwned("old")
        val safe=setOf("adm.disable","preview.remove","renderer.remove","sink.remove","room.disconnect")
        for (name in listOf("adm.disable","preview.remove","renderer.remove","sink.remove","room.disconnect","room.release","engine.close")) {
            assertEquals("count $name / $fault",if(name==fault && name in safe)2 else 1,counts[name])
            assertTrue("$name before FGS",events.indexOf(name)<events.indexOf("stop"))
        }
        val fallback=permanent || fault=="room.release"
        verify(module,times(if(fallback)1 else 0)).setMicrophoneMute(true)
        if(fallback)assertTrue(events.indexOf("adm.mute.fallback")<events.indexOf("stop"))
        assertEquals(1,events.count{it=="stop"});verify(service,times(1)).stopSelfResult(7)
        verify(service,times(if(worker)2 else 1)).finish("old");verify(service,never()).finish("new")
        assertEquals(CallLifecycle.Phase.Idle,session.lifecycle.phase);assertEquals(0,pcm(gain))
        val failures=bridge.cleanupDiagnostics.failures()
        assertEquals(if(fault in safe && permanent)2 else 1,failures.size)
        assertEquals(fault,failures.first().step)
        assertEquals(permanent || fault !in safe,failures.last().uncertain)
        println("FAULT worker=$worker fault=$fault permanent=$permanent order=$events pending=0 pcm=0")
    }
    @Test fun everyBridgeSdkFailureStillAttemptsRemainingResources() = runTest {
        for(fault in listOf("adm.disable","preview.remove","renderer.remove","sink.remove","room.disconnect","room.release","engine.close"))
            owner {session,_->bridgeFault(session,fault)}
    }
    @Test fun permanentAdmFailureLeavesPcmRetiredAndStillReleasesRoom() = withOwner {session,_->bridgeFault(session,"adm.disable",permanent=true)}
    @Test fun deterministicFaultSchedulesOnMainAndJniWorker() = runTest {
        repeat(40) {round->owner {session,_->bridgeFault(session,if(round%4<2)"room.disconnect" else "room.release",worker=round%2==1)}}
        println("FAULT_STRESS schedules=40 main=20 worker=20 exact_stops=40 pcm=0 pending=0")
    }
    private fun streamFault(session: CallSession, fault: String) {
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS);val participant=room.localParticipant
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val output=mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        val input=mock(io.livekit.android.audio.ScreenAudioCapturer::class.java)
        val audio=StreamAudio(session,room,MicrophoneGain(),"old")
        set(audio,"track",output);set(audio,"capturer",input)
        val counts=mutableMapOf<String,Int>();val order=mutableListOf<String>()
        fun hit(name:String) {order.add(name);counts[name]=(counts[name]?:0)+1;if(name==fault)throw IllegalStateException("injected $name")}
        doAnswer {hit("stream.callback");null}.`when`(output).setAudioBufferCallback(any())
        doAnswer {hit("stream.unpublish");null}.`when`(participant).unpublishTrack(output,true)
        doAnswer {hit("stream.capturer");null}.`when`(input).releaseAudioResources()
        doAnswer {hit("stream.adm.disable");null}.`when`(module).setAudioRecordEnabled(false)
        audio.close();audio.close();audio.microphone(true)
        for(name in listOf("stream.callback","stream.unpublish","stream.capturer","stream.adm.disable"))
            assertEquals(name,if(name==fault && name in setOf("stream.callback","stream.adm.disable"))2 else 1,counts[name])
        assertFalse(audio.active);assertNull(get(audio,"capturer"));verify(module,never()).setAudioRecordEnabled(true)
        assertTrue(order.indexOf("stream.unpublish")<order.indexOf("stream.capturer"));assertTrue(order.indexOf("stream.capturer")<order.indexOf("stream.adm.disable"))
        assertEquals(fault,audio.cleanupDiagnostics.failures().first().step)
    }
    @Test fun everyStreamFailureStillReleasesOtherResourcesWithoutRepeatingDisposal() = withOwner {session,_->
        listOf("stream.callback","stream.unpublish","stream.capturer","stream.adm.disable").forEach{streamFault(session,it)}
    }
    @Test fun cleanupSnapshotRetriesOnlyFailedIdempotentStepsAndRetainsEveryFailure() = withOwner {_,_->
        val diagnostics=CleanupDiagnostics();val calls=mutableListOf<String>();var first=true
        val cleanup=SdkCleanup(diagnostics).step("safe",retry=true){calls.add("safe");if(first){first=false;throw IllegalStateException("first")}}
            .step("dispose"){calls.add("dispose");throw IllegalArgumentException("uncertain")}
            .step("last"){calls.add("last")}
        assertEquals(2,cleanup.run().size);assertTrue(cleanup.run().isEmpty())
        assertEquals(listOf("safe","safe","dispose","last"),calls)
        assertEquals(listOf(false,true),diagnostics.failures().map{it.uncertain})
    }
    @Test fun startPreservesOriginalFailureWhenOwnCleanupFails() = withOwner {session,_->
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS);val participant=room.localParticipant
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        session.start("old");val ack=async{session.requireForeground("old")};runCurrent()
        assertTrue(session.serviceReady("old",mock(CallForegroundService::class.java)));runCurrent();ack.await()
        val primary=IllegalStateException("original start failure");val cleanup=IllegalArgumentException("cleanup failed")
        `when`(participant.setMicrophoneEnabled(false)).thenThrow(primary)
        doThrow(cleanup).`when`(module).setAudioRecordEnabled(false)
        val audio=StreamAudio(session,room,MicrophoneGain(),"old",playbackSupported=true)
        val failure=runCatching{audio.start(mock(io.livekit.android.room.track.VideoTrack::class.java),false,128000)}.exceptionOrNull()
        assertSame(primary,failure);assertTrue(primary.suppressed.any{it===cleanup})
        assertEquals(2L,audio.cleanupDiagnostics.total);assertFalse(audio.active)
        verify(module,times(2)).setAudioRecordEnabled(false)
        session.end("old")
    }
    @Test fun latePublishIsUnpublishedOnceWithoutRestartingClosedStream() = withOwner {session,_->
        session.start("old");val ack=async{session.requireForeground("old")};runCurrent()
        assertTrue(session.serviceReady("old",mock(CallForegroundService::class.java)));runCurrent();ack.await()
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS);val participant=room.localParticipant
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val output=mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        val input=mock(io.livekit.android.audio.ScreenAudioCapturer::class.java)
        `when`(participant.setMicrophoneEnabled(false)).thenReturn(true)
        `when`(participant.createAudioTrack(eq("screen-playback")?:"screen-playback",any(io.livekit.android.room.track.LocalAudioTrackOptions::class.java)?:io.livekit.android.room.track.LocalAudioTrackOptions())).thenReturn(output)
        val release=CompletableDeferred<Boolean>()
        `when`(participant.publishAudioTrack(eq(output)?:output,any(io.livekit.android.room.participant.AudioTrackPublishOptions::class.java)?:io.livekit.android.room.participant.AudioTrackPublishOptions(),isNull())).thenAnswer {
            @Suppress("UNCHECKED_CAST") val continuation=it.rawArguments.last() as kotlin.coroutines.Continuation<Boolean>
            launch {continuation.resumeWith(Result.success(release.await()))}
            kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
        }
        val gain=MicrophoneGain().also{it.muted=false}
        val audio=StreamAudio(session,room,gain,"old",playbackSupported=true,createCapturer={input},applyProcessing={_,_,_->})
        val start=async{runCatching{audio.start(mock(io.livekit.android.room.track.VideoTrack::class.java),true,128000)}};runCurrent()
        assertTrue(audio.active);audio.close();audio.close();audio.microphone(true)
        assertFalse(audio.active);verify(input,times(1)).releaseAudioResources();verify(module,times(1)).setAudioRecordEnabled(false)
        verify(participant,never()).unpublishTrack(output,true)
        release.complete(true);runCurrent();assertTrue(start.await().isFailure)
        verify(participant,times(1)).unpublishTrack(output,true);verify(input,times(1)).releaseAudioResources()
        verify(module,times(2)).setAudioRecordEnabled(false)
        verify(module,times(1)).setAudioRecordEnabled(true) // only the start before close
        session.end("old")
    }
    @Test fun concurrentEndsAndReplacementWaitForOldSnapshotAndNeverTakeNewResources() = withOwner {session,_->
        session.start("old");val ack=async{session.requireForeground("old")};runCurrent()
        val oldService=mock(CallForegroundService::class.java);assertTrue(session.serviceReady("old",oldService));runCurrent();ack.await()
        val bridge=session.bridge;val old=mock(Room::class.java,RETURNS_DEEP_STUBS);set(bridge,"room",old)
        val epoch=(get(bridge,"connectionEpoch") as java.util.concurrent.atomic.AtomicLong).get()
        val retry=java.util.concurrent.CountDownLatch(1);val proceed=java.util.concurrent.CountDownLatch(1)
        val attempts=java.util.concurrent.atomic.AtomicInteger()
        doAnswer {if(attempts.incrementAndGet()==1)throw IllegalStateException("disconnect first");retry.countDown();check(proceed.await(10,java.util.concurrent.TimeUnit.SECONDS));null}.`when`(old).disconnect()
        val executor=java.util.concurrent.Executors.newFixedThreadPool(3)
        val competingThread=java.util.concurrent.atomic.AtomicReference<Thread>()
        val ended=executor.submit(java.util.concurrent.Callable{session.end("old")})
        var replacement:java.util.concurrent.Future<String>?=null
        try {
            assertTrue(retry.await(10,java.util.concurrent.TimeUnit.SECONDS))
            executor.submit(java.util.concurrent.Callable{session.end("old")}).get(10,java.util.concurrent.TimeUnit.SECONDS)
            replacement=executor.submit(java.util.concurrent.Callable{competingThread.set(Thread.currentThread());bridge.request("rtcConnect","""{"id":"new","url":"fixture","token":"fixture"}""")})
            val deadline=System.nanoTime()+java.util.concurrent.TimeUnit.SECONDS.toNanos(10)
            while(competingThread.get()?.state!=Thread.State.BLOCKED){check(System.nanoTime()<deadline);check(!replacement.isDone);Thread.yield()}
            val bean=Class.forName("java.lang.management.ManagementFactory").getMethod("getThreadMXBean").invoke(null)
            val info=Class.forName("java.lang.management.ThreadMXBean").getMethod("getThreadInfo",java.lang.Long.TYPE).invoke(bean,competingThread.get().id)
            val lock=Class.forName("java.lang.management.ThreadInfo").getMethod("getLockInfo").invoke(info)
            assertEquals(System.identityHashCode(bridge),Class.forName("java.lang.management.LockInfo").getMethod("getIdentityHashCode").invoke(lock))
            verify(oldService,never()).finish("old")
        } finally {proceed.countDown()}
        try {ended.get(10,java.util.concurrent.TimeUnit.SECONDS);assertEquals("OK",replacement!!.get(10,java.util.concurrent.TimeUnit.SECONDS))}
        finally {executor.shutdownNow();assertTrue(executor.awaitTermination(10,java.util.concurrent.TimeUnit.SECONDS))}
        (get(bridge,"scope") as CoroutineScope).coroutineContext.cancelChildren()
        assertEquals("new",session.lifecycle.id)
        val fresh=async{session.requireForeground("new")};runCurrent();val newService=mock(CallForegroundService::class.java)
        assertTrue(session.serviceReady("new",newService));runCurrent();fresh.await()
        val newRoom=mock(Room::class.java,RETURNS_DEEP_STUBS);val newGain=MicrophoneGain().also{it.muted=false}
        set(bridge,"room",newRoom);set(bridge,"microphoneGain",newGain)
        bridge.handleRoomEvent(old,"old",epoch,io.livekit.android.events.RoomEvent.Disconnected(old,null,io.livekit.android.events.DisconnectReason.CLIENT_INITIATED))
        session.end("old");assertEquals("new",session.lifecycle.id);assertEquals(16000,pcm(newGain))
        verify(newRoom,never()).disconnect();verify(newRoom,never()).release()
        verify(old,times(2)).disconnect();verify(old,times(1)).release();verify(oldService,times(1)).finish("old");verify(oldService,never()).finish("new")
        session.end("new");verify(newService,times(1)).finish("new");assertNull(get(session,"owner"))
    }
    @Test fun serviceFailureDestroyAndCallClosedFinishEvenAfterSdkReleaseFailure() = runTest {
        for(terminal in listOf("failed","destroyed","closed")) owner {session,_->bridgeFault(session,"room.release",terminal=terminal)}
    }
    @Test fun closedStreamCannotStartAndItsOutputCannotFollowRoomUnmute() = withOwner {session,_->
        val host=mock(RtcHost::class.java);val room=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java);`when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val output=mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        val gain=MicrophoneGain().also{it.muted=false}
        val audio=StreamAudio(host,room,gain,"old",playbackSupported=true)
        set(audio,"track",output)
        var callback:io.livekit.android.audio.AudioBufferCallback?=null
        doAnswer{callback=it.getArgument(0);null}.`when`(output).setAudioBufferCallback(any())
        audio.close();assertNotNull(callback)
        assertTrue(runCatching{audio.start(mock(io.livekit.android.room.track.VideoTrack::class.java),true,128000)}.isFailure)
        verify(host,never()).requireForeground(anyString());verify(module,never()).setAudioRecordEnabled(true)
        assertEquals(16000,pcm(gain))
        val bytes=java.nio.ByteBuffer.allocateDirect(2).order(java.nio.ByteOrder.nativeOrder()).putShort(0,16000)
        callback!!.onBuffer(bytes,2,1,48000,2,0);assertEquals(0,bytes.getShort(0).toInt())
    }
    @Test fun timeoutRetainsOriginalCancellationAfterRoomReleaseFailure() = withOwner {session,_->
        session.start("old")
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS);set(session.bridge,"room",room)
        doThrow(IllegalStateException("release failed")).`when`(room).release()
        val gain=get(session.bridge,"microphoneGain") as MicrophoneGain;gain.muted=false
        val pending=async{runCatching{session.requireForeground("old")}};runCurrent()
        advanceTimeBy(4999);runCurrent();assertFalse(pending.isCompleted)
        advanceTimeBy(1);runCurrent();assertTrue(pending.await().exceptionOrNull() is TimeoutCancellationException)
        verify(room,times(1)).disconnect();verify(room,times(1)).release();assertEquals(0,pcm(gain))
        assertEquals(CallLifecycle.Phase.Idle,session.lifecycle.phase);assertNull(get(session,"owner"))
    }
    @Test fun reentrantDisconnectDuringStreamCloseWaitsUntilAllStreamCleanupWasAttempted() = withOwner {session,_->
        session.start("old");val ack=async{session.requireForeground("old")};runCurrent()
        val service=mock(CallForegroundService::class.java);assertTrue(session.serviceReady("old",service));runCurrent();ack.await()
        val bridge=session.bridge;val room=mock(Room::class.java,RETURNS_DEEP_STUBS);val participant=room.localParticipant
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java);`when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val output=mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        val input=mock(io.livekit.android.audio.ScreenAudioCapturer::class.java)
        val audio=StreamAudio(session,room,MicrophoneGain(),"old")
        set(audio,"track",output);set(audio,"capturer",input);set(bridge,"room",room);set(bridge,"streamAudio",audio)
        var capturerReleased=false;var capturedAtFinish:Boolean?=null
        val epoch=(get(bridge,"connectionEpoch") as java.util.concurrent.atomic.AtomicLong).get()
        doAnswer {bridge.handleRoomEvent(room,"old",epoch,io.livekit.android.events.RoomEvent.Disconnected(room,null,io.livekit.android.events.DisconnectReason.CLIENT_INITIATED));null}.`when`(participant).unpublishTrack(output,true)
        doAnswer {capturerReleased=true;null}.`when`(input).releaseAudioResources()
        doAnswer {capturedAtFinish=capturerReleased;null}.`when`(service).finish("old")
        audio.close();runCurrent()
        assertEquals(true,capturedAtFinish)
        verify(participant,times(1)).unpublishTrack(output,true);verify(input,times(1)).releaseAudioResources()
        verify(room,times(1)).disconnect();verify(room,times(1)).release();verify(service,times(1)).finish("old")
    }
    @Test fun allRecordingFencesFailButRetiredPcmAndBoundedCleanupStillHold() = withOwner {session,_->
        session.start("old");val ack=async{session.requireForeground("old")};runCurrent()
        val service=mock(CallForegroundService::class.java);assertTrue(session.serviceReady("old",service));runCurrent();ack.await()
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS);val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        val engine=mock(AndroidVideoEngine::class.java);`when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val bridge=session.bridge;set(bridge,"room",room);set(bridge,"videoEngine",engine)
        val gain=get(bridge,"microphoneGain") as MicrophoneGain;gain.muted=false
        doThrow(IllegalStateException("disable")).`when`(module).setAudioRecordEnabled(false)
        doThrow(IllegalStateException("release")).`when`(room).release()
        doThrow(IllegalStateException("fallback")).`when`(module).setMicrophoneMute(true)
        doAnswer{assertEquals(0,pcm(gain));null}.`when`(service).finish("old")
        session.end("old");session.end("old")
        verify(module,times(2)).setAudioRecordEnabled(false);verify(module,times(2)).setMicrophoneMute(true)
        verify(room,times(1)).disconnect();verify(room,times(1)).release();verify(engine,times(1)).close();verify(service,times(1)).finish("old")
        val order=inOrder(room,module,engine,service);order.verify(room).release();order.verify(module,times(2)).setMicrophoneMute(true)
        order.verify(engine).close();order.verify(service).finish("old")
        assertEquals(5L,bridge.cleanupDiagnostics.total);assertTrue(bridge.cleanupDiagnostics.failures().last().uncertain)
        assertNull(get(session,"owner"));assertEquals(0,pcm(gain))
    }
}
