package com.hydrogen.launcher.render

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.BlurMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.security.MessageDigest
import kotlin.math.abs

/**
 * Phase 2 parity check: the production wgpu path driven through the off-screen
 * harness must reproduce the Phase 0 GLES reference frames within the agreed
 * threshold (mean abs diff <= 1/255, max channel diff <= 3/255).
 *
 * The manifest hashes were regenerated after the Lucide icon migration and
 * the focus ring restyle (2026-12-17), and again after the visual parameters
 * (glass blur/lens, tile and panel shadows, glass rims, stroke feathering and
 * the top bar focus ring width) were unified to design units (2026-12-17),
 * which changed the frames containing dock tiles, panels, focus rings or
 * shadows; the remaining frames keep their previous hashes.
 */
class WgpuPhaseTwoParityTest {
    internal var sdk: Int = 33
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val width = 480
    private val height = 270
    private val density = 1f
    private val out = File("/sdcard/Download/wgpu-baseline")
    private val baselineRoot: File = File(out, "frames")
    private val expectedHashes: Map<String, String> by lazy {
        InstrumentationRegistry.getInstrumentation().context.assets.open("wgpu-baseline-manifest.txt")
            .bufferedReader().useLines { lines ->
                lines.filter { it.isNotBlank() }.associate { line ->
                    val (hash, path) = line.split("  ", limit = 2)
                    path.removePrefix("frames/") to hash
                }
            }
    }

    private fun text(): TextRasterizer = TextRasterizer(context.resources)

    private fun appTile(label: String) = NativeTile(DockEntry.AppEntry(AppItem(label, "test.$label", Intent(), null)))
    private fun baselineDock(): Array<NativeTile> = arrayOf(
        NativeTile(DockEntry.Library), NativeTile(DockEntry.Settings), appTile("时钟"), appTile("相册"),
    )
    private fun libraryApps(count: Int): Array<NativeTile> = Array(count) { i -> appTile("应用 $i") }
    private fun baselineOptionRows(): List<NativeOption> = List(12) { i ->
        NativeOption("选项 ${i + 1}", if (i % 3 == 0) "" else "说明 ${i + 1}", true)
    }
    private val BASELINE_SETTINGS = arrayOf(
        "0.2.0", "已启用", "Android 设置", "重新扫描应用", "已是最新",
        "高级模糊效果", "已是最新版本 · v0.2.0", "", "", "", "", "",
    )

    private fun baselineWallpaper(w: Int, h: Int): Bitmap {
        val pixels = IntArray(w * h)
        for (y in 0 until h) for (x in 0 until w) {
            val hue = ((x * 360f / w) + (y * 120f / h)) % 360f
            val value = if ((x / 24 + y / 24) % 2 == 0) 0.92f else 0.62f
            pixels[y * w + x] = Color.HSVToColor(floatArrayOf(hue, 0.72f, value))
        }
        return Bitmap.createBitmap(pixels, w, h, Bitmap.Config.ARGB_8888)
    }

    private fun readRgba(): ByteArray =
        checkNotNull(NativeBridge.readPixels(0, 0, width, height)) { "readPixels returned null" }

    private fun capture(mode: BlurMode, name: String, bytes: ByteArray) {
        val file = File(out, "phase2-frames/${mode.name.lowercase()}/$name.rgba")
        file.parentFile?.mkdirs()
        file.writeBytes(bytes)
    }

    private fun captureSequence(mode: BlurMode): List<Pair<String, ByteArray>> {
        val wallpaper = baselineWallpaper(width, height)
        val shots = mutableListOf<Pair<String, ByteArray>>()
        try {
            assertTrue(NativeBridge.createOffscreen(width, height, sdk))
            assertTrue(NativeBridge.surfaceCreated(wallpaper, sdk))
            NativeBridge.ambient(75, false)
            NativeBridge.changedText(false)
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
            fun advance(ms: Long) { now += ms; render(now) }
            fun shot(name: String) { shots += name to readRgba() }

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
        } finally {
            wallpaper.recycle()
        }
        return shots
    }

    private fun referenceMode(mode: BlurMode): BlurMode = when {
        sdk < 31 -> BlurMode.Approximate
        sdk < 33 && mode == BlurMode.Advanced -> BlurMode.Normal
        else -> mode
    }

    private fun compare(mode: BlurMode, name: String, bytes: ByteArray) {
        val relative = "480x270/${referenceMode(mode).name.lowercase()}/$name.rgba"
        compareBytes(relative, bytes)
    }

    private fun compareBytes(relative: String, bytes: ByteArray) {
        val referenceFile = File(baselineRoot, relative)
        if (!referenceFile.exists()) {
            // Raw reference frames are not committed; the manifest is. A matching
            // SHA-256 is exact byte parity (the threshold case is subsumed).
            val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
                .joinToString("") { "%02x".format(it) }
            assertEquals("$relative sha256", expectedHashes[relative], digest)
            return
        }
        val reference = referenceFile.readBytes()
        assertEquals("size $relative", reference.size, bytes.size)
        var total = 0L
        var max = 0
        var differing = 0
        for (i in bytes.indices) {
            val d = abs((bytes[i].toInt() and 255) - (reference[i].toInt() and 255))
            total += d
            if (d > max) max = d
            if (d != 0) differing++
        }
        val mean = total.toDouble() / bytes.size
        val line = "$relative meanAbsDiff=$mean maxChannelDiff=$max differing=$differing"
        println(line)
        assertTrue("mean abs diff $line", mean <= 1.0)
        assertTrue("max channel diff $line", max <= 3)
    }

    @Test
    fun hiResFramesMatchReference() {
        // RenderBaselineTest captures the hi-res set after the 480x270 run;
        // replay it first so the greeting state matches exactly.
        referenceFramesMatchWithinThreshold()
        val w = 1280
        val h = 720
        val wallpaper = baselineWallpaper(w, h)
        try {
            assertTrue(NativeBridge.createOffscreen(w, h, sdk))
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
            assertTrue(NativeBridge.frame(text(), w, h, density, BlurMode.Advanced.nativeId, false, now) >= 0)
            now += 2000
            assertTrue(NativeBridge.frame(text(), w, h, density, BlurMode.Advanced.nativeId, false, now) >= 0)
            compareBytes("1280x720/home.rgba", checkNotNull(NativeBridge.readPixels(0, 0, w, h)))
            NativeBridge.page(NativePage.Panel.ordinal, -1, now)
            now += 1000
            assertTrue(NativeBridge.frame(text(), w, h, density, BlurMode.Advanced.nativeId, false, now) >= 0)
            compareBytes("1280x720/settings-panel.rgba", checkNotNull(NativeBridge.readPixels(0, 0, w, h)))
            NativeBridge.page(NativePage.Library.ordinal, -1, now)
            now += 1000
            assertTrue(NativeBridge.frame(text(), w, h, density, BlurMode.Advanced.nativeId, false, now) >= 0)
            compareBytes("1280x720/library.rgba", checkNotNull(NativeBridge.readPixels(0, 0, w, h)))
        } finally {
            wallpaper.recycle()
            NativeBridge.surfaceDestroyed()
        }
    }

    @Test
    fun referenceFramesMatchWithinThreshold() {
        NativeBridge.resetSceneState()
        // Same warmup as RenderBaselineTest: one discarded approximate pass
        // absorbs the greeting state before the recorded sequences.
        captureSequence(BlurMode.Approximate)
        for (mode in listOf(BlurMode.Approximate, BlurMode.Normal, BlurMode.Advanced)) {
            val shots = captureSequence(mode)
            assertEquals(14, shots.size)
            for ((name, bytes) in shots) {
                capture(mode, name, bytes)
                compare(mode, name, bytes)
            }
        }
        NativeBridge.surfaceDestroyed()
    }
}
