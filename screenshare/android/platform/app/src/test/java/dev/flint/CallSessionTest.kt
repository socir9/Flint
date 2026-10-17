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
class CallSessionTest {
    private suspend fun TestScope.owner(test: suspend TestScope.(CallSession, Context) -> Unit) {
        Dispatchers.setMain(UnconfinedTestDispatcher(testScheduler))
        // The OS Intent envelope is IPC; retain the real session/token admission.
        val foregroundFactory = mockStatic(CallForegroundService::class.java, RETURNS_MOCKS)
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
        } finally { foregroundFactory.close(); Dispatchers.resetMain() }
    }

    private fun withOwner(test: suspend TestScope.(CallSession, Context) -> Unit) = runTest {
        owner(test)
    }
    private fun CallSession.start(id: String) {
        callStarting(id)
        bridge.javaClass.getDeclaredField("id").also { it.isAccessible = true }.set(bridge, id)
    }

    @Test fun foregroundAckIsRequiredAndTimeoutIsExactlyFiveSeconds() = withOwner { session, context ->
        session.start("first")
        val pending = async { runCatching { session.requireForeground("first") } }
        runCurrent()
        assertFalse(session.lifecycle.foreground)
        advanceTimeBy(4_999); runCurrent(); assertFalse(pending.isCompleted)
        advanceTimeBy(1); runCurrent()
        assertTrue(pending.await().exceptionOrNull() is TimeoutCancellationException)
        assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        assertFalse(session.serviceReady("first", mock(CallForegroundService::class.java)))
        verify(context, times(1)).startForegroundService(any())
    }

    @Test fun staleAckAndServiceLossCannotAffectNextCall() = withOwner { session, _ ->
        session.start("old")
        val old = async { runCatching { session.requireForeground("old") } }; runCurrent()
        session.end("old"); session.start("new")
        val fresh = async { session.requireForeground("new") }; runCurrent()
        val service = mock(CallForegroundService::class.java)
        assertFalse(session.serviceReady("old", service)); assertFalse(fresh.isCompleted)
        assertTrue(session.serviceReady("new", service)); fresh.await()
        session.serviceFailed("old"); session.serviceDestroyed("old", service); session.end("old")
        assertEquals("new", session.lifecycle.id); assertTrue(session.lifecycle.foreground)
        assertTrue(old.await().isFailure)
        session.serviceDestroyed("new", service)
        assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
    }

    @Test fun backgroundOrDeniedPermissionNeverRequestsService() = withOwner { session, context ->
        session.start("first"); session.lifecycle.visibility(false)
        assertTrue(runCatching { session.requireForeground("first") }.isFailure)
        session.lifecycle.visibility(true)
        `when`(context.checkSelfPermission(Manifest.permission.RECORD_AUDIO)).thenReturn(PackageManager.PERMISSION_DENIED)
        assertTrue(runCatching { session.requireForeground("first") }.isFailure)
        verify(context, never()).startForegroundService(any())
        assertFalse(session.lifecycle.foreground)
    }

    @Test fun deniedSystemServiceStartEndsTheCallWithoutForegroundAdmission() = withOwner { session, context ->
        session.start("first")
        doThrow(SecurityException("while-in-use permission unavailable")).`when`(context).startForegroundService(any())
        assertTrue(runCatching { session.requireForeground("first") }.isFailure)
        assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        assertFalse(session.lifecycle.foreground)
    }

    @Test fun recreationReusesProcessOwnerAndRoomWhileOldDetachCannotHideNewUi() = withOwner { session, _ ->
        val field = CallSession::class.java.getDeclaredField("instance").also { it.isAccessible = true }
        val previous = field.get(null)
        field.set(null, session)
        try {
            val first = mock(FlintActivity::class.java); val next = mock(FlintActivity::class.java)
            session.attach(first); session.visibility(first, true); session.start("first")
            val pending = async { session.requireForeground("first") }; runCurrent()
            val service = mock(CallForegroundService::class.java)
            assertTrue(session.serviceReady("first", service)); pending.await()
            val bridge = session.bridge
            val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
            val roomField = bridge.javaClass.getDeclaredField("room").also { it.isAccessible = true }
            roomField.set(bridge, room)
            session.detach(first, false)
            assertTrue(session.lifecycle.foreground)
            assertSame(session, CallSession.get(next)); session.attach(next); session.visibility(next, true)
            session.detach(first, true) // delayed onDestroy from the old Activity
            assertTrue(session.lifecycle.visible); assertEquals("first", session.lifecycle.id)
            assertSame(bridge, session.bridge)
            assertSame(room, roomField.get(session.bridge))
            verify(room, never()).disconnect(); verify(room, never()).release()
            verify(service, never()).finish(anyString())
            session.detach(next, true)
            verify(service, times(1)).finish("first")
            verify(room, times(1)).disconnect(); verify(room, times(1)).release()
            assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        } finally { field.set(null, previous) }
    }
}
