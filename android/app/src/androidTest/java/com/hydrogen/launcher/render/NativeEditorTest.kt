package com.hydrogen.launcher.render

import android.content.Intent
import android.view.KeyEvent
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.DockSlot
import com.hydrogen.launcher.data.LauncherApps
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class NativeEditorTest {
    @Test
    fun editsPublishTheNewSnapshotBeforeRestoringFocus() = LauncherDevice().use { launcher ->
        val items = List(8) { AppItem("应用 $it", "test.$it", Intent(), null) }
        val fixture = LauncherApps(items, listOf(DockSlot.Library, DockSlot.AppEntry("test.0"), DockSlot.Settings))
        fun slots() = checkNotNull(launcher.apps).dockSlots

        launcher.awaitCatalogue()
        launcher.showFixture(fixture)
        launcher.expectPage(NativePage.Home, "应用")
        launcher.press(KeyEvent.KEYCODE_DPAD_RIGHT)
        launcher.expectPage(NativePage.Home, "应用 0")
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER, 600)
        launcher.expectPage(NativePage.Menu, "替换应用")
        launcher.press(KeyEvent.KEYCODE_DPAD_DOWN)
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER) // add after the selected application
        launcher.expectPage(NativePage.Picker, "应用 1")
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.expectPage(NativePage.Home, "应用 1")
        assertEquals(4, slots().size)
        assertEquals(DockSlot.AppEntry("test.1"), slots()[2])

        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER, 600)
        launcher.expectPage(NativePage.Menu, "替换应用")
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.expectPage(NativePage.Picker, "应用 2")
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.expectPage(NativePage.Home, "应用 2")
        assertEquals(DockSlot.AppEntry("test.2"), slots()[2])

        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER, 600)
        launcher.expectPage(NativePage.Menu, "替换应用")
        repeat(2) { launcher.press(KeyEvent.KEYCODE_DPAD_DOWN) }
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER) // move left, keep the menu on the edited slot
        launcher.await("edited dock slot") { slots()[1] == DockSlot.AppEntry("test.2") }
        launcher.press(KeyEvent.KEYCODE_BACK)
        launcher.expectPage(NativePage.Home, "应用 2")

        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER, 600)
        launcher.expectPage(NativePage.Menu, "替换应用")
        repeat(4) { launcher.press(KeyEvent.KEYCODE_DPAD_DOWN) }
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.expectPage(NativePage.Home, "应用 0")
        assertEquals(3, slots().size)
        assertTrue(DockSlot.Library in slots())
    }
}
