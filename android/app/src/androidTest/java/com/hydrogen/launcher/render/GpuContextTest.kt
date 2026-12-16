package com.hydrogen.launcher.render

import android.content.Context
import android.os.SystemClock
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.MainActivity
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.concurrent.atomic.AtomicInteger

internal object GpuContextProbeTracker {
    val created = AtomicInteger(0)
}

internal class GpuContextSurfaceView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {
    init { holder.addCallback(this) }
    override fun surfaceCreated(holder: SurfaceHolder) {
        GpuContextProbeTracker.created.incrementAndGet()
    }
    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {}
    override fun surfaceDestroyed(holder: SurfaceHolder) {}
}

/**
 * Phase 1 Task 4: GpuContext creation/destruction (50 cycles), invalid sizes,
 * SurfaceConfiguration resize and retryable surface outcomes.
 */
class GpuContextTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val out = File(
        context.getExternalMediaDirs().firstOrNull() ?: context.getExternalFilesDir(null)!!,
        "additional_test_output",
    )

    private fun record(name: String, text: String) {
        out.mkdirs()
        File(out, name).writeText(text)
    }

    private fun waitUntil(what: String, timeoutMs: Long = 20000, condition: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + timeoutMs
        while (SystemClock.uptimeMillis() < deadline) {
            if (condition()) return
            Thread.sleep(20)
        }
        throw AssertionError("Timed out waiting for $what")
    }

    @Test
    fun offscreenContextsCreateDestroyFiftyTimes() {
        val result = GpuPhaseOneNative.nativeContextSelfTest()
        record("phase1-context-offscreen.txt", result)
        assertTrue(result, result.startsWith("RESULT=OK"))
    }

    @Test
    fun surfaceContextResizeAndLifecycle() {
        val scenario = ActivityScenario.launch(MainActivity::class.java)
        try {
            var surfaceView: GpuContextSurfaceView? = null
            scenario.onActivity { activity ->
                val view = GpuContextSurfaceView(activity)
                surfaceView = view
                activity.setContentView(view)
            }
            val sv = surfaceView ?: throw AssertionError("GpuContextSurfaceView missing")
            waitUntil("surface created") { GpuContextProbeTracker.created.get() >= 1 }
            waitUntil("surface sized") { sv.width > 0 && sv.height > 0 }

            val result = GpuPhaseOneNative.nativeContextLifecycle(sv.holder.surface, sv.width, sv.height)
            record("phase1-context-surface.txt", "surface=${sv.width}x${sv.height}\n$result")
            assertTrue(result, result.startsWith("RESULT=OK"))
        } finally {
            runCatching { scenario.close() }
        }
    }
}
