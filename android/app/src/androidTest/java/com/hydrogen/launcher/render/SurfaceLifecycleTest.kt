package com.hydrogen.launcher.render

import android.os.SystemClock
import android.view.ViewGroup
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import com.hydrogen.launcher.MainActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/**
 * Phase 2 Task 12 lifecycle check: moving the real Activity through
 * CREATED -> RESUMED destroys and recreates the SurfaceView surface and its
 * dedicated render thread twenty times without leaving the renderer dead.
 */
class SurfaceLifecycleTest {
    @Test
    fun pauseAndResumeTwentyTimesKeepsRendering() {
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            fun view(): LauncherView {
                var found: LauncherView? = null
                scenario.onActivity { activity ->
                    found = activity.findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as LauncherView
                }
                return checkNotNull(found)
            }
            fun awaitFirstFrame() {
                val deadline = SystemClock.uptimeMillis() + 10_000
                while (!view().firstFrame && SystemClock.uptimeMillis() < deadline) SystemClock.sleep(20)
                assertTrue("first frame after surface creation", view().firstFrame)
            }
            fun roundTripProbe(iteration: Int) {
                val page = AtomicInteger(-1)
                val done = CountDownLatch(1)
                view().queueEvent {
                    page.set(NativeBridge.currentPage())
                    done.countDown()
                }
                assertTrue("render thread responds after cycle $iteration", done.await(5, TimeUnit.SECONDS))
                assertTrue("valid page after cycle $iteration", page.get() >= 0)
            }

            awaitFirstFrame()
            roundTripProbe(-1)
            repeat(20) { i ->
                scenario.moveToState(Lifecycle.State.CREATED)
                scenario.moveToState(Lifecycle.State.RESUMED)
                awaitFirstFrame()
                roundTripProbe(i)
            }
        }
    }

    @Test
    fun blockedAttachStillRunsCleanupInOrderAndExits() {
        val thread = RenderThread("HydrogenRenderTestThread")
        thread.start()
        try {
            val blocked = CountDownLatch(1)
            val release = CountDownLatch(1)
            val events = Collections.synchronizedList(mutableListOf<String>())
            val cleanupThread = AtomicReference<Thread>()
            thread.post {
                events += "attach-start"
                blocked.countDown()
                assertTrue(release.await(5, TimeUnit.SECONDS))
                events += "attach-end"
            }
            assertTrue("render task started", blocked.await(5, TimeUnit.SECONDS))
            val exited = thread.quit(100L) {
                cleanupThread.set(Thread.currentThread())
                events += "cleanup"
            }
            assertFalse("quit timed out while attach is blocked", exited)
            assertTrue("timed-out thread stays registered", thread.isAlive())
            release.countDown()
            assertTrue("queued cleanup runs and the thread exits", thread.awaitExit(5_000L))
            assertFalse(thread.isAlive())
            assertEquals(listOf("attach-start", "attach-end", "cleanup"), events.toList())
            assertTrue("cleanup runs off the caller thread", cleanupThread.get() !== Thread.currentThread())
            assertTrue(thread.quit(100L) {}) // already exited
        } finally {
            thread.quit(1_000L) {}
        }
    }

    @Test
    fun quitRunsCleanupOnTheRenderThreadBeforeExiting() {
        val thread = RenderThread("HydrogenRenderTestThread")
        thread.start()
        val caller = Thread.currentThread()
        val cleanupThread = AtomicReference<Thread>()
        assertTrue(thread.quit(5_000L) { cleanupThread.set(Thread.currentThread()) })
        assertFalse(thread.isAlive())
        assertTrue(cleanupThread.get() != null && cleanupThread.get() !== caller)
    }
}
