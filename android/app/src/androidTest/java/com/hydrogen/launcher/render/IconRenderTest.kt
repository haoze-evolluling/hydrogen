package com.hydrogen.launcher.render

import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Color
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.data.BlurMode
import org.junit.Assert.assertTrue
import org.junit.Test

/** Checks that the Lucide icon textures reach the quick panel, top bar and dock tiles. */
class IconRenderTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val width = 480
    private val height = 540
    private val density = 1f
    private val blur = BlurMode.Advanced.nativeId

    private fun text(): TextRasterizer {
        val config = Configuration(context.resources.configuration).apply {
            densityDpi = 160
            fontScale = 1.0f
        }
        return TextRasterizer(context.createConfigurationContext(config).resources)
    }

    private fun wallpaper(): Bitmap =
        Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLACK) }

    private fun pixels(x: Int, y: Int, w: Int, h: Int): ByteArray =
        GpuTestHarness.bytes(x, y, w, h)

    private fun brightest(x: Int, y: Int, w: Int, h: Int, minChannel: Boolean): Int {
        val bytes = pixels(x, y, w, h)
        var best = 0
        for (i in 0 until w * h) {
            val r = bytes[i * 4].toInt() and 255
            val g = bytes[i * 4 + 1].toInt() and 255
            val b = bytes[i * 4 + 2].toInt() and 255
            val value = if (minChannel) minOf(r, g, b) else maxOf(r, g, b)
            if (value > best) best = value
        }
        return best
    }

    @Test
    fun quickSettingsCardsDrawAllEightIcons() {
        val wallpaper = wallpaper()
        try {
            GpuTestHarness.withOffscreen(width, height, 33) {
                assertTrue(NativeBridge.surfaceCreated(wallpaper, 33))
                NativeBridge.settings(emptyArray(), 0, 0f)
                NativeBridge.page(NativePage.Panel.ordinal, 0, 2500)
                val text = text()
                assertTrue(NativeBridge.frame(text, width, height, density, blur, false, 2500) >= 0)
                assertTrue(NativeBridge.frame(text, width, height, density, blur, false, 2800) >= 0)
                val cards = NativeBridge.accessibilityNodes().filter { it.id in 100..107 }
                assertTrue("expected eight quick cards, got ${cards.size}", cards.size == 8)
                for (card in cards) {
                    val x = card.left + 12
                    val y = card.top + 3
                    val w = card.right - card.left - 24
                    val ink = brightest(x, y, w, 20, minChannel = true)
                    assertTrue("card ${card.label} icon missing (ink=$ink)", ink > 140)
                }
            }
        } finally {
            wallpaper.recycle()
        }
    }

    @Test
    fun topBarAndDockTilesDrawIcons() {
        val wallpaper = wallpaper()
        try {
            GpuTestHarness.withOffscreen(width, height, 33) {
                assertTrue(NativeBridge.surfaceCreated(wallpaper, 33))
                assertTrue(
                    NativeBridge.dock(
                        arrayOf(NativeTile(DockEntry.Library), NativeTile(DockEntry.Settings)),
                    ),
                )
                NativeBridge.page(NativePage.Home.ordinal, 0, 0)
                NativeBridge.reset(0)
                NativeBridge.clock(14, "下午", "2:12", "12月9日 星期三", "下午 2:12")
                val text = text()
                for (now in longArrayOf(0, 2000)) {
                    assertTrue(NativeBridge.frame(text, width, height, density, blur, false, now) >= 0)
                }
                val nodes = NativeBridge.accessibilityNodes().associateBy { it.id }
                val clock = nodes.getValue(2)
                val clockInk = brightest(
                    clock.left + 8,
                    clock.top,
                    (clock.right - clock.left).coerceAtMost(20) - 8,
                    clock.bottom - clock.top,
                    minChannel = false,
                )
                assertTrue("top bar clock icon missing (ink=$clockInk)", clockInk > 100)
                val settings = nodes.getValue(3)
                val settingsInk = brightest(
                    settings.left + 4,
                    settings.top + 4,
                    settings.right - settings.left - 8,
                    settings.bottom - settings.top - 8,
                    minChannel = true,
                )
                assertTrue("top bar settings icon missing (ink=$settingsInk)", settingsInk > 120)
                for (id in 5..6) {
                    val tile = nodes.getValue(id)
                    val w = (tile.right - tile.left) / 3
                    val h = (tile.bottom - tile.top) / 3
                    val x = (tile.left + tile.right - w) / 2
                    val y = (tile.top + tile.bottom - h) / 2
                    val ink = brightest(x, y, w, h, minChannel = true)
                    assertTrue("dock tile ${tile.label} icon missing (ink=$ink)", ink > 150)
                }
            }
        } finally {
            wallpaper.recycle()
        }
    }
}
