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
    private class Gate {
        val entered = java.util.concurrent.CountDownLatch(1)
        val release = java.util.concurrent.CountDownLatch(1)
        fun hold() {
            entered.countDown()
            assertTrue("gate release", release.await(10, java.util.concurrent.TimeUnit.SECONDS))
        }
        fun awaitEntry() = assertTrue("gate entry", entered.await(10, java.util.concurrent.TimeUnit.SECONDS))
    }
    private class Workers : AutoCloseable {
        private val executor = java.util.concurrent.Executors.newFixedThreadPool(2)
        class Task<T>(val thread: java.util.concurrent.atomic.AtomicReference<Thread>, val future: java.util.concurrent.Future<T>) {
            fun result(): T = future.get(10, java.util.concurrent.TimeUnit.SECONDS)
            fun awaitBlocked(expectedLock: Any) {
                val deadline = System.nanoTime() + java.util.concurrent.TimeUnit.SECONDS.toNanos(10)
                while (thread.get()?.state != Thread.State.BLOCKED) {
                    check(!future.isDone) { "competing transition escaped serialization" }
                    check(System.nanoTime() < deadline) { "competing transition did not contend" }
                    Thread.yield()
                }
                // Android's compile bootclasspath omits java.management; this is
                // a JVM-only probe, so load its public interfaces reflectively.
                val bean = Class.forName("java.lang.management.ManagementFactory").getMethod("getThreadMXBean").invoke(null)
                val blocked = Class.forName("java.lang.management.ThreadMXBean")
                    .getMethod("getThreadInfo", java.lang.Long.TYPE).invoke(bean, thread.get().id)
                val lock = Class.forName("java.lang.management.ThreadInfo").getMethod("getLockInfo").invoke(blocked)
                val lockHash = Class.forName("java.lang.management.LockInfo").getMethod("getIdentityHashCode").invoke(lock)
                assertEquals("must contend on Session ownership, not the Lifecycle spy monitor",
                    System.identityHashCode(expectedLock), lockHash)
            }
        }
        fun <T> fork(action: () -> T): Task<T> {
            val thread = java.util.concurrent.atomic.AtomicReference<Thread>()
            val future = executor.submit(java.util.concurrent.Callable {
                // Mockito static mocks are thread-local; worker ACK uses Android logging/clock.
                mockStatic(Log::class.java).use {
                    mockStatic(SystemClock::class.java).use { thread.set(Thread.currentThread()); action() }
                }
            })
            return Task(thread, future)
        }
        override fun close() { executor.shutdownNow(); assertTrue(executor.awaitTermination(10, java.util.concurrent.TimeUnit.SECONDS)) }
    }
    private fun field(value: Any, name: String): Any? = value.javaClass.getDeclaredField(name).also { it.isAccessible = true }.get(value)
    private fun CallSession.pendingAck(): CompletableDeferred<*>? = field(this, "owner")?.let { field(it, "pending") }?.let { field(it, "ready") as CompletableDeferred<*> }
    private fun CallSession.boundService(): Any? = field(this, "owner")?.let { field(it, "service") }
    private fun CallSession.deliverAck(id: String, service: CallForegroundService): Boolean {
        // Same rejection cleanup as CallForegroundService.onStartCommand.
        val accepted = serviceReady(id, service)
        if (!accepted) { service.finish(id); serviceFailed(id) }
        return accepted
    }
    private fun finishCounts(service: CallForegroundService, old: Int, fresh: Int) {
        verify(service, times(old)).finish("old")
        verify(service, times(fresh)).finish("new")
        assertEquals(old + fresh, mockingDetails(service).invocations.count { it.method.name == "finish" })
    }
    private fun spyLifecycle(session: CallSession): CallLifecycle = spy(session.lifecycle).also { lifecycle ->
        CallSession::class.java.getDeclaredField("lifecycle").also { it.isAccessible = true }.set(session, lifecycle)
    }

    /** Hold a real lifecycle transition on one worker while the other contends.
     * The spy only supplies barriers; replacement/close always runs on another thread. */
    private suspend fun TestScope.interleave(session: CallSession, lifecycle: CallLifecycle,
        workers: Workers, ackFirst: Boolean, replace: Boolean, round: Int) {
        session.start("old")
        val admission = async { runCatching { session.requireForeground("old") } }; runCurrent()
        val oldPending = session.pendingAck()!!
        val oldService = mock(CallForegroundService::class.java)
        val freshService = mock(CallForegroundService::class.java)
        val gate = Gate()
        if (ackFirst) {
            doAnswer { invocation -> invocation.callRealMethod().also { gate.hold() } }.`when`(lifecycle).acknowledge("old")
        } else {
            doAnswer { invocation -> invocation.callRealMethod().also { gate.hold() } }.`when`(lifecycle).stop("old")
        }
        val first = workers.fork {
            if (ackFirst) session.deliverAck("old", oldService)
            else { if (replace) session.start("new") else session.callClosed("old"); false }
        }
        try {
            gate.awaitEntry()
            val second = workers.fork {
                if (!ackFirst) session.deliverAck("old", oldService)
                else { if (replace) session.start("new") else session.callClosed("old"); false }
            }
            try {
                second.awaitBlocked(field(session, "ownership")!!)
            } finally { gate.release.countDown() }
            assertEquals(ackFirst, if (ackFirst) first.result() else second.result())
            first.result(); second.result()
        } finally { gate.release.countDown() }
        doCallRealMethod().`when`(lifecycle).acknowledge("old")
        doCallRealMethod().`when`(lifecycle).stop("old")
        runCurrent(); admission.await()
        assertTrue(oldPending.isCompleted)
        assertNull(session.pendingAck()); assertNull(session.boundService())
        finishCounts(oldService, 1, 0)
        if (replace) {
            assertEquals("new", lifecycle.id)
            val fresh = async { session.requireForeground("new") }; runCurrent()
            val freshPending = session.pendingAck()!!
            assertNotSame(oldPending, freshPending)
            assertTrue(session.deliverAck("new", freshService)); fresh.await()
            assertTrue(freshPending.isCompleted); assertNull(session.pendingAck())
            assertSame(freshService, session.boundService())
            session.callClosed("new")
        }
        session.callClosed("old"); session.callClosed("new"); session.end("old"); session.end("new")
        finishCounts(oldService, 1, 0); finishCounts(freshService, 0, if (replace) 1 else 0)
        assertNull(session.pendingAck()); assertNull(session.boundService())
        assertEquals(CallLifecycle.Phase.Idle, lifecycle.phase)
        assertTrue(lifecycle.muted); assertFalse(lifecycle.foreground)
        if (round < 0) println("P2 ackFirst=$ackFirst replace=$replace finish_old=1 finish_new=${if (replace) 1 else 0} created_service_doubles=2 pending=0 phase=${lifecycle.phase}")
    }
    @Test fun ackOldAndReplacementContendOnTwoThreads() = withOwner { session, context ->
        Workers().use { interleave(session, spyLifecycle(session), it, true, true, -1) }
        verify(context, times(2)).startForegroundService(any())
    }
    @Test fun ackOldAndCloseContendOnTwoThreads() = withOwner { session, context ->
        Workers().use { interleave(session, spyLifecycle(session), it, true, false, -1) }
        verify(context, times(1)).startForegroundService(any())
    }
    @Test fun replacementBeforeAckRejectsOldOnTwoThreads() = withOwner { session, context ->
        Workers().use { interleave(session, spyLifecycle(session), it, false, true, -1) }
        verify(context, times(2)).startForegroundService(any())
    }
    @Test fun closeBeforeAckRejectsOldOnTwoThreads() = withOwner { session, context ->
        Workers().use { interleave(session, spyLifecycle(session), it, false, false, -1) }
        verify(context, times(1)).startForegroundService(any())
    }
    @Test fun oneThousandControlledTwoThreadInterleavings() = withOwner { session, context ->
        val lifecycle = spyLifecycle(session)
        Workers().use { workers ->
            repeat(1_000) { round -> interleave(session, lifecycle, workers, round % 4 < 2, round % 2 == 0, round) }
        }
        verify(context, times(1_500)).startForegroundService(any())
        println("P2 stress rounds=1000 ack_before_replace=250 ack_before_close=250 replace_before_ack=250 close_before_ack=250 finish_old=1000 finish_new=500 service_start_requests=1500 created_service_doubles=2000 created_pending_deferred=1500 completed_or_cancelled=1500 pending=0 phase=${lifecycle.phase}")
    }
    @Test fun oldTimeoutCancellationCannotClearNewPendingAck() = withOwner { session, context ->
        session.start("old")
        val old = async { runCatching { session.requireForeground("old") } }; runCurrent()
        val oldPending = session.pendingAck()!!
        advanceTimeBy(4_999); runCurrent()
        session.start("new")
        val fresh = async { session.requireForeground("new") }; runCurrent()
        val freshPending = session.pendingAck()!!
        advanceTimeBy(1); runCurrent()
        assertTrue(old.await().isFailure); assertTrue(oldPending.isCancelled)
        assertSame(freshPending, session.pendingAck()); assertFalse(fresh.isCompleted)
        val staleService = mock(CallForegroundService::class.java)
        assertFalse(session.deliverAck("old", staleService))
        session.serviceFailed("old"); session.serviceDestroyed("old", staleService); session.end("old")
        assertSame(freshPending, session.pendingAck()); assertFalse(freshPending.isCompleted)
        val currentService = mock(CallForegroundService::class.java)
        assertTrue(session.deliverAck("new", currentService)); fresh.await()
        session.callClosed("new")
        finishCounts(staleService, 1, 0); finishCounts(currentService, 0, 1)
        assertNull(session.pendingAck()); assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        verify(context, times(2)).startForegroundService(any())
    }
    @Test fun serviceLossAndRepeatedEndFromOldAccountLeaveNewOwnerUntouched() = withOwner { session, context ->
        session.start("old")
        val old = async { session.requireForeground("old") }; runCurrent()
        val oldService = mock(CallForegroundService::class.java)
        assertTrue(session.deliverAck("old", oldService)); old.await()
        session.end("old"); session.end("old"); session.callClosed("old")
        session.start("new")
        val fresh = async { session.requireForeground("new") }; runCurrent()
        val freshPending = session.pendingAck()
        Workers().use { workers ->
            workers.fork { repeat(10) { session.serviceFailed("old"); session.serviceDestroyed("old", oldService); session.end("old"); session.callClosed("old") } }.result()
        }
        assertSame(freshPending, session.pendingAck()); assertFalse(fresh.isCompleted)
        val currentService = mock(CallForegroundService::class.java)
        assertTrue(session.deliverAck("new", currentService)); fresh.await()
        session.serviceDestroyed("old", oldService); session.end("old") // old immutable PendingIntent token
        assertEquals("new", session.lifecycle.id); assertSame(currentService, session.boundService())
        session.end("new"); session.end("new"); session.serviceFailed("new"); session.serviceDestroyed("new", currentService)
        finishCounts(oldService, 1, 0); finishCounts(currentService, 0, 1)
        assertNull(session.pendingAck()); assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        verify(context, times(2)).startForegroundService(any())
    }
    @Test fun backgroundCallbacksRejectPendingAckAndPreserveAcknowledgedService() = withOwner { session, context ->
        val ui = mock(FlintActivity::class.java)
        session.attach(ui); session.visibility(ui, true); session.start("old")
        val old = async { runCatching { session.requireForeground("old") } }; runCurrent()
        session.visibility(ui, false)
        val oldService = mock(CallForegroundService::class.java)
        assertFalse(session.canStartService("old")); assertFalse(session.deliverAck("old", oldService))
        assertTrue(old.await().isFailure); assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        session.visibility(ui, true); session.start("new")
        val fresh = async { session.requireForeground("new") }; runCurrent()
        val currentService = mock(CallForegroundService::class.java)
        assertTrue(session.deliverAck("new", currentService)); fresh.await()
        session.visibility(ui, false); session.serviceFailed("old"); session.serviceDestroyed("old", oldService)
        assertEquals(CallLifecycle.Phase.BackgroundActive, session.lifecycle.phase)
        session.microphoneChanged("new", true); session.transportChanged("new", true); session.transportChanged("new", false)
        assertTrue(session.lifecycle.muted); assertTrue(session.lifecycle.foreground)
        session.serviceDestroyed("new", currentService)
        finishCounts(oldService, 1, 0); finishCounts(currentService, 0, 1)
        assertNull(session.pendingAck()); assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
        verify(context, times(2)).startForegroundService(any())
    }
    @Test fun simultaneousWaitersShareOneOwnerAndOneStartRequest() = withOwner { session, context ->
        session.start("old")
        val first = async { session.requireForeground("old") }; val second = async { session.requireForeground("old") }; runCurrent()
        val pending = session.pendingAck()!!
        verify(context, times(1)).startForegroundService(any())
        val service = mock(CallForegroundService::class.java)
        assertTrue(session.deliverAck("old", service)); first.await(); second.await()
        assertTrue(pending.isCompleted); assertNull(session.pendingAck())
        session.callClosed("old"); session.callClosed("old"); finishCounts(service, 1, 0)
    }
    @Test fun androidStartIpcDoesNotHoldOwnershipLock() = withOwner { session, context ->
        session.start("old")
        Workers().use { workers ->
            doAnswer {
                // A callback from a different thread during IPC must finish, not deadlock.
                workers.fork { session.callStarting("new") }.result()
                throw SecurityException("old request denied after replacement")
            }.`when`(context).startForegroundService(any())
            assertTrue(runCatching { session.requireForeground("old") }.isFailure)
        }
        assertEquals("new", session.lifecycle.id); assertNull(session.pendingAck())
        session.callClosed("new"); assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
    }
    @Test fun deferredContinuationCanEnterBridgeWithoutHoldingOwnership() = withOwner { session, _ ->
        session.start("old")
        val pending = async { session.requireForeground("old") }; runCurrent()
        val completion = session.pendingAck()!!
        Workers().use { workers ->
            completion.invokeOnCompletion {
                workers.fork { synchronized(session.bridge) { session.transportChanged("old", false) } }.result()
            }
            assertTrue(session.deliverAck("old", mock(CallForegroundService::class.java)))
            pending.await()
        }
        session.callClosed("old"); assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
    }
    @Test fun serviceFinishChecksActualOwnerAndStopsOnlyOnce() = withOwner { _, _ ->
        val mainLooper = Looper.getMainLooper()
        `when`(Looper.myLooper()).thenReturn(mainLooper)
        val service = mock(CallForegroundService::class.java)
        CallForegroundService::class.java.getDeclaredField("owner").also { it.isAccessible = true }.set(service, "new")
        CallForegroundService::class.java.getDeclaredField("lastStart").also { it.isAccessible = true }.setInt(service, 7)
        doCallRealMethod().`when`(service).finish(anyString())
        service.finish("old")
        verify(service, never()).stopForeground(anyInt()); verify(service, never()).stopSelfResult(anyInt())
        service.finish("new"); service.finish("new"); service.finish("old")
        verify(service, times(1)).stopForeground(android.app.Service.STOP_FOREGROUND_REMOVE)
        verify(service, times(1)).stopSelfResult(7)
        assertEquals("", field(service, "owner"))
    }
    @Test fun queuedOldFinishCannotStopServiceAfterNewOwnerAcquiresIt() = withOwner { _, _ ->
        val mainLooper = Looper.getMainLooper()
        val handler = mock(Handler::class.java)
        val queued = java.util.concurrent.atomic.AtomicReference<Runnable>()
        doAnswer { queued.set(it.getArgument(0)); true }.`when`(handler).post(any())
        val service = mock(CallForegroundService::class.java)
        val token = CallForegroundService::class.java.getDeclaredField("owner").also { it.isAccessible = true }
        token.set(service, "old")
        CallForegroundService::class.java.getDeclaredField("main").also { it.isAccessible = true }.set(service, handler)
        doCallRealMethod().`when`(service).finish(anyString())
        `when`(Looper.myLooper()).thenReturn(null)
        service.finish("old")
        token.set(service, "new")
        `when`(Looper.myLooper()).thenReturn(mainLooper)
        queued.get().run()
        assertEquals("new", token.get(service))
        verify(service, never()).stopForeground(anyInt()); verify(service, never()).stopSelfResult(anyInt())
    }
    @Test fun endClosesMediaBeforeFinishingForegroundService() = withOwner { session, _ ->
        session.start("old")
        val pending = async { session.requireForeground("old") }; runCurrent()
        val service = mock(CallForegroundService::class.java)
        assertTrue(session.deliverAck("old", service)); pending.await()
        val room = mock(Room::class.java, RETURNS_DEEP_STUBS)
        session.bridge.javaClass.getDeclaredField("room").also { it.isAccessible = true }.set(session.bridge, room)
        session.end("old")
        val order = inOrder(room, service)
        order.verify(room).disconnect(); order.verify(room).release(); order.verify(service).finish("old")
        session.end("old"); finishCounts(service, 1, 0)
        assertEquals(CallLifecycle.Phase.Idle, session.lifecycle.phase)
    }
}
