package dev.flint

import org.junit.Assert.*
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors

class CaptureFenceTest {
    @Test fun oldStopAndPermissionCannotAffectTheNextGeneration() {
        val fence=CaptureFence()
        assertTrue(fence.request("screen",1));assertTrue(fence.start("screen",1))
        assertTrue(fence.stop("screen",1));assertTrue(fence.request("screen",2))
        assertFalse(fence.start("screen",1));assertFalse(fence.stop("screen",1))
        assertFalse(fence.complete("screen",1,"active"))
        assertTrue(fence.start("screen",2));assertTrue(fence.complete("screen",2,"active"))
        assertEquals(CaptureFence.State(2,"active"),fence.state("screen"))
        assertEquals(3L,fence.rejected)
    }
    @Test fun sourcesAndSessionCloseHaveIndependentOwnership() {
        val fence=CaptureFence()
        fence.request("screen",1);fence.start("screen",1);fence.complete("screen",1,"active")
        fence.request("camera",2);fence.start("camera",2);fence.complete("camera",2,"active")
        fence.stop("camera",2);fence.complete("camera",2,"idle")
        assertEquals("active",fence.state("screen").phase)
        fence.close()
        assertFalse(fence.start("screen",1));assertFalse(fence.complete("screen",1,"active"))
        assertFalse(fence.request("camera",3));assertEquals("idle",fence.state("screen").phase)
    }
    @Test fun concurrentStartsAndStopsAlwaysFenceOlderOwners() {
        val fence=CaptureFence();val gate=CountDownLatch(1);val pool=Executors.newFixedThreadPool(4)
        try {
            val jobs=(1L..100).map { generation -> pool.submit {
                gate.await();fence.request("camera",generation);fence.start("camera",generation);fence.stop("camera",generation)
            } }
            gate.countDown();jobs.forEach { it.get() }
            assertEquals(100L,fence.state("camera").generation)
            assertFalse(fence.stop("camera",99));assertFalse(fence.complete("camera",99,"active"))
        } finally { pool.shutdownNow() }
    }
}
