package com.hydrogen.launcher.render

import android.os.SystemClock
import android.view.ViewGroup
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import com.hydrogen.launcher.MainActivity
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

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
}
