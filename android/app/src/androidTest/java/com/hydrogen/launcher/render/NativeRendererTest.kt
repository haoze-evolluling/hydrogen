package com.hydrogen.launcher.render

import android.graphics.Bitmap
import android.graphics.Color
import android.content.Intent
import android.content.res.Configuration
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.BlurMode
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLExt
import android.opengl.GLES30
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.nio.ByteBuffer

class NativeRendererTest {
    private val width = 480
    private val height = 270
    private val blur = BlurMode.Advanced.nativeId

    @Test
    fun recreatingContextsRendersWithSupportedGlassTiers() {
        val stripes = IntArray(width * height) {
            if ((it % width / 4 + it / width / 7) % 2 == 0) Color.WHITE else Color.BLACK
        }
        val wallpaper = Bitmap.createBitmap(stripes, width, height, Bitmap.Config.ARGB_8888)
        try {
            for (sdk in listOf(24, 32, 33)) {
                withRenderer(wallpaper, sdk) { text ->
                    assertEquals(NativePage.Home.ordinal, NativeBridge.currentPage())
                    assertTrue(NativeBridge.accessibilityNodes().any { it.editable && it.selected })
                    fun glass(mode: BlurMode): List<Int> {
                        assertTrue(NativeBridge.frame(text, width, height, 1f, mode.nativeId, false, 2100) >= 0)
                        return pixels(177, 198, 200, 5)
                    }
                    val approximate = glass(BlurMode.Approximate)
                    val normal = glass(BlurMode.Normal)
                    val advanced = glass(BlurMode.Advanced)
                    if (sdk < 31) assertEquals(approximate, normal) else assertNotEquals(approximate, normal)
                    if (sdk < 33) assertEquals(normal, advanced) else assertNotEquals(normal, advanced)
                    assertTrue("Approximate blur softens the stripe edges", (approximate.max() - approximate.min()) < 90)
                }
            }
        } finally {
            wallpaper.recycle()
        }
    }

    @Test
    fun settingsAndNestedSettingsHideTheDesktopAndRestoreItOnBack() {
        val wallpaper = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLACK) }
        // The settings sheet spans 342dp; a taller viewport keeps it clear of the top bar and dock probes.
        val testHeight = 540
        try {
            withRenderer(wallpaper, h = testHeight) { text ->
                fun frame(now: Long) {
                    assertTrue(NativeBridge.frame(text, width, testHeight, 1f, blur, true, now) >= 0)
                }
                fun topBarHasInk() = pixels(344, 8, 130, 23, testHeight).any { it > 145 }
                fun dockHasInk() = pixels(85, testHeight - 109, 300, 38, testHeight).any { it > 145 }
                fun openOptions(depth: Int, title: String, now: Long) {
                    NativeOptions(title, listOf(NativeOption("选项", "", true)), false, false, null, depth).upload(0)
                    NativeBridge.page(NativePage.Options.ordinal, 0, now)
                    frame(now)
                    frame(now + 300)
                }
                NativeBridge.settings(emptyArray(), 0, 0f)
                frame(2400)
                assertTrue(topBarHasInk() && dockHasInk())
                NativeBridge.page(NativePage.Panel.ordinal, 0, 2500)
                frame(2500)
                frame(2800)
                assertTrue("The settings root should hide the desktop top bar", !topBarHasInk())
                openOptions(1, "二级设置", 2900)
                assertTrue(!topBarHasInk() && !dockHasInk())
                openOptions(2, "三级设置", 3300)
                assertTrue(!topBarHasInk() && !dockHasInk())
                openOptions(1, "二级设置", 3700)
                NativeBridge.page(NativePage.Panel.ordinal, 0, 4100)
                frame(4100)
                frame(4400)
                assertTrue(!topBarHasInk())
                NativeBridge.page(NativePage.Home.ordinal, 0, 4500)
                frame(4500)
                frame(4800)
                assertTrue(topBarHasInk() && dockHasInk())
            }
        } finally {
            wallpaper.recycle()
        }
    }

    private fun pixels(x: Int, y: Int, w: Int, h: Int, viewHeight: Int = height): List<Int> {
        val data = ByteBuffer.allocateDirect(w * h * 4)
        GLES30.glReadPixels(x, viewHeight - y - h, w, h, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, data)
        return List(w * h) { data.get(it * 4).toInt() and 255 }
    }

    @Test
    fun remoteRemembersBothRowsAndDistinguishesTapHoldAndWake() {
        val wallpaper = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888)
        try {
            withRenderer(wallpaper) { text ->
                var now = 3000L
                fun key(code: Int, action: Int = KeyEvent.ACTION_DOWN) = NativeBridge.key(code, action, now)
                fun center(held: Long): Int {
                    key(KeyEvent.KEYCODE_DPAD_CENTER)
                    now += held
                    return key(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.ACTION_UP) and 255
                }
                fun frame() = NativeBridge.frame(text, width, height, 1f, blur, false, now)
                val greeting = NativeBridge.accessibilityNodes().first().label
                for (page in listOf(NativePage.Library, NativePage.Picker)) {
                    now += 40000
                    frame()
                    assertNotEquals(greeting, NativeBridge.accessibilityNodes().first().label)
                    NativeBridge.page(page.ordinal, -1, now)
                    frame()
                    NativeBridge.page(NativePage.Home.ordinal, -1, now)
                    frame()
                    assertEquals(greeting, NativeBridge.accessibilityNodes().first().label)
                }
                val first = NativeBridge.accessibilityNodes().single { it.editable && it.selected }
                assertEquals("应用", first.label)
                assertEquals(HomeAction.Edit.ordinal,
                    NativeBridge.click((first.left + first.right) / 2f, (first.top + first.bottom) / 2f, true, now) and 255)
                NativeBridge.page(NativePage.Home.ordinal, 0, now)
                key(KeyEvent.KEYCODE_DPAD_RIGHT)
                key(KeyEvent.KEYCODE_DPAD_RIGHT)
                key(KeyEvent.KEYCODE_DPAD_UP)
                key(KeyEvent.KEYCODE_DPAD_LEFT)
                assertEquals(2, key(KeyEvent.KEYCODE_DPAD_DOWN) ushr 8)
                assertEquals(HomeAction.Activate.ordinal, center(549))
                NativeBridge.page(NativePage.Home.ordinal, 2, now)
                assertEquals(HomeAction.Edit.ordinal, center(550))
                NativeBridge.page(NativePage.Panel.ordinal, -1, now)
                now += 80000
                assertEquals(0, frame() ushr 24)
                NativeBridge.page(NativePage.Home.ordinal, -1, now)
                key(KeyEvent.KEYCODE_DPAD_UP)
                assertEquals(0, center(50)) // remembered clock, not settings
                assertEquals(1, frame() ushr 24)
                assertEquals(0, center(600)) // the unlock press cannot open anything on release
                now += 74999
                assertEquals(0, frame() ushr 24)
                now++
                assertEquals(1, frame() ushr 24)
                NativeBridge.reset(now)
                assertEquals(2, (frame() ushr 8) and 0xffff)
                NativeBridge.dock(emptyArray())
                assertEquals(0, center(600))
                NativeBridge.dock(arrayOf(NativeTile(DockEntry.Library)))
                assertEquals(HomeAction.Library.ordinal, key(KeyEvent.KEYCODE_DPAD_DOWN) and 255)
            }
        } finally {
            wallpaper.recycle()
        }
    }

    @Test
    fun swappingSameSizeWallpapersRefreshesTheGlassAndTheDarkClockHidesThePhoto() {
        val red = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.RED) }
        val blue = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.BLUE) }
        try {
            withRenderer(red) { text ->
                fun frame(now: Long) = NativeBridge.frame(text, width, height, 1f, blur, false, now).also {
                    assertTrue(it >= 0)
                }
                fun pixel(x: Int, y: Int): List<Int> {
                    val data = ByteBuffer.allocateDirect(4)
                    GLES30.glReadPixels(x, height - 1 - y, 1, 1, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, data)
                    return List(3) { data.get(it).toInt() and 255 }
                }
                val before = pixel(240, 225)
                assertTrue(before[0] > before[2])
                assertTrue(NativeBridge.wallpaper(blue, false))
                frame(2000)
                val glass = pixel(240, 225)
                assertTrue(glass[2] > glass[0])

                assertTrue(NativeBridge.wallpaper(red, true))
                frame(2016)
                assertEquals(glass, pixel(240, 225))
                frame(2093)
                val mixed = pixel(240, 225)
                assertTrue(mixed[0] > glass[0] && mixed[2] > before[2])
                frame(2250)
                assertEquals(before, pixel(240, 225))

                NativeBridge.ambient(30, true)
                NativeBridge.reset(3000)
                assertEquals(0, frame(32999) ushr 24)
                assertEquals(1, frame(33000) ushr 24)
                assertTrue(frame(35000) and NativeBridge.STATIC_CLOCK != 0)
                assertEquals(listOf(0, 0, 0), pixel(8, 8))
                NativeBridge.clock(14, "下午", "2:13", "12月9日 星期三", "下午 2:13")
                assertTrue(frame(95000) and NativeBridge.STATIC_CLOCK != 0)
                assertTrue(NativeBridge.accessibilityNodes().single().label.contains("2:13"))
                NativeBridge.click(8f, 8f, false, 110000)
                assertEquals(0, frame(110000) and NativeBridge.STATIC_CLOCK)
                assertEquals(listOf(0, 0, 0), pixel(8, 8))
                frame(110260)
                val fading = pixel(8, 8)[0]
                frame(111000)
                assertTrue(fading in 1 until pixel(8, 8)[0])
                NativeBridge.ambient(0, false)
                assertEquals(0, frame(120000) ushr 24)
            }
        } finally {
            red.recycle()
            blue.recycle()
        }
    }

    @Test
    fun nativePagesWalkScrollClampFocusAndPreserveTheEditingSlot() {
        val wallpaper = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888)
        try {
            withRenderer(wallpaper) { text ->
                val entries = Array(50) { NativeTile(DockEntry.AppEntry(AppItem("应用 $it", "test.$it", Intent(), null))) }
                assertTrue(NativeBridge.grid(entries, false, true))
                assertTrue(NativeBridge.grid(entries.take(8).toTypedArray(), true, true))
                var now = 3000L
                fun frame(elapsed: Long = 1000) {
                    now += elapsed
                    assertTrue(NativeBridge.frame(text, width, height, 1f, blur, false, now) >= 0)
                }
                fun key(code: Int, action: Int = KeyEvent.ACTION_DOWN) = NativeBridge.key(code, action, now)
                fun focus() = NativeBridge.accessibilityNodes().single { it.clickable && it.selected }
                fun cellTop(index: Int) = NativeBridge.accessibilityNodes().single { it.label == "应用 $index" }.top
                NativeBridge.page(NativePage.Library.ordinal, -1, now)
                frame()
                assertEquals("应用 0", focus().label)
                NativeBridge.changedText(true); frame()
                assertTrue("RTL puts the first column on the right", focus().left > width / 2)
                NativeBridge.changedText(false); frame()
                key(KeyEvent.KEYCODE_DPAD_LEFT); frame()
                assertEquals("应用 0", focus().label)

                val firstRowTop = cellTop(0)
                val secondRowTop = cellTop(6)
                repeat(2) { key(KeyEvent.KEYCODE_DPAD_DOWN); frame() }
                assertEquals(firstRowTop, cellTop(0))
                key(KeyEvent.KEYCODE_DPAD_DOWN); frame(48)
                assertTrue(cellTop(6) in (firstRowTop + 1) until secondRowTop)
                frame()
                assertEquals(firstRowTop, cellTop(6))
                assertEquals("应用 18", focus().label)
                repeat(2) { key(KeyEvent.KEYCODE_DPAD_UP); frame() }
                assertEquals(firstRowTop, cellTop(6))
                key(KeyEvent.KEYCODE_DPAD_UP); frame(48)
                assertTrue(cellTop(6) in (firstRowTop + 1) until secondRowTop)
                frame()
                assertEquals(secondRowTop, cellTop(6))
                assertEquals("应用 0", focus().label)

                repeat(7) { key(KeyEvent.KEYCODE_DPAD_DOWN); frame() }
                assertEquals("应用 42", focus().label)
                assertTrue("Only viewport rows are exposed", NativeBridge.accessibilityNodes().size < 40)
                val node = focus()
                assertTrue(node.top >= 54 && node.bottom <= height)
                repeat(5) { key(KeyEvent.KEYCODE_DPAD_RIGHT) }
                key(KeyEvent.KEYCODE_DPAD_DOWN); frame()
                assertEquals("应用 49", focus().label)
                key(KeyEvent.KEYCODE_DPAD_RIGHT); key(KeyEvent.KEYCODE_DPAD_DOWN); frame()
                assertEquals("应用 49", focus().label)
                assertEquals(HomeAction.AppInfo.ordinal, key(KeyEvent.KEYCODE_MENU) and 255)
                NativeBridge.resume(now)
                key(KeyEvent.KEYCODE_DPAD_CENTER); now += 549
                assertEquals(HomeAction.LaunchApp.ordinal, key(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.ACTION_UP) and 255)
                NativeBridge.resume(now)
                key(KeyEvent.KEYCODE_DPAD_CENTER); now += 550
                assertEquals(HomeAction.AppInfo.ordinal, key(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.ACTION_UP) and 255)
                NativeBridge.resume(now)
                assertTrue(NativeBridge.grid(entries.reversedArray(), false, true)); frame()
                assertEquals("应用 49", focus().label)
                assertTrue(NativeBridge.grid(entries, false, true)); frame()
                assertEquals("应用 49", focus().label)
                assertTrue(NativeBridge.grid(entries.take(2).toTypedArray(), false, true)); frame()
                assertEquals("应用 1", focus().label)
                assertEquals(HomeAction.ReturnHome.ordinal, key(KeyEvent.KEYCODE_DPAD_UP) and 255)
                assertEquals(NativePage.Home.ordinal, NativeBridge.currentPage())
                NativeBridge.page(NativePage.Library.ordinal, -1, now); frame()
                val first = focus()
                val x = (first.left + first.right) / 2f
                val y = (first.top + first.bottom) / 2f
                NativeBridge.touch(0, x, y, now)
                assertEquals(HomeAction.LaunchApp.ordinal, NativeBridge.touch(1, x, y, now + 50) and 255)
                NativeBridge.resume(now)
                NativeBridge.touch(0, x, y, now)
                NativeBridge.touch(3, x, y, now + 20)
                assertEquals(0, NativeBridge.touch(1, x, y, now + 50) and 255)
                NativeBridge.page(NativePage.Home.ordinal, 2, now); frame()
                val dock = NativeBridge.accessibilityNodes().single { it.editable && it.selected }
                NativeBridge.click((dock.left + dock.right)/2f, (dock.top + dock.bottom)/2f, true, now); frame()
                assertEquals(NativePage.Menu.ordinal, NativeBridge.currentPage())
                assertEquals("添加应用", focus().label) // the built-in library cannot be replaced
                key(KeyEvent.KEYCODE_DPAD_CENTER); frame()
                assertEquals(NativePage.Picker.ordinal, NativeBridge.currentPage())
                key(KeyEvent.KEYCODE_DPAD_RIGHT)
                val picked = key(KeyEvent.KEYCODE_DPAD_CENTER)
                assertEquals(HomeAction.Insert.ordinal, picked and 255)
                assertEquals(1, (picked ushr 8) and 0xffff)
                assertEquals(2, (picked ushr 25) and 7)
                NativeBridge.page(NativePage.Panel.ordinal, -1, now)
                val strings = arrayOf("0.1.0", "未设置", "Android 设置", "重新扫描应用", "下载中 45%", "已开启", "正在下载更新包 45%", "", "")
                NativeBridge.settings(strings, 4, .45f); frame()
                assertEquals(8, NativeBridge.accessibilityNodes().count { it.clickable })
                NativeBridge.changedText(true); frame()
                assertTrue("RTL puts the first settings tile on the right", focus().left > width / 2)
                NativeBridge.changedText(false); frame()
                repeat(3) { key(KeyEvent.KEYCODE_DPAD_RIGHT) }; frame()
                assertTrue(focus().label.startsWith("检查更新"))
                assertEquals(HomeAction.Quick.ordinal, key(KeyEvent.KEYCODE_DPAD_CENTER) and 255)
                NativeBridge.resume(now)
                key(KeyEvent.KEYCODE_DPAD_DOWN); frame()
                assertTrue(focus().label.startsWith("桌面管理"))
                key(KeyEvent.KEYCODE_DPAD_DOWN)
                assertEquals(NativePage.Home.ordinal, NativeBridge.currentPage())
                key(KeyEvent.KEYCODE_DPAD_UP)
                key(KeyEvent.KEYCODE_DPAD_RIGHT)
                key(KeyEvent.KEYCODE_DPAD_CENTER)
                key(KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.ACTION_UP)
                assertEquals(NativePage.Panel.ordinal, NativeBridge.currentPage())
                key(KeyEvent.KEYCODE_BACK); frame()
                assertEquals("设置", focus().label)
                NativeBridge.page(NativePage.Library.ordinal, -1, now)
                assertEquals(HomeAction.ReturnHome.ordinal, NativeBridge.reset(now) and 255)
                assertEquals(HomeAction.None.ordinal, NativeBridge.reset(now) and 255)
            }
        } finally { wallpaper.recycle() }
    }

    @Test
    fun optionCardsAdaptToTheirTextAndKeepFocusAndTouchInBounds() {
        val wallpaper = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888)
        try {
            withRenderer(wallpaper) { text ->
                val rows = List(12) { NativeOption("选项 $it", if (it % 3 == 1) "" else "副标题", true) }
                NativeOptions("桌面管理", rows, false, false, null).upload()
                var now = 3000L
                NativeBridge.page(NativePage.Options.ordinal, 0, now)

                fun renderedCards(focus: Int, rasterizer: TextRasterizer = text): List<HomeNode> {
                    now += 500
                    assertTrue(NativeBridge.frame(rasterizer, width, height, 1f, blur, false, now) >= 0)
                    val nodes = NativeBridge.accessibilityNodes()
                    val panel = nodes.first()
                    val cards = nodes.filter { it.clickable }
                    assertTrue(panel.top >= 0 && panel.bottom <= height)
                    assertTrue(cards.size < rows.size)
                    assertTrue(cards.all { it.top > panel.top && it.bottom < panel.bottom })
                    assertTrue(cards.zipWithNext().all { (a, b) -> a.bottom < b.top })
                    assertEquals(100 + focus, cards.single { it.selected }.id)
                    return cards
                }

                val (first, second) = renderedCards(0)
                val doubleHeight = first.bottom - first.top
                assertTrue("A title with a subtitle needs a taller card", doubleHeight > second.bottom - second.top)
                val x = (first.left + first.right) / 2f
                val inGap = NativeBridge.click(x, (first.bottom + second.top) / 2f, false, now)
                assertEquals(HomeAction.None.ordinal, inGap and 255)
                val click = NativeBridge.click(x, first.bottom - 2f, false, now)
                assertEquals(HomeAction.Option.ordinal, click and 255)
                assertEquals(0, (click ushr 8) and 0xffff)
                NativeBridge.resume(now)

                for (i in 1..rows.lastIndex) {
                    NativeBridge.key(KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.ACTION_DOWN, now)
                    renderedCards(i)
                }
                for (i in rows.lastIndex - 1 downTo 0) {
                    NativeBridge.key(KeyEvent.KEYCODE_DPAD_UP, KeyEvent.ACTION_DOWN, now)
                    renderedCards(i)
                }

                val context = InstrumentationRegistry.getInstrumentation().targetContext
                val config = Configuration(context.resources.configuration).apply { fontScale *= 1.5f }
                val largerText = TextRasterizer(context.createConfigurationContext(config).resources)
                NativeBridge.changedText(false)
                val largeCard = renderedCards(0, largerText).first()
                assertTrue(largeCard.bottom - largeCard.top > doubleHeight)
            }
        } finally {
            wallpaper.recycle()
        }
    }

    @Test
    fun wallpaperPreviewReplacesTheLoadingPanelAtTheSameCenteredPosition() {
        val wallpaper = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888)
        try {
            withRenderer(wallpaper) { text ->
                var now = 3000L
                fun frame(elapsed: Long) {
                    now += elapsed
                    assertTrue(NativeBridge.frame(text, width, height, 1f, blur, false, now) >= 0)
                }
                fun panel() = NativeBridge.accessibilityNodes().first()
                fun assertCentered(node: HomeNode) =
                    assertEquals(height.toDouble(), (node.top + node.bottom).toDouble(), 2.0)

                val loading = listOf(NativeOption("正在获取今天的必应壁纸…", "", false))
                NativeOptions("必应每日壁纸", loading, false, false, null, 1).upload(0)
                NativeBridge.page(NativePage.Options.ordinal, 0, now)
                frame(0)
                frame(400)
                assertCentered(panel())

                val preview = listOf(NativeOption("应用壁纸", "必应每日壁纸", true), NativeOption("取消", "", true))
                NativeOptions("壁纸预览", preview, false, true, null, 1, replace = true).upload(0)
                NativeBridge.page(NativePage.Options.ordinal, 0, now)
                frame(0)
                frame(400)
                assertCentered(panel())
                val labels = NativeBridge.accessibilityNodes().filter { it.clickable }.map { it.label }
                assertEquals(2, labels.size)
                assertTrue(labels[0].startsWith("应用壁纸"))
                assertEquals("取消", labels[1])
            }
        } finally {
            wallpaper.recycle()
        }
    }

    @Test
    fun dockEditorKeepsMeasuredRowsInBoundsWithLargeRtlText() {
        val wallpaper = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.WHITE) }
        try {
            withRenderer(wallpaper) {
                val context = InstrumentationRegistry.getInstrumentation().targetContext
                val config = Configuration(context.resources.configuration).apply { densityDpi = 160; fontScale = 1.8f }
                val text = TextRasterizer(context.createConfigurationContext(config).resources)
                val longTitle = "تطبيق ذو اسم طويل ".repeat(24)
                val app = NativeTile(DockEntry.AppEntry(AppItem(longTitle, "test.long", Intent(), null)))
                assertTrue(NativeBridge.dock(arrayOf(app, NativeTile(DockEntry.Library))))
                NativeBridge.changedText(true)
                NativeBridge.page(NativePage.Menu.ordinal, 0, 2500)
                val now = 3500L
                assertTrue(NativeBridge.frame(text, width, height, 1f, blur, false, now) >= 0)

                val rows = NativeBridge.accessibilityNodes().filter { it.id in 100..104 }
                assertEquals(5, rows.size)
                assertTrue(rows.all { it.top >= 0 && it.bottom <= height && it.bottom - it.top >= 26 })
                assertTrue(rows.zipWithNext().all { (a, b) -> b.top - a.bottom == 5 })
                val x = (rows.first().left + rows.first().right) / 2f
                val gap = (rows[0].bottom + rows[1].top) / 2f
                assertEquals(HomeAction.None.ordinal, NativeBridge.click(x, gap, false, now) and 255)
                val disabled = rows.single { it.id == 102 }
                assertTrue(!disabled.clickable && !disabled.selected)
                val moveRight = rows.single { it.id == 103 }
                val y = moveRight.bottom - 2
                assertTrue("Dark panel glass keeps contrast on white wallpaper", pixels(moveRight.left - 6, y, 1, 1).single() < 100)
                assertEquals(HomeAction.MoveRight.ordinal, NativeBridge.click(x, y.toFloat(), false, now) and 255)
            }
        } finally {
            wallpaper.recycle()
        }
    }

    // Recreate the EGL context on the same thread, as after GLSurfaceView.onPause().
    private fun withRenderer(
        wallpaper: Bitmap, sdk: Int = 33, w: Int = width, h: Int = height,
        exercise: (TextRasterizer) -> Unit,
    ) {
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
            assumeTrue("GLES 3 pbuffer unavailable", count[0] > 0)
            val context = EGL14.eglCreateContext(
                display, configs[0], EGL14.EGL_NO_CONTEXT,
                intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 3, EGL14.EGL_NONE), 0,
            )
            val surface = EGL14.eglCreatePbufferSurface(
                display, configs[0], intArrayOf(EGL14.EGL_WIDTH, w, EGL14.EGL_HEIGHT, h, EGL14.EGL_NONE), 0,
            )
            try {
                check(EGL14.eglMakeCurrent(display, surface, surface, context))
                assertTrue(NativeBridge.surfaceCreated(wallpaper, sdk))
                NativeBridge.ambient(75, false)
                val text = TextRasterizer(InstrumentationRegistry.getInstrumentation().targetContext.resources)
                assertTrue(NativeBridge.dock(Array(4) { NativeTile(DockEntry.Library) }))
                NativeBridge.page(NativePage.Home.ordinal, 0, 0)
                NativeBridge.reset(0)
                NativeBridge.clock(14, "下午", "2:12", "12月9日 星期三", "下午 2:12")
                for (now in longArrayOf(0, 2000)) {
                    assertTrue(NativeBridge.frame(text, w, h, 1f, blur, false, now) >= 0)
                }
                exercise(text)
                assertEquals(GLES30.GL_NO_ERROR, GLES30.glGetError())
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
