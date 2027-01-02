package dev.flint

import android.Manifest.permission.RECORD_AUDIO
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager.PERMISSION_DENIED
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.media.AudioDeviceInfo
import io.livekit.android.ConnectOptions
import io.livekit.android.LiveKit
import io.livekit.android.LiveKitOverrides
import io.livekit.android.RoomOptions
import io.livekit.android.events.RoomEvent
import io.livekit.android.room.Room
import io.livekit.android.room.participant.LocalParticipant
import io.livekit.android.room.track.LocalTrackPublication
import io.livekit.android.room.track.Track
import io.livekit.android.room.track.VideoTrack
import io.livekit.android.room.track.screencapture.ScreenCaptureParams
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.coroutines.Continuation
import kotlin.coroutines.intrinsics.COROUTINE_SUSPENDED
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.test.*
import livekit.org.webrtc.VideoFrame
import livekit.org.webrtc.VideoSink
import livekit.org.webrtc.audio.JavaAudioDeviceModule
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.mockito.ArgumentCaptor
import org.mockito.MockedConstruction
import org.mockito.Mockito.*
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadow.api.Shadow

/** Drive a real bridge through isolated Android/LiveKit boundaries. Never open devices or a network. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], shadows = [RealtimeBridgeSessionTest.LiveKitBoundary::class])
@OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class RealtimeBridgeSessionTest {
    @Implements(value = LiveKit::class, isInAndroidSdk = false)
    class LiveKitBoundary {
        lateinit var newRoom: (RoomOptions, LiveKitOverrides) -> Room

        @Implementation
        fun init(context: Context) = Unit

        @Implementation
        fun create(context: Context, options: RoomOptions, overrides: LiveKitOverrides): Room =
            newRoom(options, overrides)
    }

    private val host = mock(RtcHost::class.java)
    private lateinit var bridge: RealtimeBridge

    private val sdk get() = Shadow.extract<LiveKitBoundary>(LiveKit)
    private val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
    private val local = mock(LocalParticipant::class.java)
    private val input = mock(JavaAudioDeviceModule::class.java)
    private val events = MutableSharedFlow<RoomEvent>(extraBufferCapacity = 8)
    private lateinit var options: RoomOptions
    private lateinit var receivePixels: (ByteArray) -> Unit
    private lateinit var previewPixels: (ByteArray) -> Unit

    @Suppress("UNCHECKED_CAST")
    private fun session(check: suspend TestScope.(MockedConstruction<AndroidVideoEngine>) -> Unit) = runTest {
        Dispatchers.setMain(StandardTestDispatcher(testScheduler))
        try {
            `when`(host.checkSelfPermission(RECORD_AUDIO)).thenReturn(PERMISSION_GRANTED)
            `when`(host.applicationContext).thenReturn(mock(Context::class.java))
            `when`(room.localParticipant).thenReturn(local)
            `when`(room.remoteParticipants).thenReturn(emptyMap())
            `when`(room.lkObjects.audioDeviceModule).thenReturn(input)
            `when`(room.events.events).thenReturn(events)
            `when`(local.setMicrophoneEnabled(false)).thenReturn(true)
            sdk.newRoom = { requested, _ -> options = requested; room }
            bridge = RealtimeBridge(host) { listOf("h264") }
            mockConstruction(AndroidVideoEngine::class.java) { _, creation ->
                receivePixels = creation.arguments()[0] as (ByteArray) -> Unit
                previewPixels = creation.arguments()[1] as (ByteArray) -> Unit
            }.use { engines ->
                try {
                    check(engines)
                } finally {
                    val released = CountDownLatch(1)
                    try {
                        bridge.closeIfOwned("call") { released.countDown() }
                        runCurrent()
                        assertTrue("RTC resources still held", released.await(5, TimeUnit.SECONDS))
                    } finally {
                        bridge.destroy()
                        runCurrent()
                    }
                }
            }
        } finally {
            sdk.newRoom = { _, _ -> error("no active test session") }
            Dispatchers.resetMain()
        }
    }

    private fun state() = JSONObject(bridge.request("rtcState", "call"))

    private fun TestScope.connect(bitrate: Int = 128000, device: String = "") {
        assertEquals("OK", bridge.request("rtcConnect",
            """{"id":"call","url":"fixture","token":"fixture","inputVolume":36,"bitrate":$bitrate,"device":"$device"}"""))
        runCurrent()
    }

    @Test fun sdkCreationFailureReleasesTheEngineAndKeepsTheCallInactive() = session { engines ->
        var attempts = 0
        sdk.newRoom = { _, _ -> attempts++; error("fixture refused room") }
        connect()
        assertEquals(1, attempts)
        assertFalse(bridge.isConnected())
        assertEquals("Android media engine could not start.", state().getString("error"))
        verify(engines.constructed().single()).close()
        verify(host, never()).requireForeground("call")
    }

    @Test fun successfulJoinAppliesMediaDefaultsAndStartsWithInputDisabled() = session {
        connect(bitrate = 600000)
        assertTrue(bridge.isConnected())
        assertFalse(bridge.usesCallMicrophone())
        assertEquals(36.0, state().getDouble("inputGainPercent"), 0.0)
        verify(host).microphoneChanged("call", false)
        verify(local).setMicrophoneEnabled(false)
        verify(local, never()).getOrCreateDefaultAudioTrack()
        verify(input, never()).setAudioRecordEnabled(true)
        assertEquals(320000, options.audioTrackPublishDefaults!!.audioBitrate)
        assertFalse(options.audioTrackPublishDefaults!!.dtx)
        assertTrue(options.audioTrackPublishDefaults!!.red)
        assertEquals("h264", options.videoTrackPublishDefaults!!.videoCodec)
        assertFalse(options.videoTrackPublishDefaults!!.simulcast)
        assertEquals("h264", options.screenShareTrackPublishDefaults!!.videoCodec)
        assertFalse(options.screenShareTrackPublishDefaults!!.simulcast)
    }

    @Test fun connectionRefusalReleasesMediaAndDoesNotExposeSdkFailureDetails() = session { engines ->
        doThrow(IllegalStateException("private transport description")).`when`(room)
            .connect(eq("fixture") ?: "", eq("fixture") ?: "", any(ConnectOptions::class.java) ?: ConnectOptions())
        connect()
        assertEquals("Android media connection failed. Reconnect the call.", state().getString("error"))
        assertFalse(bridge.isConnected())
        verify(host, never()).requireForeground("call")
        verify(host, timeout(5000)).callClosed("call")
        verify(room).disconnect()
        verify(room).release()
        verify(engines.constructed().single()).close()
        assertEquals(0, events.subscriptionCount.value)
    }

    @Test fun rememberedDeviceIsAppliedOnJoinButExplicitSelectionTakesPriority() = session {
        val usb = mock(AudioDeviceInfo::class.java)
        val headset = mock(AudioDeviceInfo::class.java)
        `when`(host.inputDevice("usb")).thenReturn(usb)
        `when`(host.inputDevice("headset")).thenReturn(headset)
        assertEquals("OK", bridge.selectInputDevice("usb"))
        connect(bitrate = -1, device = "headset")
        assertTrue(bridge.isConnected())
        verify(input).setPreferredInputDevice(headset)
        verify(input, never()).setPreferredInputDevice(usb)
        assertEquals(64000, options.audioTrackPublishDefaults!!.audioBitrate)
    }

    @Test fun selectedInputDisappearingDuringConnectClosesTheRoomWithoutActivatingInput() = session { engines ->
        val usb = mock(AudioDeviceInfo::class.java)
        `when`(host.inputDevice("usb")).thenReturn(usb, null)
        assertEquals("OK", bridge.selectInputDevice("usb"))
        connect()
        assertFalse(bridge.isConnected())
        assertEquals("Android media connection failed. Reconnect the call.", state().getString("error"))
        verify(host, timeout(5000)).callClosed("call")
        verify(host, never()).requireForeground("call")
        verify(local, never()).setMicrophoneEnabled(true)
        verify(room).release()
        verify(engines.constructed().single()).close()
    }

    @Test fun closeWhilePermissionIsResumedPreventsSdkInitialization() = session { engines ->
        `when`(host.checkSelfPermission(RECORD_AUDIO)).thenReturn(PERMISSION_DENIED, PERMISSION_GRANTED)
        connect()
        verify(host).requestPermissions(arrayOf(RECORD_AUDIO), 75)
        bridge.microphonePermissionResult()
        assertEquals("OK", bridge.request("rtcClose", "call"))
        runCurrent()
        assertFalse(bridge.isConnected())
        assertEquals("Call ended.", state().getString("error"))
        verify(host, never()).stopMicrophoneForCall()
        assertTrue(engines.constructed().isEmpty())
    }

    @Test fun closeDuringSdkCreationReleasesUnclaimedRoomWithoutJoiningIt() = session { engines ->
        sdk.newRoom = { _, _ ->
            bridge.request("rtcClose", "call")
            room
        }
        connect()
        assertFalse(bridge.isConnected())
        assertEquals("Call ended.", state().getString("error"))
        assertEquals(0, events.subscriptionCount.value)
        verify(room).release()
        verify(room, never()).disconnect()
        verify(engines.constructed().single()).close()
        verify(host, never()).requireForeground("call")
    }

    @Test fun lateConnectionCompletionAfterCloseCannotReopenMicrophoneOrRoom() = session { engines ->
        lateinit var finish: Continuation<Unit>
        doAnswer {
            @Suppress("UNCHECKED_CAST")
            val continuation = it.rawArguments.last() as Continuation<Unit>
            finish = continuation
            COROUTINE_SUSPENDED
        }.`when`(room).connect(eq("fixture") ?: "", eq("fixture") ?: "",
            any(ConnectOptions::class.java) ?: ConnectOptions())
        connect()
        assertEquals(1, events.subscriptionCount.value)
        assertFalse(bridge.isConnected())
        assertEquals("OK", bridge.request("rtcClose", "call"))
        runCurrent()
        verify(host, timeout(5000)).callClosed("call")
        finish.resumeWith(Result.success(Unit))
        runCurrent()
        assertEquals(0, events.subscriptionCount.value)
        assertFalse(bridge.isConnected())
        assertEquals("Call ended.", state().getString("error"))
        verify(host, never()).requireForeground("call")
        verify(input, never()).setAudioRecordEnabled(true)
        verify(room).release()
        verify(engines.constructed().single()).close()
    }

    @Test fun sdkEventsFenceAudioDuringReconnectAndRetireTheSubscriptionOnHangup() = session {
        connect()
        assertEquals(1, events.subscriptionCount.value)
        events.emit(mock(RoomEvent.Reconnecting::class.java))
        runCurrent()
        assertFalse(bridge.isConnected())
        verify(host).transportChanged("call", true)
        assertTrue(state().getBoolean("microphoneRequiresUserAction"))
        events.emit(mock(RoomEvent.Reconnected::class.java))
        runCurrent()
        assertTrue(bridge.isConnected())
        verify(host).transportChanged("call", false)
        assertFalse(bridge.usesCallMicrophone())
        events.emit(mock(RoomEvent.Disconnected::class.java))
        runCurrent()
        verify(host, timeout(5000)).callClosed("call")
        assertEquals(0, events.subscriptionCount.value)
        assertFalse(bridge.isConnected())
        verify(room).release()
    }

    @Test fun framesAreDeliveredOnceAndLateCallbacksCannotReviveRetiredPixels() = session { engines ->
        connect()
        val remote = byteArrayOf(3, 5, 7)
        val preview = byteArrayOf(11, 13)
        receivePixels(byteArrayOf(1))
        receivePixels(remote)
        previewPixels(preview)
        assertNull(bridge.localFrame())
        `when`(host.isRtcPreviewVisible()).thenReturn(true)
        assertSame(preview, bridge.localFrame())
        assertNull(bridge.localFrame())
        assertSame(remote, bridge.frame())
        assertNull(bridge.frame())
        bridge.recycleFrame(remote)
        verify(engines.constructed().single()).recycleFrame(remote)
        assertEquals(1L, state().getLong("localVideoFrames"))
        assertEquals("OK", bridge.request("rtcClose", "call"))
        runCurrent()
        receivePixels(remote)
        previewPixels(preview)
        assertNull(bridge.frame())
        assertNull(bridge.localFrame())
        bridge.recycleFrame(preview)
        verify(engines.constructed().single(), never()).recycleFrame(preview)
    }

    @Test fun hiddenAndDetachedRemoteRenderersCannotSendFramesToTheEngine() = session { engines ->
        connect()
        val track = mock(VideoTrack::class.java)
        bridge.remoteVideoSubscribed(track, Track.Source.CAMERA)
        val renderer = ArgumentCaptor.forClass(VideoSink::class.java)
        verify(track).addRenderer(renderer.capture() ?: VideoSink { })
        val frame = mock(VideoFrame::class.java)
        val engine = engines.constructed().single()
        renderer.value.onFrame(frame)
        verify(engine, never()).receive(frame)
        `when`(host.isRtcPreviewVisible()).thenReturn(true)
        renderer.value.onFrame(frame)
        verify(engine).receive(frame)
        bridge.remoteVideoUnsubscribed(track)
        renderer.value.onFrame(frame)
        verify(engine, times(1)).receive(frame)
        verify(track).removeRenderer(renderer.value)
    }

    private fun TestScope.requestScreen(generation: Int, captureAudio: Boolean = false) {
        `when`(host.requestRtcShare("call", generation.toLong())).thenReturn(true)
        assertEquals("OK", bridge.request("rtcCaptureRequest",
            """{"id":"call","source":"screen","generation":$generation}"""))
        assertEquals("OK", bridge.request("rtcVideo", """{"id":"call","camera":false,"generation":$generation,
            "resolution":"640x360","fps":30,"audioBitrate":96000,"codec":"h264","captureAudio":$captureAudio}"""))
        runCurrent()
        verify(host).requestRtcShare("call", generation.toLong())
    }

    private fun TestScope.consent(generation: Long) {
        bridge.screenResult("call", generation, Activity.RESULT_OK, mock(Intent::class.java))
        runCurrent()
    }

    private suspend fun publishScreen(track: VideoTrack): () -> Unit {
        val publication = mock(LocalTrackPublication::class.java)
        `when`(publication.track).thenReturn(track)
        `when`(local.getTrackPublication(Track.Source.SCREEN_SHARE)).thenReturn(publication)
        `when`(local.setScreenShareEnabled(false)).thenReturn(true)
        var stop: (() -> Unit)? = null
        `when`(local.setScreenShareEnabled(eq(true), isNotNull())).thenAnswer {
            stop = it.getArgument<ScreenCaptureParams>(1).onStop
            true
        }
        return { requireNotNull(stop).invoke() }
    }

    @Test fun projectionStopRemovesLocalRendererAndFencesLateFrames() = session { engines ->
        connect()
        val track = mock(VideoTrack::class.java)
        val stopped = publishScreen(track)
        requestScreen(1)
        consent(1)
        assertEquals("active", state().getJSONObject("screen").getString("phase"))
        val renderer = ArgumentCaptor.forClass(VideoSink::class.java)
        verify(track).addRenderer(renderer.capture() ?: VideoSink { })
        val frame = mock(VideoFrame::class.java)
        val engine = engines.constructed().single()
        `when`(host.isRtcPreviewVisible()).thenReturn(true)
        renderer.value.onFrame(frame)
        verify(engine).preview(frame)
        stopped()
        runCurrent()
        assertEquals("idle", state().getJSONObject("screen").getString("phase"))
        verify(track).removeRenderer(renderer.value)
        renderer.value.onFrame(frame)
        verify(engine, times(1)).preview(frame)
        assertTrue(bridge.isConnected())
    }

    @Test fun missingScreenTrackAfterPublicationRollsBackBeforeAudioOrPreview() = session {
        connect()
        `when`(local.setScreenShareEnabled(false)).thenReturn(true)
        `when`(local.setScreenShareEnabled(eq(true), isNotNull())).thenReturn(true)
        bridge.screenAudioFactory = { _, _, _ -> throw AssertionError("audio requires published video") }
        requestScreen(1, captureAudio = true)
        consent(1)
        val publication = inOrder(local)
        publication.verify(local).setScreenShareEnabled(eq(true), isNotNull())
        publication.verify(local).getTrackPublication(Track.Source.SCREEN_SHARE)
        publication.verify(local).setScreenShareEnabled(false)
        assertEquals("failed", state().getJSONObject("screen").getString("phase"))
        verify(local, times(2)).setScreenShareEnabled(false)
        verify(host, never()).microphoneChanged("call", true)
        assertTrue(bridge.isConnected())
    }

    private fun TestScope.stopScreen(generation: Int) {
        assertEquals("OK", bridge.request("rtcVideoStop",
            """{"id":"call","source":"screen","generation":$generation}"""))
        runCurrent()
    }

    @Test fun stopWhileScreenPublicationIsSuspendedNeverStartsTheAudioCapture() = session {
        connect()
        val track = mock(VideoTrack::class.java)
        publishScreen(track)
        bridge.screenAudioFactory = { _, _, _ -> throw AssertionError("stopped source started audio") }
        lateinit var publication: Continuation<Boolean>
        doAnswer {
            @Suppress("UNCHECKED_CAST")
            val pending = it.rawArguments.last() as Continuation<Boolean>
            publication = pending
            COROUTINE_SUSPENDED
        }.`when`(local).setScreenShareEnabled(eq(true), isNotNull())
        requestScreen(1, captureAudio = true)
        consent(1)
        assertEquals("starting", state().getJSONObject("screen").getString("phase"))
        stopScreen(1)
        publication.resumeWith(Result.success(true))
        runCurrent()
        assertEquals("idle", state().getJSONObject("screen").getString("phase"))
        assertFalse(state().getBoolean("screenAudioActive"))
        verify(local, times(2)).setScreenShareEnabled(false)
        verify(track, never()).addRenderer(any(VideoSink::class.java) ?: VideoSink { })
    }

    @Test fun unrecoverableScreenShutdownRetiresRoomInsteadOfKeepingHalfPublishedMedia() = session {
        connect()
        `when`(local.setScreenShareEnabled(false)).thenReturn(false)
        bridge.request("rtcCaptureRequest", """{"id":"call","source":"screen","generation":1}""")
        bridge.request("rtcVideo", """{"id":"call","camera":false,"generation":1,
            "resolution":"640x360","fps":30,"codec":"h264"}""")
        runCurrent()
        assertFalse(bridge.isConnected())
        verify(local, times(2)).setScreenShareEnabled(false)
        verify(host, timeout(5000)).callClosed("call")
        verify(room).release()
        verify(host, never()).requestRtcShare(anyString(), anyLong())
    }

    private fun mockAudio(): StreamAudio {
        val audio = mock(StreamAudio::class.java)
        doAnswer { it.getArgument<() -> Unit>(0).invoke() }.`when`(audio)
            .beforeRoomRelease(any() ?: {})
        return audio
    }

    @Test fun lateAudioPublicationAfterStopDoesNotReattachItsVideoRenderer() = session {
        connect()
        val track = mock(VideoTrack::class.java)
        publishScreen(track)
        val audio = mockAudio()
        bridge.screenAudioFactory = { _, _, _ -> audio }
        lateinit var startup: Continuation<Unit>
        doAnswer {
            @Suppress("UNCHECKED_CAST")
            val pending = it.rawArguments.last() as Continuation<Unit>
            startup = pending
            COROUTINE_SUSPENDED
        }.`when`(audio).start(track, false, 96000)
        requestScreen(1, captureAudio = true)
        consent(1)
        stopScreen(1)
        startup.resumeWith(Result.success(Unit))
        runCurrent()
        assertEquals("idle", state().getJSONObject("screen").getString("phase"))
        verify(audio).stopAcceptingCallbacks()
        verify(audio, timeout(5000)).close()
        verify(track, never()).addRenderer(any(VideoSink::class.java) ?: VideoSink { })
        assertTrue(bridge.isConnected())
    }

    @Test fun rejectedMicrophoneRestoreAfterScreenStopReportsPrivacyFailure() = session {
        connect()
        val track = mock(VideoTrack::class.java)
        publishScreen(track)
        val audio = mockAudio()
        bridge.screenAudioFactory = { _, _, _ -> audio }
        requestScreen(1, captureAudio = true)
        consent(1)
        assertEquals("active", state().getJSONObject("screen").getString("phase"))
        verify(audio).start(track, false, 96000)
        `when`(local.setMicrophoneEnabled(false)).thenReturn(false)
        stopScreen(1)
        assertEquals("idle", state().getJSONObject("screen").getString("phase"))
        assertEquals("Could not restore the microphone after screen sharing.", state().getString("error"))
        verify(host, times(2)).microphoneChanged("call", false)
        verify(input, never()).setAudioRecordEnabled(true)
        assertFalse(bridge.usesCallMicrophone())
        assertTrue(bridge.isConnected())
    }

    @Test fun replacementAudioWaitsForPreviousDisposalAndRollsBackOnlyTheNewGeneration() = session {
        connect()
        val track = mock(VideoTrack::class.java)
        publishScreen(track)
        val first = mockAudio()
        val second = mockAudio()
        val audio = ArrayDeque(listOf(first, second))
        bridge.screenAudioFactory = { _, _, _ -> audio.removeFirst() }
        lateinit var disposal: Continuation<Unit>
        doAnswer {
            @Suppress("UNCHECKED_CAST")
            val pending = it.rawArguments.last() as Continuation<Unit>
            disposal = pending
            COROUTINE_SUSPENDED
        }.`when`(first).awaitClosed()
        doThrow(MicrophoneProcessingUnavailable("Audio filter unavailable.")).`when`(second)
            .start(track, false, 96000)

        requestScreen(1, captureAudio = true)
        consent(1)
        stopScreen(1)
        verify(first).stopAcceptingCallbacks()
        verify(first, timeout(5000)).close()
        requestScreen(2, captureAudio = true)
        consent(2)
        assertEquals("active", state().getJSONObject("screen").getString("phase"))
        verify(second, never()).start(track, false, 96000)
        disposal.resumeWith(Result.success(Unit))
        runCurrent()
        verify(second).start(track, false, 96000)
        verify(second, timeout(5000)).close()
        val screen = state().getJSONObject("screen")
        assertEquals("failed", screen.getString("phase"))
        assertEquals(2L, screen.getLong("generation"))
        assertEquals("Audio filter unavailable.", state().getString("error"))
        assertTrue(bridge.isConnected())
    }
}
