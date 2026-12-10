package dev.flint

import android.app.Activity
import android.content.Intent
import android.util.DisplayMetrics
import io.livekit.android.audio.AudioBufferCallback
import io.livekit.android.room.Room
import io.livekit.android.room.participant.*
import io.livekit.android.room.track.*
import io.livekit.android.room.track.screencapture.ScreenCaptureParams
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.test.*
import org.json.JSONObject
import org.junit.After
import org.junit.Test
import org.junit.Assert.*
import org.mockito.Mockito.*
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** Production bridge + actual SDK callback types. Publications/receiver are simulated, never physical media. */
@OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class MediaIsolationTest {
    @After fun resetDispatcher() { Dispatchers.resetMain() }

    private inner class Fixture(scope: TestScope) {
        val activity=mock(RtcHost::class.java)
        val room=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val participant=mock(LocalParticipant::class.java)
        val module=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        val microphone=mock(LocalAudioTrack::class.java)
        val cameraTrack=mock(LocalVideoTrack::class.java)
        val bridge: RealtimeBridge
        var cameraPublished=false
        var screenPublished=false
        var microphonePublished=false
        var outgoing: AudioBufferCallback?=null
        val projectionStops=mutableListOf<()->Unit>()

        init {
            Dispatchers.setMain(UnconfinedTestDispatcher(scope.testScheduler))
            `when`(room.localParticipant).thenReturn(participant)
            `when`(room.lkObjects.audioDeviceModule).thenReturn(module)
            val peer=mock(RemoteParticipant::class.java)
            `when`(peer.attributes).thenReturn(mapOf("orbitchat_video_receive_codecs" to "h264"))
            `when`(room.remoteParticipants).thenReturn(mapOf(Participant.Identity("receiver") to peer))
            `when`(activity.requestRtcShare(anyString(),anyLong())).thenReturn(true)
            bridge=RealtimeBridge(activity) { listOf("h264") }
            for ((field,value) in listOf("room" to room,"id" to "fixture","connected" to true)) {
                bridge.javaClass.getDeclaredField(field).also { it.isAccessible=true }.set(bridge,value)
            }
            doAnswer { outgoing=it.getArgument(0);null }.`when`(microphone).setAudioBufferCallback(any())
        }
        suspend fun publications() {
            val camera=mock(LocalTrackPublication::class.java)
            val screen=mock(LocalTrackPublication::class.java)
            `when`(camera.track).thenReturn(cameraTrack)
            `when`(screen.track).thenReturn(mock(VideoTrack::class.java))
            `when`(participant.getTrackPublication(any(Track.Source::class.java) ?: Track.Source.CAMERA)).thenAnswer {
                when(it.getArgument<Track.Source>(0)) {
                    Track.Source.CAMERA -> if(cameraPublished) camera else null
                    Track.Source.SCREEN_SHARE -> if(screenPublished) screen else null
                    else -> null
                }
            }
            `when`(participant.isCameraEnabled).thenAnswer { cameraPublished }
            `when`(participant.isMicrophoneEnabled).thenAnswer { microphonePublished }
            `when`(participant.getOrCreateDefaultAudioTrack()).thenReturn(microphone)
            `when`(participant.setCameraEnabled(anyBoolean())).thenAnswer { cameraPublished=it.getArgument(0);true }
            `when`(participant.setMicrophoneEnabled(anyBoolean())).thenAnswer { microphonePublished=it.getArgument(0);true }
            `when`(participant.setScreenShareEnabled(anyBoolean(),any())).thenAnswer {
                screenPublished=it.getArgument(0)
                it.getArgument<ScreenCaptureParams?>(1)?.onStop?.let { stop -> projectionStops.add(stop) }
                true
            }
        }
        fun request(source:String,generation:Long) {
            bridge.request("rtcCaptureRequest","""{"id":"fixture","source":"$source","generation":$generation}""")
        }
        fun start(source:String,generation:Long,resolution:String="640x480",fps:Int=30) {
            request(source,generation)
            bridge.request("rtcVideo","""{"id":"fixture","camera":${source=="camera"},"generation":$generation,"device":"","resolution":"$resolution","fps":$fps,"bitrate":1000000,"codec":"h264","captureAudio":false}""")
        }
        fun consent(generation:Long,result:Int=Activity.RESULT_OK) {
            bridge.screenResult("fixture",generation,result,if(result==Activity.RESULT_OK) mock(Intent::class.java) else null)
        }
        fun stop(source:String,generation:Long) {
            bridge.request("rtcVideoStop","""{"id":"fixture","source":"$source","generation":$generation}""")
        }
        fun mute(muted:Boolean,request:Long=1) {
            bridge.request("rtcMute","""{"id":"fixture","muted":$muted,"muteRequest":$request}""")
        }
        fun gain(percent:Int) { bridge.request("rtcInputGain","""{"id":"fixture","percent":$percent}""") }
        fun state()=JSONObject(bridge.request("rtcState","fixture"))
        fun sample():Int {
            val buffer=ByteBuffer.allocateDirect(2).order(ByteOrder.nativeOrder()).putShort(0,16000)
            requireNotNull(outgoing).onBuffer(buffer,2,1,48000,2,0)
            return buffer.getShort(0).toInt()
        }
    }
    @Test fun inputGainCommandReachesNativeAudioControl()=runTest {
        val f=Fixture(this);f.publications();f.gain(25)
        assertEquals(25.0,f.state().getDouble("inputGainPercent"),0.0)
        f.bridge.destroy()
    }
    @Test fun switchingUsesThePublishedCameraAndRejectsAnOldGeneration()=runTest {
        val f = Fixture(this)
        f.publications()
        `when`(f.activity.isRtcPreviewVisible()).thenReturn(true)
        `when`(f.cameraTrack.options).thenReturn(LocalVideoTrackOptions(position = CameraPosition.FRONT))
        f.start("camera", 7)
        advanceUntilIdle()
        assertTrue(f.cameraPublished)
        clearInvocations(f.participant, f.cameraTrack)

        assertEquals("OK", f.bridge.request("rtcCameraSwitch", """{"id":"fixture","generation":6}"""))
        advanceUntilIdle()
        verifyNoInteractions(f.cameraTrack)
        assertEquals("OK", f.bridge.request("rtcCameraSwitch", """{"id":"fixture","generation":7}"""))
        advanceUntilIdle()
        verify(f.cameraTrack).switchCamera(null, CameraPosition.BACK)
        verify(f.participant, never()).setCameraEnabled(anyBoolean())
        assertEquals("active", f.state().getJSONObject("camera").getString("phase"))
        f.bridge.destroy()
    }
    @Test fun cameraStopDoesNotDisableScreenPublication()=runTest {
        val f=Fixture(this);f.publications()
        f.start("screen",1);f.consent(1);f.start("camera",2);f.stop("camera",2)
        advanceUntilIdle()
        assertTrue(f.screenPublished);assertFalse(f.cameraPublished)
        assertEquals("active",f.state().getJSONObject("screen").getString("phase"))
        verify(f.participant,never()).setMicrophoneEnabled(anyBoolean())
        f.bridge.destroy()
    }

    @Test fun sourceScreenPublishesNativeDimensionsAndRequestedFpsOnEachStart() = runTest {
        val f = Fixture(this)
        f.publications()
        val metrics = DisplayMetrics().apply { widthPixels = 1080; heightPixels = 2340 }
        `when`(f.activity.displayMetrics()).thenReturn(metrics)

        f.start("screen", 1, resolution = "source", fps = 60)
        f.consent(1)
        advanceUntilIdle()
        assertTrue(f.screenPublished)
        verify(f.participant).screenShareTrackCaptureDefaults = LocalVideoTrackOptions(
            isScreencast = true,
            position = CameraPosition.FRONT,
            captureParams = VideoCaptureParameter(2340, 1080, 60, false)
        )
        verify(f.participant).screenShareTrackPublishDefaults = VideoTrackPublishDefaults(
            videoCodec = "h264", simulcast = false, videoEncoding = VideoEncoding(1_000_000, 60)
        )

        f.stop("screen", 1)
        assertFalse(f.screenPublished)
        metrics.widthPixels = 1920
        metrics.heightPixels = 1080
        f.start("screen", 2, resolution = "source", fps = 30)
        f.consent(2)
        advanceUntilIdle()
        assertTrue(f.screenPublished)
        verify(f.participant).screenShareTrackCaptureDefaults = LocalVideoTrackOptions(
            isScreencast = true,
            position = CameraPosition.FRONT,
            captureParams = VideoCaptureParameter(1920, 1080, 30, false)
        )
        f.bridge.destroy()
    }
    @Test fun screenStopLeavesCameraAndVoicePublishedAndMutedStateSurvivesCameraStop()=runTest {
        val f=Fixture(this);f.publications();f.mute(false)
        f.start("camera",1);f.start("screen",2);f.consent(2);f.stop("screen",2)
        assertTrue(f.cameraPublished);assertTrue(f.microphonePublished);assertFalse(f.screenPublished)
        f.stop("camera",1);assertTrue(f.microphonePublished)
        f.mute(true,2);f.start("camera",3);f.stop("camera",3)
        assertFalse(f.microphonePublished);assertTrue(f.state().getBoolean("connected"))
        f.bridge.destroy()
    }
    @Test fun outgoingSdkCallbackCarriesGainAcrossMuteRouteAndCaptureChanges()=runTest {
        val f=Fixture(this);f.publications();f.gain(25);f.mute(false)
        assertEquals(4000,f.sample())
        f.start("camera",1);f.stop("camera",1);assertEquals(4000,f.sample())
        f.mute(true,2);f.gain(100);assertEquals(0,f.sample())
        f.mute(false,3);assertEquals(16000,f.sample())
        f.gain(0);f.mute(true,4);f.mute(false,5);assertEquals(0,f.sample())
        f.start("screen",2);f.consent(2);f.stop("screen",2);assertEquals(0,f.sample())
        f.bridge.destroy();assertEquals(0,f.sample())
    }
    @Test fun delayedPermissionAndProjectionStopCannotStartOrStopANewerScreen()=runTest {
        val f=Fixture(this);f.publications()
        f.start("screen",1);f.stop("screen",1);f.start("screen",2)
        f.consent(1);assertFalse(f.screenPublished)
        f.consent(2);assertTrue(f.screenPublished)
        val oldStop=f.projectionStops.last()
        f.start("screen",3);f.consent(3);oldStop();advanceUntilIdle()
        assertTrue(f.screenPublished)
        f.stop("screen",2);assertTrue(f.screenPublished)
        f.bridge.destroy();f.consent(3);assertFalse(f.state().getBoolean("connected"));assertFalse(f.state().getBoolean("microphoneEnabled"))
    }
    @Test fun deniedProjectionFailsWithoutPublishingOrMutingMicrophone()=runTest {
        val f=Fixture(this);f.publications();f.mute(false)
        f.start("screen",1);assertEquals("starting",f.state().getJSONObject("screen").getString("phase"))
        f.consent(1,Activity.RESULT_CANCELED)
        assertFalse(f.screenPublished);assertTrue(f.microphonePublished)
        assertEquals("failed",f.state().getJSONObject("screen").getString("phase"))
        f.bridge.destroy()
    }
    @Test fun screenAudioOwnerSurvivesCameraStop()=runTest {
        val f=Fixture(this);f.publications()
        val audio=mock(StreamAudio::class.java)
        `when`(audio.active).thenReturn(true)
        f.bridge.javaClass.getDeclaredField("streamAudio").also {it.isAccessible=true}.set(f.bridge,audio)
        f.request("camera",1);f.stop("camera",1)
        verify(audio,never()).close();assertTrue(f.state().getBoolean("screenAudioActive"))
        f.bridge.destroy();verify(audio).close()
    }
    @Test fun oneHundredStartsAndStopsLeaveNoActiveCaptureAndRejectOldCallbacks()=runTest {
        val f=Fixture(this);f.publications()
        val before=System.nanoTime()
        repeat(100) { index ->
            val generation=(index+1).toLong()
            f.start("camera",generation);assertTrue(f.cameraPublished)
            f.stop("camera",generation);assertFalse(f.cameraPublished)
            if(index>0) f.stop("camera",generation-1)
        }
        assertFalse(f.screenPublished);assertFalse(f.microphonePublished)
        assertEquals("idle",f.state().getJSONObject("camera").getString("phase"))
        println("STRESS synthetic=true camera_cycles=100 stale_rejected=${f.state().getLong("staleCaptureCallbacks")} elapsed_ns=${System.nanoTime()-before} unnecessary_screen_stops=0")
        verify(f.participant,never()).setScreenShareEnabled(anyBoolean(),any())
        f.bridge.destroy();verify(f.room).release();verify(f.room).disconnect()
    }
    @Test fun deniedCameraPermissionLeavesVoiceAndScreenUntouched()=runTest {
        val f=Fixture(this);f.publications();f.mute(false)
        f.start("screen",1);f.consent(1)
        `when`(f.activity.checkSelfPermission(android.Manifest.permission.CAMERA)).thenReturn(android.content.pm.PackageManager.PERMISSION_DENIED)
        f.start("camera",2)
        assertFalse(f.cameraPublished);assertTrue(f.screenPublished);assertTrue(f.microphonePublished)
        assertEquals("failed",f.state().getJSONObject("camera").getString("phase"))
        f.bridge.destroy()
    }
    @Test fun permissionResultAfterMuteOrCloseCannotStartMicrophone()=runTest {
        val f=Fixture(this);f.publications()
        `when`(f.activity.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO)).thenReturn(android.content.pm.PackageManager.PERMISSION_DENIED)
        f.mute(false);f.mute(true,2)
        `when`(f.activity.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO)).thenReturn(android.content.pm.PackageManager.PERMISSION_GRANTED)
        f.bridge.microphonePermissionResult();advanceUntilIdle()
        assertFalse(f.microphonePublished)
        verify(f.participant,never()).getOrCreateDefaultAudioTrack()
        f.bridge.request("rtcClose","fixture")
        f.bridge.microphonePermissionResult();f.consent(1)
        assertFalse(f.state().getBoolean("connected"));assertFalse(f.state().getBoolean("microphoneEnabled"))
    }
    @Test fun suspendedCameraCompletionCleansOnlyItsOwnerBeforeTheNewStart()=runTest {
        val f=Fixture(this);f.publications()
        var completion:kotlin.coroutines.Continuation<Boolean>?=null
        var first=true
        `when`(f.participant.setCameraEnabled(true)).thenAnswer {
            if(first) {
                first=false
                @Suppress("UNCHECKED_CAST")
                completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Boolean>
                kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
            } else { f.cameraPublished=true;true }
        }
        f.cameraPublished=false
        f.start("camera",1);assertNotNull(completion)
        f.stop("camera",1);f.start("camera",2)
        assertEquals("starting",f.state().getJSONObject("camera").getString("phase"))
        f.cameraPublished=true
        completion!!.resumeWith(Result.success(true));advanceUntilIdle()
        assertTrue(f.cameraPublished)
        assertEquals(2L,f.state().getJSONObject("camera").getLong("generation"))
        assertEquals("active",f.state().getJSONObject("camera").getString("phase"))
        f.stop("camera",1);assertTrue(f.cameraPublished)
        f.bridge.destroy()
    }
    @Test fun oneHundredScreenCyclesLeaveNoPublicationAndKeepRemoteAudio()=runTest {
        val f=Fixture(this);f.publications()
        f.bridge.javaClass.getDeclaredField("remoteAudioTracks").also {it.isAccessible=true}.set(f.bridge,2)
        val before=System.nanoTime()
        repeat(100) { index ->
            val generation=(index+1).toLong()
            f.start("screen",generation);f.consent(generation);assertTrue(f.screenPublished)
            f.stop("screen",generation);assertFalse(f.screenPublished)
        }
        assertFalse(f.cameraPublished);assertEquals(2,f.state().getInt("remoteAudioTracks"))
        println("STRESS synthetic=true screen_cycles=100 elapsed_ns=${System.nanoTime()-before} active_publications_after_stop=0")
        f.bridge.destroy()
    }

    @Test fun remoteScreenRemainsRenderedWhenCameraIsAddedAndRemoved()=runTest {
        val f=Fixture(this);f.publications()
        val screen=mock(VideoTrack::class.java);val camera=mock(VideoTrack::class.java)
        f.bridge.remoteVideoSubscribed(screen,Track.Source.SCREEN_SHARE)
        f.bridge.remoteVideoSubscribed(camera,Track.Source.CAMERA)
        f.bridge.remoteVideoUnsubscribed(camera)
        assertTrue(f.state().getBoolean("remoteVideo"))
        verify(screen,times(1)).addRenderer(any(livekit.org.webrtc.VideoSink::class.java) ?: livekit.org.webrtc.VideoSink {})
        verify(screen,never()).removeRenderer(any(livekit.org.webrtc.VideoSink::class.java) ?: livekit.org.webrtc.VideoSink {})
        f.bridge.remoteVideoSubscribed(camera,Track.Source.CAMERA)
        f.bridge.remoteVideoUnsubscribed(screen)
        verify(camera,times(1)).addRenderer(any(livekit.org.webrtc.VideoSink::class.java) ?: livekit.org.webrtc.VideoSink {})
        f.bridge.destroy();verify(camera,times(1)).removeRenderer(any(livekit.org.webrtc.VideoSink::class.java) ?: livekit.org.webrtc.VideoSink {})
    }

    @Test fun reconnectRejectsPendingScreenConsentButAllowsStopOfAnActiveSource()=runTest {
        val f=Fixture(this);f.publications();f.start("camera",1)
        f.start("screen",2);f.bridge.reconnecting()
        f.consent(2);assertFalse(f.screenPublished)
        f.stop("camera",1);assertFalse(f.cameraPublished)
        f.bridge.reconnected();f.start("screen",3);f.consent(3)
        assertTrue(f.screenPublished)
        f.bridge.destroy()
    }

    @Test fun hundredsOfPendingTogglesConflateBehindOneSuspendedPublication()=runTest {
        val f=Fixture(this);f.publications()
        var completion:kotlin.coroutines.Continuation<Boolean>?=null
        var first=true
        `when`(f.participant.setCameraEnabled(true)).thenAnswer {
            if(first) {
                first=false
                @Suppress("UNCHECKED_CAST")
                completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Boolean>
                kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
            } else { f.cameraPublished=true;true }
        }
        f.cameraPublished=false;f.start("camera",1)
        for (generation in 2L..100) { f.stop("camera",generation-1);f.start("camera",generation) }
        f.stop("camera",100)
        f.cameraPublished=true;completion!!.resumeWith(Result.success(true));advanceUntilIdle()
        assertFalse(f.cameraPublished)
        assertEquals("idle",f.state().getJSONObject("camera").getString("phase"))
        // At most the first suspended start executes; all intermediate intents are superseded.
        verify(f.participant,times(1)).setCameraEnabled(true)
        f.bridge.destroy()
    }

    @Test fun sdkCancellationDoesNotKillTheReusableSourceController()=runTest {
        val f=Fixture(this);f.publications();var first=true
        `when`(f.participant.setCameraEnabled(true)).thenAnswer {
            if(first) { first=false;throw kotlinx.coroutines.CancellationException("SDK cancelled publication") }
            f.cameraPublished=true;true
        }
        f.cameraPublished=false;f.start("camera",1)
        assertEquals("failed",f.state().getJSONObject("camera").getString("phase"))
        f.start("camera",2);assertTrue(f.cameraPublished)
        f.stop("camera",2);assertFalse(f.cameraPublished);f.bridge.destroy()
    }

    @Test fun deniedForegroundServiceMustPreventMicrophonePublication()=runTest {
        val f=Fixture(this);f.publications()
        doThrow(SecurityException("microphone foreground service denied")).`when`(f.activity).requireForeground(anyString())
        f.mute(false)
        assertFalse("Microphone capture requires an acknowledged foreground service",f.microphonePublished)
        f.bridge.destroy()
    }

    @Test fun delayedServiceAcknowledgementAfterEndCannotStartMicrophone()=runTest {
        val f=Fixture(this); f.publications()
        var completion:kotlin.coroutines.Continuation<Unit>?=null
        doAnswer {
            @Suppress("UNCHECKED_CAST")
            completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Unit>
            kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
        }.`when`(f.activity).requireForeground(anyString())
        f.mute(false); assertNotNull(completion); assertFalse(f.microphonePublished)
        f.bridge.request("rtcClose", "fixture")
        completion!!.resumeWith(Result.success(Unit)); advanceUntilIdle()
        assertFalse(f.microphonePublished)
        assertEquals("Call ended.", f.state().getString("error"))
        verify(f.module, never()).setAudioRecordEnabled(true)
        f.bridge.destroy()
    }
    @Test fun overlappingServiceAckReconnectAndCaptureNeverRestoresOldMicrophoneIntent()=runTest {
        val f=Fixture(this); f.publications()
        repeat(100) { index ->
            val generation=(index+1).toLong()
            var completion:kotlin.coroutines.Continuation<Unit>?=null
            doAnswer {
                @Suppress("UNCHECKED_CAST")
                completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Unit>
                kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
            }.`when`(f.activity).requireForeground(anyString())
            f.mute(false,generation*2)
            assertNotNull(completion); assertFalse(f.microphonePublished)
            f.start("camera",generation); f.start("screen",generation)
            f.bridge.reconnecting(); f.gain(100)
            completion!!.resumeWith(Result.success(Unit)); advanceUntilIdle()
            f.consent(generation) // obsolete consent from before reconnect
            assertFalse(f.microphonePublished); assertFalse(f.screenPublished)
            assertTrue(f.state().getBoolean("microphoneRequiresUserAction"))
            f.bridge.reconnected(); f.stop("camera",generation); f.stop("screen",generation)
            doAnswer { Unit }.`when`(f.activity).requireForeground(anyString())
            f.mute(false,generation*2+1)
            assertTrue(f.microphonePublished); assertEquals(16000,f.sample())
            f.mute(true,generation*2+2); assertEquals(0,f.sample())
        }
        f.bridge.destroy(); assertEquals(0,f.sample())
        verify(f.room,times(1)).release()
    }
    @Test fun oneHundredStartupAcksOverlappingReconnectStayMuted()=runTest {
        val f=Fixture(this); f.publications()
        fun counter(name:String) = (f.bridge.javaClass.getDeclaredField(name).also { it.isAccessible=true }
            .get(f.bridge) as java.util.concurrent.atomic.AtomicLong).get()
        repeat(100) {
            var completion:kotlin.coroutines.Continuation<Unit>?=null
            doAnswer {
                @Suppress("UNCHECKED_CAST")
                completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Unit>
                kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
            }.`when`(f.activity).requireForeground(anyString())
            val startup=async { f.bridge.completeStartup(f.room,"fixture",counter("connectionEpoch"),true,
                counter("transportEpoch"),counter("microphoneIntent")) }
            runCurrent(); assertNotNull(completion); assertFalse(startup.isCompleted)
            f.bridge.reconnecting(); f.gain(100)
            completion!!.resumeWith(Result.success(Unit)); startup.await()
            assertFalse(f.microphonePublished)
            assertFalse(f.state().getBoolean("connected"))
            assertTrue(f.state().getBoolean("microphoneRequiresUserAction"))
            verify(f.module,never()).setAudioRecordEnabled(true)
            f.bridge.reconnected()
        }
        f.bridge.destroy()
    }
    @Test fun reconnectDuringStartupPublicationCannotReopenOutgoingPcm()=runTest {
        val f=Fixture(this); f.publications()
        var completion:kotlin.coroutines.Continuation<Boolean>?=null
        `when`(f.participant.setMicrophoneEnabled(true)).thenAnswer {
            @Suppress("UNCHECKED_CAST")
            completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Boolean>
            kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
        }
        val startup=async { f.bridge.completeStartup(f.room,"fixture",0,true,0,0) }
        runCurrent(); assertNotNull(completion)
        f.bridge.reconnecting(); assertEquals(0,f.sample())
        f.microphonePublished=true
        completion!!.resumeWith(Result.success(true)); startup.await(); advanceUntilIdle()
        assertFalse(f.microphonePublished); assertEquals(0,f.sample())
        assertFalse(f.state().getBoolean("connected"))
        assertTrue(f.state().getBoolean("microphoneRequiresUserAction"))
        f.bridge.destroy()
    }
    @Test fun oldDisconnectedEventWaitingOnBridgeCannotCloseReplacement()=runTest {
        val f=Fixture(this); f.publications()
        val scope=f.bridge.javaClass.getDeclaredField("scope").also {it.isAccessible=true}.get(f.bridge) as kotlinx.coroutines.CoroutineScope
        scope.coroutineContext[kotlinx.coroutines.Job]!!.cancel() // no new EGL startup in this callback test
        val executor=java.util.concurrent.Executors.newSingleThreadExecutor()
        val worker=java.util.concurrent.atomic.AtomicReference<Thread>()
        val event=mock(io.livekit.android.events.RoomEvent.Disconnected::class.java)
        lateinit var future:java.util.concurrent.Future<*>
        try {
            synchronized(f.bridge) {
                future=executor.submit {
                    worker.set(Thread.currentThread())
                    f.bridge.handleRoomEvent(f.room,"fixture",0,event)
                }
                val bean=Class.forName("java.lang.management.ManagementFactory").getMethod("getThreadMXBean").invoke(null)
                val getInfo=Class.forName("java.lang.management.ThreadMXBean").getMethod("getThreadInfo",java.lang.Long.TYPE)
                val getLock=Class.forName("java.lang.management.ThreadInfo").getMethod("getLockInfo")
                val getHash=Class.forName("java.lang.management.LockInfo").getMethod("getIdentityHashCode")
                val deadline=System.nanoTime()+java.util.concurrent.TimeUnit.SECONDS.toNanos(10)
                while (true) {
                    check(!future.isDone); check(System.nanoTime()<deadline)
                    val thread=worker.get()
                    if (thread?.state==Thread.State.BLOCKED) {
                        val lock=getLock.invoke(getInfo.invoke(bean,thread.id))
                        if (lock!=null && getHash.invoke(lock)==System.identityHashCode(f.bridge)) break
                    }
                    Thread.yield()
                }
                assertEquals("OK",f.bridge.request("rtcConnect","""{"id":"new","url":"fixture","token":"fixture","microphone":false}"""))
            }
            future.get(10,java.util.concurrent.TimeUnit.SECONDS)
            val id=f.bridge.javaClass.getDeclaredField("id").also {it.isAccessible=true}.get(f.bridge)
            assertEquals("new",id)
            verify(f.activity,never()).callClosed("new")
        } finally {
            executor.shutdownNow(); assertTrue(executor.awaitTermination(10,java.util.concurrent.TimeUnit.SECONDS))
            f.bridge.destroy()
        }
    }
    @Test fun retiredRoomPublicationCannotRestoreAudioOrTouchReplacement()=runTest {
        val f=Fixture(this); f.publications()
        var completion:kotlin.coroutines.Continuation<Boolean>?=null
        `when`(f.participant.setMicrophoneEnabled(true)).thenAnswer {
            @Suppress("UNCHECKED_CAST")
            completion=it.rawArguments.last() as kotlin.coroutines.Continuation<Boolean>
            kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
        }
        f.mute(false); assertNotNull(completion)
        f.bridge.close(); assertEquals(0,f.sample())
        val next=mock(Room::class.java,RETURNS_DEEP_STUBS)
        val nextModule=mock(livekit.org.webrtc.audio.JavaAudioDeviceModule::class.java)
        `when`(next.lkObjects.audioDeviceModule).thenReturn(nextModule)
        val nextGain=MicrophoneGain().also { it.muted=false } // new owner's explicit consent
        for ((field,value) in listOf("room" to next,"id" to "new","microphoneGain" to nextGain)) {
            f.bridge.javaClass.getDeclaredField(field).also {it.isAccessible=true}.set(f.bridge,value)
        }
        f.microphonePublished=true
        completion!!.resumeWith(Result.success(true)); advanceUntilIdle()
        assertFalse(f.microphonePublished); assertEquals(0,f.sample())
        assertFalse(nextGain.muted)
        verify(nextModule,never()).setAudioRecordEnabled(anyBoolean())
        verify(next,never()).disconnect(); verify(next,never()).release()
        verify(f.room,times(1)).disconnect(); verify(f.room,times(1)).release()
        f.bridge.destroy()
    }
    @Test fun reconnectZerosActualOutgoingAudioUntilAnExplicitUnmute()=runTest {
        val f=Fixture(this); f.publications(); f.gain(25); f.mute(false)
        assertEquals(4000,f.sample()); f.bridge.reconnecting(); assertEquals(0,f.sample())
        f.bridge.reconnected(); assertEquals(0,f.sample())
        assertTrue(f.state().getBoolean("microphoneRequiresUserAction"))
        f.mute(false,2); assertEquals(4000,f.sample())
        assertFalse(f.state().getBoolean("microphoneRequiresUserAction")); f.bridge.destroy()
    }

    @Test fun deniedRecordAudioNeverStartsForegroundOrPublishesMicrophone()=runTest {
        val f=Fixture(this); f.publications()
        `when`(f.activity.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO))
            .thenReturn(android.content.pm.PackageManager.PERMISSION_DENIED)
        f.mute(false)
        f.bridge.microphonePermissionResult(); advanceUntilIdle()
        assertFalse(f.microphonePublished)
        assertEquals(1L,f.state().getLong("microphoneFailureRequest"))
        verify(f.activity,never()).requireForeground(anyString())
        verify(f.module,never()).setAudioRecordEnabled(true)
        f.bridge.destroy()
    }

    @Test fun cameraStartsWhenNoRemoteParticipantHasJoinedYet()=runTest {
        val f=Fixture(this); f.publications()
        `when`(f.room.remoteParticipants).thenReturn(emptyMap())
        f.start("camera",1)
        assertTrue(f.cameraPublished)
        assertEquals("active",f.state().getJSONObject("camera").getString("phase"))
        f.bridge.destroy()
    }
}
