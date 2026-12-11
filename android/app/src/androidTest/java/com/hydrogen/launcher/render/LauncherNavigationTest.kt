package com.hydrogen.launcher.render

import android.os.Build
import android.view.KeyEvent
import com.hydrogen.launcher.data.BlurMode
import com.hydrogen.launcher.data.DockSlot
import com.hydrogen.launcher.data.LauncherApps
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class LauncherNavigationTest {
    @Test
    fun launcherStartsOnTheNativeHomeAndHandlesSystemBack() = LauncherDevice().use { launcher ->
        launcher.awaitCatalogue()
        fun expectHome() = launcher.await("focused Dock on the home page") {
            val state = launcher.state()
            state.page == NativePage.Home && state.nodes.any { it.editable && it.selected }
        }
        expectHome()

        launcher.press(KeyEvent.KEYCODE_MENU)
        launcher.expectPage(NativePage.Panel, "默认桌面")
        launcher.systemBack()
        expectHome()
    }

    @Test
    fun aLoadedEmptyLibraryLeavesTheLoadingState() = LauncherDevice().use { launcher ->
        launcher.awaitCatalogue()
        launcher.showFixture(LauncherApps(emptyList(), listOf(DockSlot.Library)))
        launcher.expectPage(NativePage.Home, "应用")
        launcher.press(KeyEvent.KEYCODE_DPAD_DOWN)
        launcher.await("empty library") {
            val state = launcher.state()
            state.page == NativePage.Library && state.nodes.any { it.label == "应用库为空" }
        }
    }

    @Test
    fun blurSettingsOfferTheModesSupportedByTheDevice() = LauncherDevice().use { launcher ->
        launcher.awaitCatalogue()
        launcher.press(KeyEvent.KEYCODE_MENU)
        launcher.expectPage(NativePage.Panel, "默认桌面")
        launcher.press(KeyEvent.KEYCODE_DPAD_DOWN)
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        val current = BlurMode.Advanced.effectiveOn(Build.VERSION.SDK_INT)
        launcher.expectPage(NativePage.Options, current.label)
        val rows = launcher.state().nodes
        for (mode in BlurMode.entries) {
            val row = rows.single { it.label.startsWith(mode.label) }
            assertTrue(row.clickable == mode.availableOn(Build.VERSION.SDK_INT))
        }
        repeat(2) { launcher.press(KeyEvent.KEYCODE_DPAD_DOWN) }
        launcher.expectPage(NativePage.Options, BlurMode.Approximate.label)
        val apps = checkNotNull(launcher.apps)
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.expectPage(NativePage.Panel, "模糊效果 类模糊效果")
        assertSame(apps, launcher.apps)
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.expectPage(NativePage.Options, "类模糊效果 当前")
    }

    @Test
    fun customizationPanelsFollowRemoteFocusAndPreviewReturnsToTheChosenWallpaper() = LauncherDevice().use { launcher ->
        launcher.awaitCatalogue()
        fun press(key: Int) = launcher.press(key)
        fun ok() = press(KeyEvent.KEYCODE_DPAD_CENTER)
        fun back() = press(KeyEvent.KEYCODE_BACK)
        press(KeyEvent.KEYCODE_MENU)
        launcher.expectPage(NativePage.Panel, "默认桌面")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        launcher.expectPage(NativePage.Panel, "壁纸")
        ok()
        launcher.expectPage(NativePage.Options, "导入本地图片")
        press(KeyEvent.KEYCODE_DPAD_DOWN)
        ok()
        launcher.expectPage(NativePage.Options, "海岸列车")
        assertTrue(launcher.state().nodes.any { it.label.startsWith("必应每日壁纸") })
        ok()
        launcher.expectPage(NativePage.Options, "应用壁纸")
        back()
        launcher.expectPage(NativePage.Options, "海岸列车")
        back()
        launcher.expectPage(NativePage.Options, "内置图集")
        back()
        launcher.expectPage(NativePage.Panel, "壁纸")

        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        ok()
        launcher.expectPage(NativePage.Options, "闲置时间")
        assertTrue(launcher.state().nodes.any { it.label.startsWith("显示样式") && it.clickable })
        back()
        launcher.expectPage(NativePage.Panel, "待机时钟")

        press(KeyEvent.KEYCODE_DPAD_RIGHT)
        ok()
        launcher.expectPage(NativePage.Options, "应用库设置")
        assertTrue(launcher.state().nodes.any { it.label.startsWith("Dock 场景") && it.clickable })
        assertTrue(launcher.state().nodes.any { it.label == "备份与恢复" && it.clickable })
    }
}
