package com.hydrogen.launcher.render

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Debug
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.BlurMode
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.Locale
import kotlin.math.ceil

/**
 * Task 17: re-runs the Task 1 performance measurements against the wgpu
 * off-screen harness with the same scene scripts and thresholds.
 *
 * The wgpu analogue of a fresh EGL context is a fresh `createOffscreen`
 * GpuContext. As in Task 1 the context setup is outside the timer: the timed
 * call is `NativeBridge.surfaceCreated(wallpaper, 33)`.
 */
class WgpuAcceptanceTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val out = File("/sdcard/Download/wgpu-baseline")
    private val width = 480
    private val height = 270
    private val density = 1f
    private val sdk = 33

    private class Sample(val count: Int, val meanCpuMs: Double, val p95Ms: Double, val overPct: Double)

    private fun text(): TextRasterizer = TextRasterizer(context.resources)
    private fun appTile(label: String) = NativeTile(DockEntry.AppEntry(AppItem(label, "test.$label", Intent(), null)))
    private fun baselineDock(): Array<NativeTile> = arrayOf(
        NativeTile(DockEntry.Library), NativeTile(DockEntry.Settings), appTile("时钟"), appTile("相册"),
    )
    private fun libraryApps(count: Int): Array<NativeTile> = Array(count) { i -> appTile("应用 $i") }

    private fun baselineWallpaper(w: Int, h: Int): Bitmap {
        val pixels = IntArray(w * h)
        for (y in 0 until h) for (x in 0 until w) {
            val hue = ((x * 360f / w) + (y * 120f / h)) % 360f
            val value = if ((x / 24 + y / 24) % 2 == 0) 0.92f else 0.62f
            pixels[y * w + x] = Color.HSVToColor(floatArrayOf(hue, 0.72f, value))
        }
        return Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888)
    }

    private fun measureSurfaceCreated(): List<Double> {
        val wallpaper = baselineWallpaper(width, height)
        val times = mutableListOf<Double>()
        try {
            repeat(8) {
                assertTrue(NativeBridge.createOffscreen(width, height, sdk))
                val start = System.nanoTime()
                val ok = NativeBridge.surfaceCreated(wallpaper, sdk)
                val elapsed = System.nanoTime() - start
                assertTrue(ok)
                times += elapsed / 1_000_000.0
                NativeBridge.surfaceDestroyed()
            }
        } finally {
            wallpaper.recycle()
        }
        return times
    }

    private fun measureScrollScene(): Sample {
        val wallpaper = baselineWallpaper(width, height)
        val samples = mutableListOf<Pair<Long, Long>>()
        try {
            assertTrue(NativeBridge.createOffscreen(width, height, sdk))
            try {
                assertTrue(NativeBridge.surfaceCreated(wallpaper, sdk))
                NativeBridge.ambient(75, false)
                NativeBridge.changedText(false)
                assertTrue(NativeBridge.dock(baselineDock()))
                assertTrue(NativeBridge.grid(libraryApps(240), false, true))
                NativeBridge.page(NativePage.Library.ordinal, -1, 0)
                val t = text()
                var now = 0L
                assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                now += 2000
                assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                fun timedFrame() {
                    val cpu0 = Debug.threadCpuTimeNanos()
                    val wall0 = System.nanoTime()
                    assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                    samples += (Debug.threadCpuTimeNanos() - cpu0) to (System.nanoTime() - wall0)
                }
                fun press(code: Int) {
                    NativeBridge.key(code, KeyEvent.ACTION_DOWN, now)
                    NativeBridge.key(code, KeyEvent.ACTION_UP, now)
                }
                repeat(40) { press(KeyEvent.KEYCODE_DPAD_DOWN); now += 16; timedFrame() }
                repeat(17) { press(KeyEvent.KEYCODE_DPAD_UP); now += 16; timedFrame() }
            } finally {
                NativeBridge.surfaceDestroyed()
            }
        } finally {
            wallpaper.recycle()
        }
        return summarize(samples)
    }

    private fun measurePanelScene(): Sample {
        val wallpaper = baselineWallpaper(width, height)
        val samples = mutableListOf<Pair<Long, Long>>()
        try {
            assertTrue(NativeBridge.createOffscreen(width, height, sdk))
            try {
                assertTrue(NativeBridge.surfaceCreated(wallpaper, sdk))
                NativeBridge.ambient(75, false)
                NativeBridge.changedText(false)
                assertTrue(NativeBridge.dock(baselineDock()))
                NativeBridge.page(NativePage.Home.ordinal, 0, 0)
                NativeBridge.reset(0)
                NativeBridge.clock(14, "下午", "2:12", "12月9日 星期三", "下午 2:12")
                val t = text()
                var now = 0L
                assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                now += 2000
                assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                fun timedFrame() {
                    val cpu0 = Debug.threadCpuTimeNanos()
                    val wall0 = System.nanoTime()
                    assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                    samples += (Debug.threadCpuTimeNanos() - cpu0) to (System.nanoTime() - wall0)
                }
                repeat(3) {
                    NativeBridge.page(NativePage.Panel.ordinal, -1, now)
                    repeat(15) { now += 16; timedFrame() }
                    NativeBridge.page(NativePage.Home.ordinal, 0, now)
                    repeat(15) { now += 16; timedFrame() }
                }
            } finally {
                NativeBridge.surfaceDestroyed()
            }
        } finally {
            wallpaper.recycle()
        }
        return summarize(samples)
    }

    private fun summarize(samples: List<Pair<Long, Long>>): Sample {
        val cpu = samples.map { it.first / 1_000_000.0 }.sorted()
        val wall = samples.map { it.second / 1_000_000.0 }.sorted()
        val n = samples.size
        val p95 = wall[(ceil(n * 0.95).toInt() - 1).coerceAtLeast(0)]
        val over = wall.count { it > 16.67 } * 100.0 / n
        return Sample(n, cpu.average(), p95, over)
    }

    private fun median(values: List<Double>): Double = values.sorted()[values.size / 2]

    @Test
    fun wgpuPerformanceIsComparedWithTaskOneBaseline() {
        val rounds = List(3) { Triple(measureSurfaceCreated(), measureScrollScene(), measurePanelScene()) }
        val lines = buildList {
            add("device=MuMu Android 12 API 32 x86_64")
            add("rounds=3")
            for ((i, round) in rounds.withIndex()) {
                val (init, scroll, panel) = round
                add("round$i.init.samplesMs=${init.joinToString(",") { "%.3f".format(Locale.ROOT, it) }}")
                add("round$i.init.warmupMs=${"%.3f".format(Locale.ROOT, init.first())}")
                add("round$i.init.medianMs=${"%.3f".format(Locale.ROOT, median(init.drop(1)))}")
                add("round$i.scroll.frames=${scroll.count}")
                add("round$i.scroll.meanCpuMs=${"%.3f".format(Locale.ROOT, scroll.meanCpuMs)}")
                add("round$i.scroll.p95Ms=${"%.3f".format(Locale.ROOT, scroll.p95Ms)}")
                add("round$i.scroll.over16.67Pct=${"%.2f".format(Locale.ROOT, scroll.overPct)}")
                add("round$i.panel.frames=${panel.count}")
                add("round$i.panel.meanCpuMs=${"%.3f".format(Locale.ROOT, panel.meanCpuMs)}")
                add("round$i.panel.p95Ms=${"%.3f".format(Locale.ROOT, panel.p95Ms)}")
                add("round$i.panel.over16.67Pct=${"%.2f".format(Locale.ROOT, panel.overPct)}")
            }
            add("summary.init.medianMs=${"%.3f".format(Locale.ROOT, median(rounds.map { median(it.first.drop(1)) }))}")
            add("summary.scroll.meanCpuMs=${"%.3f".format(Locale.ROOT, median(rounds.map { it.second.meanCpuMs }))}")
            add("summary.scroll.p95Ms=${"%.3f".format(Locale.ROOT, median(rounds.map { it.second.p95Ms }))}")
            add("summary.scroll.over16.67Pct=${"%.2f".format(Locale.ROOT, median(rounds.map { it.second.overPct }))}")
            add("summary.panel.meanCpuMs=${"%.3f".format(Locale.ROOT, median(rounds.map { it.third.meanCpuMs }))}")
            add("summary.panel.p95Ms=${"%.3f".format(Locale.ROOT, median(rounds.map { it.third.p95Ms }))}")
            add("summary.panel.over16.67Pct=${"%.2f".format(Locale.ROOT, median(rounds.map { it.third.overPct }))}")
            add("summary.frames=scroll:${rounds.first().second.count},panel:${rounds.first().third.count}")
        }
        out.mkdirs()
        File(out, "wgpu-performance.txt").writeText(lines.joinToString("\n", postfix = "\n"))
    }
}
