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
import kotlin.coroutines.intrinsics.startCoroutineUninterceptedOrReturn
import kotlin.coroutines.intrinsics.startCoroutineUninterceptedOrReturn
import kotlinx.coroutines.test.*
import org.junit.Assert.*
import org.junit.Test
import org.mockito.Mockito.*
import java.io.File

/** Real process owner and 5s admission timeout; Android IPC is mocked, never device acceptance. */
@OptIn(ExperimentalCoroutinesApi::class)
class StreamAudioDisposalTest {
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

    private fun outputDisposal(published:Boolean) = withOwner {session, _ ->
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val participant=mock(io.livekit.android.room.participant.LocalParticipant::class.java,RETURNS_DEEP_STUBS)
        `when`(room.localParticipant).thenReturn(participant)
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
        val output=mock(io.livekit.android.room.track.LocalAudioTrack::class.java)
        val publication=mock(io.livekit.android.room.track.LocalTrackPublication::class.java)
        `when`(publication.track).thenReturn(output);`when`(publication.sid).thenReturn("screen")
        val publications=mutableMapOf<String,io.livekit.android.room.track.TrackPublication>("screen" to publication).also { if(!published)it.clear() }
        doAnswer{publications.toMap()}.`when`(participant).trackPublications
        val setter=io.livekit.android.room.participant.Participant::class.java.getDeclaredMethod("setTrackPublications",Map::class.java).also{it.isAccessible=true}
        setter.invoke(doAnswer{publications.clear();publications.putAll(it.getArgument(0));null}.`when`(participant),emptyMap<String,io.livekit.android.room.track.TrackPublication>())
        set(participant,"jobs",mutableMapOf<Any,Job>())
        val engine=mock(io.livekit.android.room.RTCEngine::class.java,RETURNS_DEEP_STUBS)
        `when`(engine.connectionState).thenReturn(io.livekit.android.room.ConnectionState.CONNECTED)
        val nativeTrack=mock(livekit.org.webrtc.AudioTrack::class.java);`when`(output.rtcTrack).thenReturn(nativeTrack)
        set(participant,"engine",engine)
        doCallRealMethod().`when`(participant).unpublishTrack(output,true)
        doCallRealMethod().`when`(participant).cleanup()
        val audio=StreamAudio(session,room,MicrophoneGain(),"old")
        set(audio,"track",output)
        val errors=audio.close();audio.close(); errors.forEach { it.printStackTrace() }; assertTrue("fixture SDK operations must succeed: $errors",errors.isEmpty())
        verify(participant,times(1)).unpublishTrack(output,true)
        verify(output,times(if(published)1 else 0)).stop()
        val removals=mockingDetails(engine).invocations.filter{it.method.name.startsWith("removeTrack")}
        assertEquals(if(published)1 else 0,removals.size)
        if(published)assertSame(nativeTrack,removals.single().arguments[0])
        assertTrue("real SDK unpublish removed publication",publications.isEmpty())
        participant.cleanup() // real Room.disconnect uses this same SDK cleanup
        verify(module,times(1)).setAudioRecordEnabled(false)
        assertFalse(audio.active)
        val disposals=mockingDetails(output).invocations.count{it.method.name=="dispose"}
        println("REAL_SDK_UNPUBLISH published=$published removed=true room_cleanup_done=true disposed=$disposals")
        verify(output,times(1)).dispose()
    }
    @Test fun screenOutputMustBeDisposedAfterRealSdkUnpublishAndRoomCleanup() = outputDisposal(true)
    @Test fun neverPublishedOutputMustBeDisposedAfterRealSdkNoopUnpublish() = outputDisposal(false)

    private fun get(value:Any,name:String):Any? = value.javaClass.getDeclaredField(name).also{it.isAccessible=true}.get(value)
    private suspend fun TestScope.running(session:CallSession):CallForegroundService {
        session.start("old");val ack=async{session.requireForeground("old")};runCurrent()
        val service=mock(CallForegroundService::class.java);assertTrue(session.serviceReady("old",service));runCurrent();ack.await();return service
    }
    private class Output(val session:CallSession) {
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val participant=mock(io.livekit.android.room.participant.LocalParticipant::class.java,RETURNS_DEEP_STUBS)
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        val engine=mock(io.livekit.android.room.RTCEngine::class.java,RETURNS_DEEP_STUBS)
        val output=mock(io.livekit.android.room.track.LocalAudioTrack::class.java,CALLS_REAL_METHODS)
        val native=mock(livekit.org.webrtc.AudioTrack::class.java)
        val input=mock(io.livekit.android.audio.ScreenAudioCapturer::class.java)
        val token=mock(io.livekit.android.webrtc.peerconnection.RTCThreadToken::class.java)
        val publication=mock(io.livekit.android.room.track.LocalTrackPublication::class.java)
        val publications=java.util.concurrent.ConcurrentHashMap<String,io.livekit.android.room.track.TrackPublication>()
        val disposed=java.util.concurrent.atomic.AtomicBoolean()
        val tokenDisposed=java.util.concurrent.atomic.AtomicBoolean()
        val nativeDisposals=java.util.concurrent.atomic.AtomicInteger()
        val nativeEnabled=java.util.concurrent.atomic.AtomicBoolean(true)
        val capturerReleases=java.util.concurrent.atomic.AtomicInteger()
        val order=java.util.Collections.synchronizedList(mutableListOf<String>())
        val callback=java.util.concurrent.atomic.AtomicReference<io.livekit.android.audio.AudioBufferCallback>()
        val gain=MicrophoneGain().also{it.muted=false}
        val audio:StreamAudio
        var nativeFailure:Exception?=null
        var partialFailure=false
        var sdkOwns=false
        var inPublish=false
        var reenter:(()->Unit)?=null
        var outcome:Result<Unit>?=null
        lateinit var job:Job
        lateinit var continuation:kotlin.coroutines.Continuation<Boolean>
        init {
            `when`(room.localParticipant).thenReturn(participant);`when`(room.lkObjects.audioDeviceModule).thenReturn(module)
            `when`(engine.connectionState).thenReturn(io.livekit.android.room.ConnectionState.CONNECTED)
            doReturn(native).`when`(output).rtcTrack;doReturn(token).`when`(output).rtcThreadToken
            `when`(token.isDisposed).thenAnswer{tokenDisposed.get()};`when`(native.isDisposed).thenAnswer{disposed.get()}
            field(output,"trackSinks",mutableSetOf<livekit.org.webrtc.AudioTrackSink>())
            doAnswer{nativeEnabled.set(it.getArgument(0));true}.`when`(native).setEnabled(anyBoolean())
            doAnswer{callback.set(it.getArgument(0));reenter?.invoke();null}.`when`(output).setAudioBufferCallback(any())
            doAnswer {
                assertFalse("SDK still owns pending publish",inPublish);assertFalse("RTC token released too soon",tokenDisposed.get())
                assertTrue("native dispose must use SDK RTC executor",Thread.currentThread().name.startsWith("LK_RTC_THREAD"))
                nativeDisposals.incrementAndGet();order.add("dispose")
                if(nativeFailure==null || partialFailure)disposed.set(true)
                nativeFailure?.let{throw it};null
            }.`when`(native).dispose()
            doAnswer{capturerReleases.incrementAndGet();order.add("capturer");null}.`when`(input).releaseAudioResources()
            `when`(publication.track).thenReturn(output);`when`(publication.sid).thenReturn("screen")
            doAnswer{publications.toMap()}.`when`(participant).trackPublications
            val setter=io.livekit.android.room.participant.Participant::class.java.getDeclaredMethod("setTrackPublications",Map::class.java).also{it.isAccessible=true}
            setter.invoke(doAnswer{publications.clear();publications.putAll(it.getArgument(0));null}.`when`(participant),emptyMap<String,io.livekit.android.room.track.TrackPublication>())
            field(participant,"jobs",mutableMapOf<Any,Job>());field(participant,"engine",engine)
            doCallRealMethod().`when`(participant).unpublishTrack(output,true)
            doCallRealMethod().`when`(participant).unpublishTrack(output,false)
            doCallRealMethod().`when`(participant).cleanup()
            audio=StreamAudio(session,room,gain,"old",playbackSupported=true,createCapturer={input},applyProcessing={_,_,_->})
            doAnswer {
                assertFalse(Thread.holdsLock(audio));assertFalse(inPublish)
                order.add("room");participant.cleanup();tokenDisposed.set(true);null
            }.`when`(room).release()
        }
        fun published(){publications["screen"]=publication;sdkOwns=true}
        fun detached(){field(audio,"track",output);field(audio,"capturer",input)}
        suspend fun immediate(value:Boolean=true,failure:Exception?=null) {
            startStubs()
            `when`(participant.publishAudioTrack(eq(output)?:output,any(io.livekit.android.room.participant.AudioTrackPublishOptions::class.java)?:io.livekit.android.room.participant.AudioTrackPublishOptions(),isNull())).thenAnswer {
                failure?.let{throw it};if(value)published();value
            }
        }
        private suspend fun startStubs() {
            `when`(participant.setMicrophoneEnabled(false)).thenReturn(true)
            `when`(participant.createAudioTrack(eq("screen-playback")?:"screen-playback",any(io.livekit.android.room.track.LocalAudioTrackOptions::class.java)?:io.livekit.android.room.track.LocalAudioTrackOptions())).thenReturn(output)
        }
        val publicationStarted = kotlinx.coroutines.CompletableDeferred<Unit>()
        suspend fun suspended(cancellable:Boolean=false) {
            startStubs()
            `when`(participant.publishAudioTrack(eq(output)?:output,any(io.livekit.android.room.participant.AudioTrackPublishOptions::class.java)?:io.livekit.android.room.participant.AudioTrackPublishOptions(),isNull())).thenAnswer {
                inPublish=true
                publicationStarted.complete(Unit)
                @Suppress("UNCHECKED_CAST") val resume=it.rawArguments.last() as kotlin.coroutines.Continuation<Boolean>
                if(cancellable) {
                    val pending:suspend()->Boolean={try {suspendCancellableCoroutine { continuation=it }} finally {inPublish=false}}
                    pending.startCoroutineUninterceptedOrReturn(resume)
                } else {continuation=resume;kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED}
            }
        }
        fun begin(scope:CoroutineScope) {job=scope.launch{outcome=runCatching{audio.start(mock(io.livekit.android.room.track.VideoTrack::class.java),true,128000)}}}
        fun complete(value:Boolean=true,failure:Exception?=null) {
            if(value && failure==null)published()
            inPublish=false;continuation.resumeWith(if(failure==null)Result.success(value) else Result.failure(failure))
        }
        fun install() {
            field(session.bridge,"room",room);field(session.bridge,"streamAudio",audio);field(session.bridge,"microphoneGain",gain)
            if(::job.isInitialized)field(session.bridge,"screenJob",job)
        }
        fun assertDisposed() {
            assertEquals(1,nativeDisposals.get());assertTrue(disposed.get());verify(output,times(1)).dispose()
            assertTrue(publications.isEmpty());assertFalse(audio.active);assertEquals(1,capturerReleases.get())
        }
        fun pcm():Int {val bytes=java.nio.ByteBuffer.allocateDirect(2).order(java.nio.ByteOrder.nativeOrder()).putShort(0,16000);callback.get().onBuffer(bytes,2,1,48000,2,0);return bytes.getShort(0).toInt()}
        companion object {
            private fun field(value:Any,name:String,data:Any){value.javaClass.getDeclaredField(name).also{it.isAccessible=true}.set(value,data)}
        }
    }
    @Test fun healthyPublishAndScreenOnlyStopUseRealSdkDisposeOnRtcExecutor() = withOwner {session,_->
        val service=running(session);val f=Output(session);f.immediate();f.begin(this);runCurrent();assertTrue(f.outcome!!.isSuccess)
        f.install();f.audio.close();f.audio.close();f.assertDisposed();assertEquals(0,f.pcm())
        f.gain.muted=false
        val bytes=java.nio.ByteBuffer.allocateDirect(2).order(java.nio.ByteOrder.nativeOrder()).putShort(0,16000)
        f.gain.onBuffer(bytes,2,1,48000,2,0);assertEquals(16000,bytes.getShort(0).toInt())
        verify(service,never()).finish("old");verify(f.module,times(1)).setAudioRecordEnabled(false)
        verify(f.output,times(1)).stop();verify(f.participant,times(1)).unpublishTrack(f.output,true)
        session.end("old");session.end("old");f.assertDisposed();verify(service,times(1)).finish("old")
    }
    @Test fun neverPublishedRealSdkTrackReleasesNativeHandleOnce() = withOwner {session,_->
        val f=Output(session);f.detached();f.audio.close();f.audio.close();f.participant.cleanup();f.assertDisposed()
        verify(f.output,never()).stop();verify(f.module,times(1)).setAudioRecordEnabled(false)
    }
    @Test fun publishFalseAndThrowDisposeCreatedOutputAndPreservePrimaryFailure() = runTest {
        for(throws in listOf(false,true))owner{session,_->
            running(session);val f=Output(session);val primary=IllegalArgumentException("publish failed")
            f.immediate(false,if(throws)primary else null);f.begin(this);runCurrent();assertTrue(f.outcome!!.isFailure)
            if(throws)assertSame(primary,f.outcome!!.exceptionOrNull())
            f.audio.close();f.participant.cleanup();f.assertDisposed();verify(f.output,never()).stop()
            verify(f.participant,times(1)).unpublishTrack(f.output,true);verify(f.module,times(1)).setAudioRecordEnabled(false)
            session.end("old")
        }
    }
    @Test fun closeBeforePublishPreventsUseOfDisposedOutput() = withOwner {session,_->
        running(session);val f=Output(session);f.immediate();var once=false
        f.reenter={if(!once){once=true;f.audio.close()}}
        f.begin(this);runCurrent();assertTrue(f.outcome!!.isFailure);f.assertDisposed()
        assertFalse(mockingDetails(f.participant).invocations.any{it.method.name=="publishAudioTrack"})
        session.end("old")
    }
    @Test fun latePublishSuccessFalseAndExceptionHaveOneDisposalOwner() = runTest {
        for(result in 0..2)owner{session,_->
            running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent();f.audio.close();f.audio.close()
            verify(f.output,never()).dispose();verify(f.participant,never()).unpublishTrack(f.output,true)
            assertEquals(1,f.capturerReleases.get());assertEquals(0,f.pcm());f.audio.microphone(true)
            val primary=IllegalStateException("late publish failure")
            f.complete(result==0,if(result==2)primary else null);runCurrent();f.job.join();assertTrue(f.outcome!!.isFailure)
            if(result==2)assertSame(primary,f.outcome!!.exceptionOrNull())
            f.participant.cleanup();f.assertDisposed();verify(f.module,times(1)).setAudioRecordEnabled(true);verify(f.module,times(2)).setAudioRecordEnabled(false)
            verify(f.output,times(if(result==0)1 else 0)).stop();session.end("old")
        }
    }
    @Test fun cancelledPublishRunsDeferredDisposalBeforeRoomTokenRelease() = withOwner {session,_->
        val service=running(session);val f=Output(session);f.suspended(true);f.begin(this);runCurrent();f.install()
        session.end("old");verify(f.room,never()).release();verify(service,never()).finish("old")
        runCurrent();f.job.join();f.assertDisposed();assertTrue(f.outcome!!.exceptionOrNull() is CancellationException)
        assertTrue(f.tokenDisposed.get());verify(service,times(1)).finish("old")
        assertTrue(f.order.indexOf("dispose")<f.order.indexOf("room"))
    }
    @Test fun twoConcurrentClosesAndWorkerCompletionTransferOwnershipOnce() = withOwner {session,_->
        running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent()
        val executor=java.util.concurrent.Executors.newFixedThreadPool(2);val gate=java.util.concurrent.CountDownLatch(1)
        val tasks=(0..1).map{executor.submit(java.util.concurrent.Callable{check(gate.await(10,java.util.concurrent.TimeUnit.SECONDS));f.audio.close()})}
        gate.countDown()
        try {
            tasks.forEach{it.get(10,java.util.concurrent.TimeUnit.SECONDS)};assertEquals(0,f.nativeDisposals.get());assertEquals(1,f.capturerReleases.get())
            executor.submit(java.util.concurrent.Callable{f.complete()}).get(10,java.util.concurrent.TimeUnit.SECONDS)
        } finally {executor.shutdownNow();assertTrue(executor.awaitTermination(10,java.util.concurrent.TimeUnit.SECONDS))}
        runCurrent();f.job.join();f.assertDisposed();verify(f.module,times(2)).setAudioRecordEnabled(false);session.end("old")
    }
    private suspend fun TestScope.endWithPending(session:CallSession,bridgeFirst:Boolean=false) {
        val service=running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent();f.install()
        doAnswer{assertTrue(f.disposed.get());assertTrue(f.tokenDisposed.get());f.order.add("finish");null}.`when`(service).finish("old")
        if(bridgeFirst)session.bridge.close()
        session.end("old");session.end("old");verify(service,never()).finish("old");verify(f.room,never()).disconnect();verify(f.room,never()).release()
        assertEquals(0,f.pcm());assertEquals(1,f.capturerReleases.get());assertFalse(f.tokenDisposed.get())
        f.complete();runCurrent();f.job.join();f.assertDisposed();verify(f.room,times(1)).disconnect();verify(f.room,times(1)).release()
        verify(service,times(1)).finish("old");assertEquals(listOf("capturer","dispose","room","finish"),f.order)
        assertTrue((get(session.bridge,"retiringMedia") as Map<*,*>).isEmpty());assertNull(get(session,"owner"))
    }
    @Test fun endWaitsForInFlightDisposeBeforeRoomAndFgs() = withOwner{session,_->endWithPending(session)}
    @Test fun bridgeCloseThenEndJoinTheSameRetirement() = withOwner{session,_->endWithPending(session,true)}
    @Test fun replacementCompletionNeverTakesNewRoomGainOrService() = withOwner {session,_->
        val oldService=running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent();f.install()
        session.callStarting("new");verify(oldService,never()).finish("old")
        val fresh=mock(Room::class.java,RETURNS_DEEP_STUBS);val gain=MicrophoneGain().also{it.muted=false}
        set(session.bridge,"id","new");set(session.bridge,"room",fresh);set(session.bridge,"microphoneGain",gain)
        val ack=async{session.requireForeground("new")};runCurrent();val service=mock(CallForegroundService::class.java)
        assertTrue(session.serviceReady("new",service));runCurrent();ack.await()
        val worker=java.util.concurrent.Executors.newSingleThreadExecutor()
        try{worker.submit(java.util.concurrent.Callable{f.complete()}).get(10,java.util.concurrent.TimeUnit.SECONDS)}
        finally{worker.shutdownNow();assertTrue(worker.awaitTermination(10,java.util.concurrent.TimeUnit.SECONDS))}
        runCurrent();f.job.join();f.assertDisposed();assertSame(fresh,get(session.bridge,"room"));assertSame(gain,get(session.bridge,"microphoneGain"))
        verify(fresh,never()).release();verify(service,never()).finish("new");verify(oldService,times(1)).finish("old")
        session.end("new");verify(service,times(1)).finish("new");assertNull(get(session,"owner"))
    }
    @Test fun unpublishFailureAfterRemovalCannotSkipDisposeOrCauseRoomDoubleRelease() = withOwner {session,_->
        val f=Output(session);f.detached();f.published()
        val remove=f.engine.javaClass.methods.first{it.name.startsWith("removeTrack") && it.parameterCount==1}
        remove.invoke(doThrow(IllegalStateException("remove failed after detach")).`when`(f.engine),f.native)
        f.audio.close();f.audio.close();assertTrue(f.publications.isEmpty());f.assertDisposed();f.participant.cleanup();f.assertDisposed()
        assertEquals(listOf("stream.unpublish"),f.audio.cleanupDiagnostics.failures().map{it.step})
        verify(f.module,times(1)).setAudioRecordEnabled(false)
    }
    @Test fun unpublishFailureBeforeRemovalKeepsSdkOwnerUntilRealCleanup() = withOwner {session,_->
        val f=Output(session);f.detached();f.published()
        doThrow(IllegalStateException("before removal")).`when`(f.participant).unpublishTrack(f.output,true)
        f.audio.close();f.audio.close();assertFalse(f.publications.isEmpty());verify(f.output,never()).dispose();assertEquals(0,f.nativeDisposals.get())
        assertEquals(listOf("stream.unpublish","stream.dispose"),f.audio.cleanupDiagnostics.failures().map{it.step})
        assertTrue(f.audio.cleanupDiagnostics.failures().last().uncertain)
        verify(f.output,times(1)).stop() // independent fallback before SDK handoff
        f.participant.cleanup();f.audio.close();f.assertDisposed();verify(f.output,times(2)).stop()
        verify(f.participant,times(1)).unpublishTrack(f.output,true);verify(f.participant,times(1)).unpublishTrack(f.output,false)
        verify(f.module,times(1)).setAudioRecordEnabled(false)
    }
    @Test fun disposeFailureIsUncertainNeverRetriedAndDoesNotSkipOtherCleanup() = runTest {
        for(partial in listOf(false,true))owner{session,_->
            val f=Output(session);f.detached();f.nativeFailure=IllegalStateException("dispose failed");f.partialFailure=partial
            f.audio.close();f.audio.close();f.participant.cleanup()
            assertEquals(1,f.nativeDisposals.get());verify(f.output,times(1)).dispose();assertEquals(1,f.capturerReleases.get())
            verify(f.module,times(1)).setAudioRecordEnabled(false)
            assertEquals(listOf("stream.dispose"),f.audio.cleanupDiagnostics.failures().map{it.step});assertTrue(f.audio.cleanupDiagnostics.failures().single().uncertain)
            assertEquals(partial,f.disposed.get());assertEquals(0,f.pcm())
        }
    }
    @Test fun reentrantLateUnpublishCannotSignalRoomWhileDisposalIsRunning() = withOwner {session,_->
        val service=running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent();f.install();session.end("old")
        doAnswer {f.audio.close();verify(f.room,never()).release();verify(service,never()).finish("old");it.callRealMethod()}.`when`(f.participant).unpublishTrack(f.output,true)
        f.complete();runCurrent();f.job.join();f.assertDisposed();verify(service,times(1)).finish("old")
    }
    @Test fun alreadySdkDisposedOutputIsNeverDisposedAgainByClose() = withOwner {session,_->
        val f=Output(session);f.detached();f.published();f.participant.cleanup();assertEquals(1,f.nativeDisposals.get())
        f.audio.close();f.audio.close();f.assertDisposed()
    }
    @Test fun uncooperativePublishKeepsLifetimeAndFgsUntilItReturns() = withOwner {session,_->
        val service=running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent();f.install();session.end("old");runCurrent()
        assertFalse(f.job.isCompleted);assertFalse(f.tokenDisposed.get());verify(f.output,never()).dispose();verify(f.room,never()).release();verify(service,never()).finish("old")
        assertEquals(0,f.pcm());assertEquals(1,f.capturerReleases.get());verify(f.module,times(2)).setAudioRecordEnabled(false)
        f.complete(false,CancellationException("SDK finally returned"));runCurrent();f.job.join();f.assertDisposed();verify(service,times(1)).finish("old")
    }
    @Test fun unavailableRtcTokenRecordsUncertainAndNeverCallsNativeDispose() = withOwner {session,_->
        val f=Output(session);f.detached();f.tokenDisposed.set(true);f.audio.close();f.audio.close()
        verify(f.output,never()).dispose();assertEquals(0,f.nativeDisposals.get());assertEquals(1,f.capturerReleases.get())
        verify(f.module,times(1)).setAudioRecordEnabled(false);assertTrue(f.audio.cleanupDiagnostics.failures().single().uncertain)
        assertEquals("stream.dispose",f.audio.cleanupDiagnostics.failures().single().step)
    }

    @Test fun reentrantRoomEventDuringDisposalCannotOvertakeNativeOwner() = withOwner {session,_->
        val service=running(session);val f=Output(session);f.suspended();f.begin(this);runCurrent();f.install()
        val epoch=(get(session.bridge,"connectionEpoch") as java.util.concurrent.atomic.AtomicLong).get()
        doAnswer {
            f.audio.close()
            session.bridge.handleRoomEvent(f.room,"old",epoch,io.livekit.android.events.RoomEvent.Disconnected(f.room,null,io.livekit.android.events.DisconnectReason.CLIENT_INITIATED))
            verify(f.room,never()).release();verify(service,never()).finish("old")
            it.callRealMethod()
        }.`when`(f.participant).unpublishTrack(f.output,true)
        f.audio.close();f.complete();runCurrent();f.job.join();f.assertDisposed()
        verify(f.room,times(1)).release();verify(service,times(1)).finish("old")
    }
    @Test fun oldDeferredFinishCannotStopReboundForegroundService() = withOwner {session,_->
        val service=running(session);val mainLooper=Looper.getMainLooper();`when`(Looper.myLooper()).thenReturn(mainLooper)
        set(service,"owner","old");set(service,"lastStart",7);doCallRealMethod().`when`(service).finish(anyString())
        val f=Output(session);f.suspended();f.begin(this);runCurrent();f.install();session.callStarting("new")
        set(session.bridge,"id","new");val fresh=mock(Room::class.java,RETURNS_DEEP_STUBS);set(session.bridge,"room",fresh)
        val pending=async{session.requireForeground("new")};runCurrent()
        set(service,"owner","new");set(service,"lastStart",8)
        assertTrue(session.serviceReady("new",service));runCurrent();pending.await()
        f.complete();runCurrent();f.job.join();f.assertDisposed()
        verify(service,times(1)).finish("old");verify(service,never()).stopForeground(anyInt());verify(service,never()).finish("new")
        assertEquals("new",session.lifecycle.id);session.end("new");session.end("new")
        verify(service,times(1)).finish("new");verify(service,times(1)).stopForeground(android.app.Service.STOP_FOREGROUND_REMOVE)
        verify(service,times(1)).stopSelfResult(8)
    }

    @Test fun screenOnlyStopAndConcurrentEndShareTheDisposalOwner() = withOwner { session, _ ->
        val service = running(session)
        val f = Output(session)
        f.detached(); f.published(); f.install()
        val captures = get(session.bridge, "captures") as CaptureFence
        assertTrue(captures.request("screen", 1))
        assertTrue(captures.start("screen", 1))
        assertTrue(captures.complete("screen", 1, "active"))
        `when`(f.participant.setScreenShareEnabled(false)).thenReturn(true)
        val entered = java.util.concurrent.CountDownLatch(1)
        val resume = java.util.concurrent.CountDownLatch(1)
        doAnswer {
            entered.countDown()
            check(resume.await(10, java.util.concurrent.TimeUnit.SECONDS))
            it.callRealMethod()
        }.`when`(f.participant).unpublishTrack(f.output, true)
        val ui = java.util.concurrent.Executors.newSingleThreadExecutor { Thread(it, "main") }
        try {
            assertEquals("OK", session.bridge.request("rtcVideoStop", """{"id":"old","source":"screen","generation":1}"""))
            runCurrent()
            assertTrue(entered.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertEquals("idle", captures.state("screen").phase)
            ui.submit { session.end("old") }.get(2, java.util.concurrent.TimeUnit.SECONDS)
            verify(f.room, never()).release()
            verify(service, never()).finish("old")
            resume.countDown()
            verify(service, timeout(5000).times(1)).finish("old")
            f.assertDisposed()
            verify(f.room, times(1)).release()
            assertTrue(f.order.indexOf("dispose") < f.order.indexOf("room"))
            verify(f.module, times(2)).setAudioRecordEnabled(false)
        } finally {
            resume.countDown()
            ui.shutdownNow()
        }
    }

    @Test fun screenStopUnpublishesVideoWhilePcmIsStillRunning() = withOwner { session, _ ->
        running(session)
        val f = Output(session)
        f.immediate(); f.begin(this); runCurrent(); f.install()
        val captures = get(session.bridge, "captures") as CaptureFence
        assertTrue(captures.request("screen", 1))
        assertTrue(captures.start("screen", 1))
        assertTrue(captures.complete("screen", 1, "active"))
        set(session.bridge, "screenOwner", 1L)
        val entered = java.util.concurrent.CountDownLatch(1)
        val allowed = java.util.concurrent.CountDownLatch(1)
        val videoStopped = java.util.concurrent.CountDownLatch(1)
        val buffer = java.nio.ByteBuffer.allocateDirect(4)
        doAnswer {
            entered.countDown()
            check(allowed.await(10, java.util.concurrent.TimeUnit.SECONDS))
            null
        }.`when`(f.input).onBufferRequest(buffer, 2, 1, 48000, 4, 0)
        doAnswer { videoStopped.countDown(); true }.`when`(f.participant).setScreenShareEnabled(false)
        val pcm = java.util.concurrent.Executors.newSingleThreadExecutor()
        try {
            pcm.submit { f.callback.get().onBuffer(buffer, 2, 1, 48000, 4, 0) }
            assertTrue(entered.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertEquals("OK", session.bridge.request("rtcVideoStop", """{"id":"old","source":"screen","generation":1}"""))
            runCurrent()
            assertTrue("The remote video must be unpublished before the held PCM callback returns",
                videoStopped.await(500, java.util.concurrent.TimeUnit.MILLISECONDS))
            assertEquals("idle", captures.state("screen").phase)
            verify(f.input, never()).releaseAudioResources()
            allowed.countDown()
            verify(f.input, timeout(5000).times(1)).releaseAudioResources()
        } finally {
            allowed.countDown()
            pcm.shutdownNow()
        }
    }

    @Test fun endingCancelsTheDeferredReplacementAudioPublication() = withOwner { session, _ ->
        val service = running(session)
        val output = Output(session)
        output.suspended(cancellable = true)
        output.install()
        val bridge = session.bridge
        val old = StreamAudio(session, output.room, MicrophoneGain(), "old")
        val captures = get(bridge, "captures") as CaptureFence
        assertTrue(captures.request("screen", 2))
        assertTrue(captures.start("screen", 2))
        assertTrue(captures.complete("screen", 2, "active"))
        set(bridge, "screenOwner", 2L)
        set(bridge, "streamAudio", old)
        set(bridge, "drainingStreamAudio", old)
        bridge.screenAudioFactory = { _, _, _ -> output.audio }
        val video = mock(io.livekit.android.room.track.LocalVideoTrack::class.java)
        val pending = bridge.javaClass.declaredClasses.single { it.simpleName == "PendingScreenAudio" }
            .declaredConstructors.single().also { it.isAccessible = true }
            .newInstance(2L, video, 128000)
        set(bridge, "pendingScreenAudio", pending)
        bridge.javaClass.getDeclaredMethod("drainStreamAudio", Room::class.java, StreamAudio::class.java)
            .also { it.isAccessible = true }.invoke(bridge, output.room, old)
        try {
            // Teardown runs on a real executor. A virtual deadline can expire
            // before it dispatches the second waiter back to the main test queue.
            withContext(Dispatchers.Default) {
                withTimeout(5_000) {
                    old.awaitClosed()
                    output.publicationStarted.await()
                }
            }
            assertTrue("The replacement reached the SDK publication", output.inPublish)
            session.end("old")
            runCurrent()
            assertFalse("End must cancel the replacement publication before disposing the Room", output.inPublish)
            verify(service, timeout(5000).times(1)).finish("old")
            verify(output.room, times(1)).release()
            output.assertDisposed()
        } finally {
            if (output.inPublish) {
                output.complete(false)
                runCurrent()
            }
        }
    }

    @Test fun theCapturerIsNotReleasedWhileItsCallbackRuns() = withOwner { session, _ ->
        running(session)
        val f = Output(session)
        f.immediate(); f.begin(this); runCurrent()
        val entered = java.util.concurrent.CountDownLatch(1)
        val allowed = java.util.concurrent.CountDownLatch(1)
        val released = java.util.concurrent.CountDownLatch(1)
        val buffer = java.nio.ByteBuffer.allocateDirect(4)
        // Raw arguments (no matchers): the mocked method has non-null Kotlin parameters and
        // matcher factories return null, which the runtime rejects before reaching Mockito.
        doAnswer {
            entered.countDown()
            allowed.await(10, java.util.concurrent.TimeUnit.SECONDS)
            null
        }.`when`(f.input).onBufferRequest(buffer, 2, 1, 48000, 4, 0)
        doAnswer {
            f.capturerReleases.incrementAndGet()
            released.countDown()
            null
        }.`when`(f.input).releaseAudioResources()
        val worker = java.util.concurrent.Executors.newSingleThreadExecutor()
        val closer = java.util.concurrent.Executors.newSingleThreadExecutor()
        try {
            worker.submit { f.callback.get().onBuffer(buffer, 2, 1, 48000, 4, 0) }
            assertTrue(entered.await(5, java.util.concurrent.TimeUnit.SECONDS))
            val closed = closer.submit(java.util.concurrent.Callable { f.audio.close() })
            // Hold the real accepted callback past the previous one-second limit.
            assertFalse("The capturer must remain owned by the running callback",
                released.await(1500, java.util.concurrent.TimeUnit.MILLISECONDS))
            allowed.countDown()
            closed.get(10, java.util.concurrent.TimeUnit.SECONDS)
            assertTrue(released.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertEquals(1, f.capturerReleases.get())
        } finally {
            allowed.countDown()
            worker.shutdownNow(); closer.shutdownNow()
        }
    }

    @Test fun endingOnMainStopsAdmissionAndDefersRoomAndForegroundCleanup() = withOwner { session, _ ->
        val service = running(session)
        val f = Output(session)
        f.immediate(); f.begin(this); runCurrent(); f.install()
        val video = mock(io.livekit.android.room.track.LocalVideoTrack::class.java)
        val videoPublication = mock(io.livekit.android.room.track.LocalTrackPublication::class.java)
        `when`(videoPublication.track).thenReturn(video)
        `when`(f.participant.getTrackPublication(io.livekit.android.room.track.Track.Source.SCREEN_SHARE))
            .thenReturn(videoPublication)
        val entered = java.util.concurrent.CountDownLatch(1)
        val endingStarted = java.util.concurrent.CountDownLatch(1)
        val allowed = java.util.concurrent.CountDownLatch(1)
        val buffer = java.nio.ByteBuffer.allocateDirect(4)
        val late = java.nio.ByteBuffer.allocateDirect(8)
        doAnswer {
            entered.countDown()
            allowed.await(10, java.util.concurrent.TimeUnit.SECONDS)
            null
        }.`when`(f.input).onBufferRequest(buffer, 2, 1, 48000, 4, 0)
        val worker = java.util.concurrent.Executors.newSingleThreadExecutor()
        val ui = java.util.concurrent.Executors.newSingleThreadExecutor { Thread(it, "main") }
        try {
            worker.submit { f.callback.get().onBuffer(buffer, 2, 1, 48000, 4, 0) }
            assertTrue(entered.await(5, java.util.concurrent.TimeUnit.SECONDS))
            val ending = ui.submit { endingStarted.countDown(); session.end("old") }
            assertTrue(endingStarted.await(5, java.util.concurrent.TimeUnit.SECONDS))
            assertTrue("The UI must return while screen audio still owns the callback",
                runCatching { ending.get(700, java.util.concurrent.TimeUnit.MILLISECONDS) }.isSuccess)
            verify(f.participant, timeout(700)).unpublishTrack(video, true)
            f.callback.get().onBuffer(late, 2, 1, 48000, 4, 0)
            verify(f.input, never()).onBufferRequest(late, 2, 1, 48000, 4, 0)
            verify(f.input, never()).releaseAudioResources()
            verify(f.room, never()).release()
            verify(service, never()).finish("old")
            allowed.countDown()
            verify(service, timeout(5000)).finish("old")
            f.assertDisposed()
            assertTrue(f.order.indexOf("capturer") < f.order.indexOf("room"))
        } finally {
            allowed.countDown()
            worker.shutdownNow()
            ui.shutdownNow()
        }
    }

    private fun failedUnpublishMustStop(beforeRemoval:Boolean) = withOwner {session,_->
        val f=Output(session);f.detached();f.published()
        if(beforeRemoval)doThrow(IllegalStateException("before removal")).`when`(f.participant).unpublishTrack(f.output,true)
        else f.engine.javaClass.methods.first{it.name.startsWith("removeTrack") && it.parameterCount==1}
            .invoke(doThrow(IllegalStateException("sender removal failed")).`when`(f.engine),f.native)
        f.audio.close()
        assertFalse("unpublish failure must not leave detached output enabled",f.nativeEnabled.get())
        verify(f.output,times(1)).stop();assertEquals(if(beforeRemoval)0 else 1,f.nativeDisposals.get())
    }
    @Test fun unpublishBeforeRemovalFailureStillStopsSdkOwnedOutput() = failedUnpublishMustStop(true)
    @Test fun unpublishAfterRemovalFailureStopsSenderBeforeDisposingOwnHandle() = failedUnpublishMustStop(false)
}
