package com.hydrogen.launcher.render

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLExt
import android.opengl.GLES30
import android.os.Debug
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.BlurMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.util.Locale
import kotlin.math.ceil

/**
 * Freezes the GLES 3.0 reference frames and the same-device performance baseline
 * described by docs/wgpu-baseline.md. This test drives the existing EGL14
 * pbuffer harness only; it does not touch production code.
 */
class RenderBaselineTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val out = File(
        context.getExternalMediaDirs().firstOrNull() ?: context.getExternalFilesDir(null)!!,
        "wgpu-baseline",
    )

    init { out.mkdirs() }

    private val width = 480
    private val height = 270
    private val density = 1f
    private val sdk = 33

    @Test
    fun baselineFramesAreReproducible() {
        // One discarded pass absorbs status left by an earlier test in this process
        // (notably the Greeting fade state), so the recorded run starts from a
        // state that is itself reproducible.
        withPBuffer(width, height) { captureSequence(BlurMode.Approximate) }
        val first = captureFrameSet(writeDir = "frames")
        val second = captureFrameSet(writeDir = "frames-run2")
        val changed = first.keys.filter { first[it] != second[it] }
        if (changed.isNotEmpty()) {
            val detail = changed.take(3).joinToString("; ") { path ->
                val a = File(out, "frames/$path").readBytes()
                val b = File(out, "frames-run2/$path").readBytes()
                "$path ${diffSummary(a, b, width, height)}"
            }
            fail("same input must reproduce the same 42 frame hashes: $detail")
        }

        val lines = first.toSortedMap().map { (path, hash) -> "$hash  frames/$path" }
        File(out, "manifest.txt").writeText(lines.joinToString("\n", postfix = "\n"))
        File(out, "manifest-run2.txt").writeText(lines.joinToString("\n", postfix = "\n"))

        val hi = captureHiResSet()
        val hiLines = hi.toSortedMap().map { (path, hash) -> "$hash  $path" }
        File(out, "hires-manifest.txt").writeText(hiLines.joinToString("\n", postfix = "\n"))

        val tiers = captureGlassTierCoverage()
        File(out, "glass-tier-coverage.txt").writeText(tiers.joinToString("\n", postfix = "\n"))
    }

    /**
     * Measures the same metrics as the historical performance note, with the
     * off-screen EGL pbuffer harness used by this class:
     * - surfaceCreated initialization: 8 independent GLES3 contexts, first warm-up
     *   discarded, median of the remaining seven.
     * - frame callback: average GL-thread CPU (Debug.threadCpuTimeNanos), P95 wall
     *   time (System.nanoTime around NativeBridge.frame), share over 16.67 ms and
     *   number of submitted frames.
     */
    @Test
    fun performanceBaselineIsRecorded() {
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
        File(out, "performance.txt").writeText(lines.joinToString("\n", postfix = "\n"))
    }

    private fun captureFrameSet(writeDir: String): Map<String, String> {
        val result = sortedMapOf<String, String>()
        for (mode in listOf(BlurMode.Approximate, BlurMode.Normal, BlurMode.Advanced)) {
            withPBuffer(width, height) {
                val shots = captureSequence(mode)
                assertEquals(14, shots.size)
                for ((name, bytes) in shots) {
                    val path = "480x270/${mode.name.lowercase(Locale.ROOT)}/$name.rgba"
                    result[path] = sha256(bytes)
                    val file = File(out, "$writeDir/$path")
                    file.parentFile?.mkdirs()
                    file.writeBytes(bytes)
                }
            }
        }
        assertEquals(42, result.size)
        return result
    }

    private fun diffSummary(a: ByteArray, b: ByteArray, w: Int, h: Int): String {
        var pixels = 0
        var max = 0
        var sum = 0L
        var minX = w
        var minY = h
        var maxX = -1
        var maxY = -1
        for (i in a.indices step 4) {
            var d = 0
            for (c in 0..2) d = maxOf(d, kotlin.math.abs((a[i + c].toInt() and 255) - (b[i + c].toInt() and 255)))
            if (d > 0) {
                pixels++
                max = maxOf(max, d)
                sum += d
                val p = i / 4
                minX = minOf(minX, p % w); maxX = maxOf(maxX, p % w)
                minY = minOf(minY, p / w); maxY = maxOf(maxY, p / w)
            }
        }
        return "diffPixels=$pixels bbox=($minX,$minY)-($maxX,$maxY) max=$max sum=$sum"
    }

    private fun captureHiResSet(): Map<String, String> {
        val result = sortedMapOf<String, String>()
        val buffers = mutableMapOf<String, ByteArray>()
        withPBuffer(1280, 720) {
            val wallpaper = baselineWallpaper(1280, 720)
            try {
                assertTrue(NativeBridge.surfaceCreated(wallpaper, sdk))
                NativeBridge.ambient(75, false)
                NativeBridge.changedText(false)
                assertTrue(NativeBridge.dock(baselineDock()))
                assertTrue(NativeBridge.grid(libraryApps(60), false, true))
                assertTrue(NativeBridge.grid(libraryApps(24), true, true))
                NativeBridge.settings(BASELINE_SETTINGS, 0, 0f)
                NativeBridge.page(NativePage.Home.ordinal, 0, 0)
                NativeBridge.reset(0)
                NativeBridge.clock(14, "下午", "2:12", "12月9日 星期三", "下午 2:12")
                var now = 0L
                assertTrue(NativeBridge.frame(text(), 1280, 720, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                now += 2000
                assertTrue(NativeBridge.frame(text(), 1280, 720, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                buffers["frames/1280x720/home.rgba"] = readRgba(1280, 720)
                NativeBridge.page(NativePage.Panel.ordinal, -1, now)
                now += 1000
                assertTrue(NativeBridge.frame(text(), 1280, 720, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                buffers["frames/1280x720/settings-panel.rgba"] = readRgba(1280, 720)
                NativeBridge.page(NativePage.Library.ordinal, -1, now)
                now += 1000
                assertTrue(NativeBridge.frame(text(), 1280, 720, density, BlurMode.Advanced.nativeId, false, now) >= 0)
                buffers["frames/1280x720/library.rgba"] = readRgba(1280, 720)
            } finally {
                wallpaper.recycle()
            }
        }
        for ((path, bytes) in buffers) {
            result[path] = sha256(bytes)
            val file = File(out, path)
            file.parentFile?.mkdirs()
            file.writeBytes(bytes)
        }
        assertEquals(3, result.size)
        return result
    }

    /**
     * Re-runs the NativeRendererTest glass-tier rule at sdk 24/32/33 and writes
     * the equality matrix for docs/wgpu-baseline.md.
     */
    private fun captureGlassTierCoverage(): List<String> {
        val lines = mutableListOf<String>()
        val stripes = IntArray(width * height) {
            if ((it % width / 4 + it / width / 7) % 2 == 0) Color.WHITE else Color.BLACK
        }
        val wallpaper = Bitmap.createBitmap(stripes, width, height, Bitmap.Config.ARGB_8888)
        try {
            for (level in listOf(24, 32, 33)) {
                withPBuffer(width, height) {
                    assertTrue(NativeBridge.surfaceCreated(wallpaper, level))
                    NativeBridge.ambient(75, false)
                    assertTrue(NativeBridge.dock(Array(4) { NativeTile(DockEntry.Library) }))
                    NativeBridge.page(NativePage.Home.ordinal, 0, 0)
                    NativeBridge.reset(0)
                    NativeBridge.clock(14, "下午", "2:12", "12月9日 星期三", "下午 2:12")
                    val t = text()
                    assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, 0) >= 0)
                    assertTrue(NativeBridge.frame(t, width, height, density, BlurMode.Advanced.nativeId, false, 2000) >= 0)
                    fun sample(mode: BlurMode): String {
                        assertTrue(NativeBridge.frame(t, width, height, density, mode.nativeId, false, 2100) >= 0)
                        val bytes = readRgba(width, height)
                        return sha256(crop(bytes, width, 177, 198, 200, 5))
                    }
                    val approximate = sample(BlurMode.Approximate)
                    val normal = sample(BlurMode.Normal)
                    val advanced = sample(BlurMode.Advanced)
                    lines += "sdk=$level approximate==normal=${approximate == normal} normal==advanced=${normal == advanced} " +
                        "approximateHash=$approximate normalHash=$normal advancedHash=$advanced"
                    if (level < 31) assertEquals(approximate, normal) else assertNotEquals(approximate, normal)
                    if (level < 33) assertEquals(normal, advanced) else assertNotEquals(normal, advanced)
                }
            }
        } finally {
            wallpaper.recycle()
        }
        return lines
    }

    // ---- 480x270 scene script: 14 named shots per blur mode -----------------

    private fun captureSequence(mode: BlurMode): List<Pair<String, ByteArray>> {
        val wallpaper = baselineWallpaper(width, height)
        val shots = mutableListOf<Pair<String, ByteArray>>()
        try {
            assertTrue(NativeBridge.surfaceCreated(wallpaper, sdk))
            NativeBridge.ambient(75, false)
            NativeBridge.changedText(false)
            // Force the greeting (and other page-owned state) to its kitchen-fresh
            // default regardless of what the previous test left in the thread-local.
            NativeBridge.page(NativePage.Picker.ordinal, -1, 0)
            assertTrue(NativeBridge.frame(text(), width, height, density, mode.nativeId, false, 0) >= 0)
            NativeBridge.page(NativePage.Home.ordinal, 0, 0)
            NativeBridge.reset(0)
            assertTrue(NativeBridge.frame(text(), width, height, density, mode.nativeId, false, 0) >= 0)
            assertTrue(NativeBridge.dock(baselineDock()))
            assertTrue(NativeBridge.grid(libraryApps(60), false, true))
            assertTrue(NativeBridge.grid(libraryApps(24), true, true))
            NativeBridge.settings(BASELINE_SETTINGS, 0, 0f)
            NativeBridge.page(NativePage.Home.ordinal, 0, 0)
            NativeBridge.reset(0)
            NativeBridge.clock(14, "下午", "2:12", "12月9日 星期三", "下午 2:12")

            var now = 0L
            fun render(at: Long) {
                assertTrue("frame at $at", NativeBridge.frame(text(), width, height, density, mode.nativeId, false, at) >= 0)
            }
            fun advance(ms: Long) {
                now += ms
                render(now)
            }
            fun shot(name: String) {
                shots += name to readRgba(width, height)
            }

            render(0)
            advance(2000); shot("01-home-default")

            NativeBridge.key(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.ACTION_DOWN, now)
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.ACTION_UP, now)
            advance(1000); shot("02-home-focus")

            NativeBridge.key(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.ACTION_DOWN, now)
            advance(120); shot("03-home-pressed")
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.ACTION_UP, now)
            advance(16)
            advance(1000); shot("04-settings-panel")
            assertEquals(NativePage.Panel.ordinal, NativeBridge.currentPage())

            NativeOptions("基线选项面板", baselineOptionRows(), false, false, null, 1).upload(0)
            NativeBridge.page(NativePage.Options.ordinal, 0, now)
            advance(32); shot("05-settings-to-options-transition")
            advance(1000); shot("06-options-panel")
            assertEquals(NativePage.Options.ordinal, NativeBridge.currentPage())

            NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_DOWN, now)
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_UP, now)
            advance(160); shot("07-options-scroll")

            NativeBridge.page(NativePage.Picker.ordinal, -1, now)
            advance(1000); shot("08-picker")
            assertEquals(NativePage.Picker.ordinal, NativeBridge.currentPage())
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_DOWN, now)
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_UP, now)
            advance(160); shot("09-picker-scroll")

            NativeBridge.changedText(true)
            NativeBridge.page(NativePage.Home.ordinal, 0, now)
            NativeBridge.reset(now)
            advance(1000); shot("10-rtl-home")

            NativeBridge.page(NativePage.Library.ordinal, -1, now)
            advance(1000); shot("11-rtl-library")
            NativeOptions("基线选项面板", baselineOptionRows(), false, false, null, 1).upload(0)
            NativeBridge.page(NativePage.Options.ordinal, 0, now)
            advance(1000); shot("12-rtl-options")

            NativeBridge.changedText(false)
            NativeBridge.page(NativePage.Home.ordinal, 0, now)
            NativeBridge.reset(now)
            advance(1000)

            NativeBridge.page(NativePage.Library.ordinal, -1, now)
            advance(220); shot("13-library-open-transition")
            advance(1000)
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_DOWN, now)
            NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_UP, now)
            advance(80); shot("14-library-scroll")

            assertEquals(GLES30.GL_NO_ERROR, GLES30.glGetError())
        } finally {
            wallpaper.recycle()
        }
        return shots
    }

    // ---- performance --------------------------------------------------------

    private class Sample(val count: Int, val meanCpuMs: Double, val p95Ms: Double, val overPct: Double)

    private fun measureSurfaceCreated(): List<Double> {
        val wallpaper = baselineWallpaper(width, height)
        val times = mutableListOf<Double>()
        try {
            repeat(8) {
                withPBuffer(width, height) {
                    val start = System.nanoTime()
                    val ok = NativeBridge.surfaceCreated(wallpaper, sdk)
                    val elapsed = System.nanoTime() - start
                    assertTrue(ok)
                    times += elapsed / 1_000_000.0
                }
            }
        } finally {
            wallpaper.recycle()
        }
        return times
    }

    private fun measureScrollScene(): Sample {
        val wallpaper = baselineWallpaper(width, height)
        val samples = mutableListOf<Pair<Long, Long>>() // cpu ns, wall ns
        try {
            withPBuffer(width, height) {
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
            withPBuffer(width, height) {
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

    // ---- shared fixtures ---------------------------------------------------

    private fun text(): TextRasterizer = TextRasterizer(context.resources)

    private fun baselineDock(): Array<NativeTile> = arrayOf(
        NativeTile(DockEntry.Library),
        NativeTile(DockEntry.Settings),
        appTile("时钟"),
        appTile("相册"),
    )

    private fun appTile(label: String): NativeTile = NativeTile(
        DockEntry.AppEntry(AppItem(label, "test.$label", Intent(), null)),
    )

    private fun libraryApps(count: Int): Array<NativeTile> = Array(count) { i ->
        appTile("应用 $i")
    }

    private fun baselineOptionRows(): List<NativeOption> = List(12) { i ->
        NativeOption("选项 ${i + 1}", if (i % 3 == 0) "" else "说明 ${i + 1}", true)
    }

    private val BASELINE_SETTINGS = arrayOf(
        "0.2.0", "已启用", "Android 设置", "重新扫描应用", "已是最新",
        "高级模糊效果", "已是最新版本 · v0.2.0", "", "", "",
        "", "",
    )

    /** Deterministic 480x270/1280x720 opaque wallpaper: hue sweep plus checker luminance. */
    private fun baselineWallpaper(w: Int, h: Int): Bitmap {
        val pixels = IntArray(w * h)
        for (y in 0 until h) {
            for (x in 0 until w) {
                val hue = ((x * 360f / w) + (y * 120f / h)) % 360f
                val value = if ((x / 24 + y / 24) % 2 == 0) 0.92f else 0.62f
                pixels[y * w + x] = Color.HSVToColor(floatArrayOf(hue, 0.72f, value))
            }
        }
        return Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888)
    }

    private fun sha256(bytes: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    private fun crop(bytes: ByteArray, w: Int, x: Int, y: Int, cw: Int, ch: Int): ByteArray {
        val out = ByteArray(cw * ch * 4)
        for (row in 0 until ch) {
            System.arraycopy(bytes, ((y + row) * w + x) * 4, out, row * cw * 4, cw * 4)
        }
        return out
    }

    /** glReadPixels returns bottom-up; normalize to top-down RGBA8888 rows. */
    private fun readRgba(w: Int, h: Int): ByteArray {
        GLES30.glPixelStorei(GLES30.GL_PACK_ALIGNMENT, 1)
        val buffer = ByteBuffer.allocateDirect(w * h * 4)
        GLES30.glReadPixels(0, 0, w, h, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, buffer)
        assertEquals("glReadPixels", GLES30.GL_NO_ERROR, GLES30.glGetError())
        val bottomUp = ByteArray(w * h * 4)
        buffer.rewind()
        buffer.get(bottomUp)
        val topDown = ByteArray(w * h * 4)
        for (y in 0 until h) {
            System.arraycopy(bottomUp, (h - 1 - y) * w * 4, topDown, y * w * 4, w * 4)
        }
        return topDown
    }

    private fun <T> withPBuffer(w: Int, h: Int, block: () -> T): T {
        val display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
        check(EGL14.eglInitialize(display, null, 0, null, 0))
        val configs = arrayOfNulls<EGLConfig>(1)
        val count = IntArray(1)
        val attributes = intArrayOf(
            EGL14.EGL_RENDERABLE_TYPE, EGLExt.EGL_OPENGL_ES3_BIT_KHR,
            EGL14.EGL_SURFACE_TYPE, EGL14.EGL_PBUFFER_BIT,
            EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8,
            EGL14.EGL_NONE,
        )
        try {
            check(EGL14.eglChooseConfig(display, attributes, 0, configs, 0, 1, count, 0))
            assertTrue("GLES 3 pbuffer unavailable", count[0] > 0)
            val context = EGL14.eglCreateContext(
                display, configs[0], EGL14.EGL_NO_CONTEXT,
                intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 3, EGL14.EGL_NONE), 0,
            )
            val surface = EGL14.eglCreatePbufferSurface(
                display, configs[0], intArrayOf(EGL14.EGL_WIDTH, w, EGL14.EGL_HEIGHT, h, EGL14.EGL_NONE), 0,
            )
            try {
                check(EGL14.eglMakeCurrent(display, surface, surface, context))
                return block()
            } finally {
                EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
                EGL14.eglDestroySurface(display, surface)
                EGL14.eglDestroyContext(display, context)
            }
        } finally {
            EGL14.eglTerminate(display)
        }
    }
}
