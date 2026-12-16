package com.hydrogen.launcher.render

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Build
import android.os.SystemClock
import android.util.Log
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.ViewGroup
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.MainActivity
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.atomic.AtomicInteger

internal object SurfaceProbeNative {
    init { System.loadLibrary("hydrogen") }
    external fun nativeProbeAll(surface: Surface, width: Int, height: Int): String
    external fun nativeLifecycleAttach(surface: Surface, width: Int, height: Int): Boolean
    external fun nativeLifecycleDetach()
    external fun nativeLifecycleState(): String
}

internal object SurfaceProbeTracker {
    val arrivals = AtomicInteger(0)
    val created = AtomicInteger(0)
    val destroyed = AtomicInteger(0)
    @Volatile var lastAttach = false
    @Volatile var armed = false
}

internal class ProbeSurfaceView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {
    init { holder.addCallback(this) }

    override fun surfaceCreated(holder: SurfaceHolder) {
        SurfaceProbeTracker.arrivals.incrementAndGet()
        if (!SurfaceProbeTracker.armed) return
        val frame = holder.surfaceFrame
        SurfaceProbeTracker.lastAttach =
            SurfaceProbeNative.nativeLifecycleAttach(holder.surface, frame.width(), frame.height())
        SurfaceProbeTracker.created.incrementAndGet()
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        if (!SurfaceProbeTracker.armed) return
        SurfaceProbeNative.nativeLifecycleDetach()
        SurfaceProbeTracker.destroyed.incrementAndGet()
    }
}

/**
 * Phase 0 Task 3 feasibility probe: proves that a Java Surface can become a
 * wgpu::Surface through ANativeWindow_fromSurface on this device, records both
 * candidate backends, and exercises 20 pause/resume style surface rebuilds.
 */
class SurfaceProbeTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val out = File(
        context.getExternalMediaDirs().firstOrNull() ?: context.getExternalFilesDir(null)!!,
        "wgpu-baseline",
    )

    private fun state(): String = SurfaceProbeNative.nativeLifecycleState()

    private fun waitUntil(what: String, timeoutMs: Long = 20000, condition: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + timeoutMs
        while (SystemClock.uptimeMillis() < deadline) {
            if (condition()) return
            Thread.sleep(20)
        }
        throw AssertionError("Timed out waiting for $what")
    }

    @Test
    fun surfaceProbeCoversBackendsAndTwentyLifecycleRebuilds() {
        out.mkdirs()
        val before = state()
        assertTrue("surfaceCreated must precede any Surface: $before", before.contains("attaches=0"))
        assertTrue("before surfaceCreated there is no active surface", before.contains("active=false"))

        // MainActivity is used only as an Activity shell. Its normal content is immediately
        // replaced with ProbeSurfaceView, whose SurfaceHolder callbacks drive the probe.
        val scenario = ActivityScenario.launch(MainActivity::class.java)
        var probeView: ProbeSurfaceView? = null
        try {
            scenario.onActivity { activity ->
                val view = ProbeSurfaceView(activity)
                probeView = view
                activity.setContentView(view)
            }
            val view = probeView ?: throw AssertionError("no probe view")
            waitUntil("first surface view") { SurfaceProbeTracker.arrivals.get() >= 1 }
            waitUntil("surface view layout") { view.width > 0 && view.height > 0 }
            var sizedView = view
            val useSmallLayout = view.width > 2048 || view.height > 2048
            if (useSmallLayout) {
                // wgpu Limits::downlevel_defaults() caps max_texture_dimension_2d at 2048.
                // A 3000x2120 tablet screen is larger than that, so use a 1280x720 probe view.
                val previousArrivals = SurfaceProbeTracker.arrivals.get()
                scenario.onActivity { activity ->
                    val smaller = ProbeSurfaceView(activity)
                    probeView = smaller
                    activity.setContentView(smaller, ViewGroup.LayoutParams(1280, 720))
                }
                waitUntil("smaller probe view") {
                    SurfaceProbeTracker.arrivals.get() >= previousArrivals + 1 &&
                        probeView?.width == 1280 && probeView?.height == 720
                }
                sizedView = probeView ?: throw AssertionError("no resized probe view")
            }
            val width = sizedView.width
            val height = sizedView.height

            val result = SurfaceProbeNative.nativeProbeAll(sizedView.holder.surface, width, height)
            Log.i("HydrogenRender", "SurfaceProbe result: $result")
            assertTrue("at least one backend must succeed:\n$result", result.contains("status=OK"))

            instrumentation.waitForIdleSync()
            SystemClock.sleep(300)
            val shot = instrumentation.uiAutomation.takeScreenshot()
            val location = IntArray(2)
            sizedView.getLocationOnScreen(location)
            val center = shot.getPixel(location[0] + width / 2, location[1] + height / 2)
            val screenshotFile = File(out, "surface-probe-screen.png")
            FileOutputStream(screenshotFile).use { shot.compress(Bitmap.CompressFormat.PNG, 100, it) }
            shot.recycle()
            val pureColor = Color.blue(center) > 150 && Color.red(center) < 150 && Color.green(center) < 150
            assertTrue("center pixel 0x%08x is not the expected blue clear".format(center), pureColor)

            // The lifecycle sequence starts only after the backend probe has recorded SELECTED.
            SurfaceProbeTracker.armed = true
            assertTrue(
                "initial lifecycle attach failed",
                SurfaceProbeNative.nativeLifecycleAttach(sizedView.holder.surface, width, height),
            )
            SurfaceProbeTracker.created.incrementAndGet()
            assertTrue("initial attach not recorded: ${state()}", state().contains("attaches=1"))

            var cycle = 0
            repeat(20) { index ->
                val previousCreated = SurfaceProbeTracker.created.get()
                scenario.recreate()
                scenario.onActivity { activity ->
                    val next = ProbeSurfaceView(activity)
                    probeView = next
                    if (useSmallLayout) {
                        activity.setContentView(next, ViewGroup.LayoutParams(1280, 720))
                    } else {
                        activity.setContentView(next)
                    }
                }
                waitUntil("recreate ${index + 1} surfaceCreated") {
                    SurfaceProbeTracker.created.get() >= previousCreated + 1
                }
                waitUntil("recreate ${index + 1} surfaceDestroyed") {
                    SurfaceProbeTracker.destroyed.get() >= index + 1
                }
                cycle++
            }
            assertTrue(
                "expected 21 created (1 + 20), got ${SurfaceProbeTracker.created.get()}",
                SurfaceProbeTracker.created.get() == 21,
            )
            assertTrue(
                "expected 20 destroyed, got ${SurfaceProbeTracker.destroyed.get()}",
                SurfaceProbeTracker.destroyed.get() == 20,
            )

            scenario.close()
            waitUntil("final surfaceDestroyed") { SurfaceProbeTracker.destroyed.get() >= 21 }
            val after = state()
            assertTrue("attaches must be 21: $after", after.contains("attaches=21"))
            assertTrue("detaches must be 21: $after", after.contains("detaches=21"))
            assertTrue("lifecycle must not fail: $after", after.contains("failures=0"))
            assertTrue("no surface may stay active: $after", after.contains("active=false"))

            val report = buildString {
                appendLine(
                    "device=${Build.MANUFACTURER} ${Build.MODEL} Android ${Build.VERSION.RELEASE} " +
                        "API ${Build.VERSION.SDK_INT} ${Build.SUPPORTED_ABIS.firstOrNull()}",
                )
                appendLine("surfaceSize=${width}x$height")
                appendLine("beforeSurfaceCreated=$before")
                appendLine("probe:")
                appendLine(result)
                appendLine("screenshotCenterPixel=0x%08x".format(center))
                appendLine("lifecycleCycles=$cycle")
                appendLine("lifecycleAfter=$after")
            }
            File(out, "surface-probe-result.txt").writeText(report)
        } finally {
            runCatching { scenario.close() }
        }
    }
}
