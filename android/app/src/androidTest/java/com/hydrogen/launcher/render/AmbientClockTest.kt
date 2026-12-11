package com.hydrogen.launcher.render

import android.opengl.GLSurfaceView
import android.view.KeyEvent
import android.view.accessibility.AccessibilityNodeInfo
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Test

class AmbientClockTest {
    @Test
    fun darkClockSleepsAndAccessibilityClickWakesTheDesktop() = LauncherDevice().use { launcher ->
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val automation = instrumentation.uiAutomation
        launcher.awaitCatalogue()
        instrumentation.runOnMainSync { launcher.view.ambientSettings = AmbientSettings(0, true) }
        launcher.press(KeyEvent.KEYCODE_DPAD_UP)
        launcher.press(KeyEvent.KEYCODE_DPAD_LEFT)
        launcher.press(KeyEvent.KEYCODE_DPAD_CENTER)
        launcher.await("static dark clock") { launcher.view.renderMode == GLSurfaceView.RENDERMODE_WHEN_DIRTY }
        fun wake(node: AccessibilityNodeInfo): Boolean {
            if (node.contentDescription?.contains("按任意键解锁") == true) {
                return node.performAction(AccessibilityNodeInfo.ACTION_CLICK)
            }
            return (0 until node.childCount).any { node.getChild(it)?.let(::wake) == true }
        }
        launcher.await("accessible clock wake action") {
            automation.rootInActiveWindow?.let(::wake) == true
        }
        launcher.await("awake home screen") {
            launcher.view.renderMode == GLSurfaceView.RENDERMODE_CONTINUOUSLY &&
                launcher.state().nodes.any { it.editable }
        }
    }
}
