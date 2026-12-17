package com.hydrogen.launcher.render

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.os.SystemClock
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.DockSlot
import com.hydrogen.launcher.data.LauncherApps
import com.hydrogen.launcher.data.TileArt
import org.junit.Assert.fail
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.UUID
import kotlin.math.abs

class LibraryScrollTest {
    @Test
    fun nativeShowsNewAndRecycledRowsDuringNavigation() = LauncherDevice().use { launcher ->
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = File(context.cacheDir, "library-scroll-${UUID.randomUUID()}").apply { mkdirs() }
        try {
            // The renderer decodes tile artwork from these cache files on demand.
            fun art(name: String, color: Int): TileArt {
                val bitmap = Bitmap.createBitmap(16, 10, Bitmap.Config.ARGB_8888)
                bitmap.eraseColor(color)
                val png = ByteArrayOutputStream().also {
                    check(bitmap.compress(Bitmap.CompressFormat.PNG, 100, it))
                }.toByteArray()
                bitmap.recycle()
                val file = File(directory, "$name.tile")
                // No foreground layer: a zero length prefix followed by the background PNG.
                file.outputStream().use {
                    it.write(byteArrayOf(0, 0, 0, 0))
                    it.write(png)
                }
                return TileArt(file.path)
            }
            val first = art("first", Color.GREEN)
            val middle = art("middle", Color.CYAN)
            val last = art("last", Color.MAGENTA)
            val apps = List(240) { i ->
                val tile = when (i) {
                    in 0..59 -> first
                    in 60..167 -> middle
                    else -> last
                }
                AppItem("应用 $i", "test.$i", Intent(), tile)
            }
            val fixture = LauncherApps(apps, listOf(DockSlot.Library))
            fun press(code: Int) {
                launcher.press(code)
                SystemClock.sleep(50)
            }
            launcher.awaitCatalogue()
            launcher.showFixture(fixture)
            launcher.expectPage(NativePage.Home, "应用")
            press(KeyEvent.KEYCODE_DPAD_DOWN)
            expectTiles(launcher, Color.GREEN, 6000, "opening rows")
            repeat(40) { press(KeyEvent.KEYCODE_DPAD_DOWN) }
            expectTiles(launcher, Color.MAGENTA, 900, "new rows at the end of the library")
            repeat(17) { press(KeyEvent.KEYCODE_DPAD_UP) }
            expectTiles(launcher, Color.CYAN, 900, "recycled rows on the way back")
        } finally {
            directory.deleteRecursively()
        }
    }

    // Check drawn artwork. Focus and accessibility nodes can exist while a cell is transparent.
    private fun expectTiles(launcher: LauncherDevice, color: Int, timeout: Long, description: String) {
        val deadline = SystemClock.uptimeMillis() + timeout
        var bestCoverage = 0f
        do {
            val shot = launcher.screenshot()
            try {
                val sampleStride = (shot.width / 80).coerceAtLeast(1)
                var matches = 0
                var samples = 0
                for (y in shot.height / 4 until shot.height step sampleStride) {
                    for (x in 0 until shot.width step sampleStride) {
                        if (matchesColor(shot.getPixel(x, y), color)) matches++
                        samples++
                    }
                }
                bestCoverage = maxOf(bestCoverage, matches.toFloat() / samples)
                if (bestCoverage > .15f) return
            } finally {
                shot.recycle()
            }
            SystemClock.sleep(30)
        } while (SystemClock.uptimeMillis() < deadline)
        fail("$description should already be drawn (coverage $bestCoverage)")
    }

    // The emulator's compositor remaps colors as out = 77 + 0.698 * in, so a
    // saturated green reads near (77, 248, 77) and falls outside a +/-55 channel
    // tolerance. Compare hue and saturation so drawn artwork is still recognized.
    private fun matchesColor(pixel: Int, color: Int): Boolean {
        val actual = FloatArray(3).also { Color.colorToHSV(pixel, it) }
        val expected = FloatArray(3).also { Color.colorToHSV(color, it) }
        val delta = abs(actual[0] - expected[0])
        val hue = minOf(delta, 360f - delta)
        return actual[1] >= .45f && hue <= 20f
    }
}
