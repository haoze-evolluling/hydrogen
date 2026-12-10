package com.hydrogen.launcher.render

import android.content.Intent
import android.graphics.Bitmap
import android.os.SystemClock
import android.util.AtomicFile
import android.view.KeyEvent
import android.view.ViewGroup
import androidx.test.platform.app.InstrumentationRegistry
import com.hydrogen.launcher.MainActivity
import com.hydrogen.launcher.data.DesktopStore
import com.hydrogen.launcher.data.LauncherApps
import com.hydrogen.launcher.data.writeAtomically
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import java.io.File
import java.io.FileNotFoundException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference

internal class LauncherDevice : AutoCloseable {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val settings = AtomicFile(File(context.filesDir, DesktopStore.FILE_NAME))
    private val savedSettings = try {
        settings.readFully()
    } catch (_: FileNotFoundException) {
        null
    }
    private val activity = try {
        settings.delete()
        instrumentation.startActivitySync(Intent(context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)) as MainActivity
    } catch (failure: Throwable) {
        restoreSettings()
        throw failure
    }
    private val view get() = activity.findViewById<ViewGroup>(android.R.id.content).getChildAt(0) as LauncherView

    val apps: LauncherApps? get() = view.snapshot?.apps

    fun awaitCatalogue() = await("first frame and app catalogue") { view.firstFrame && view.snapshot?.apps != null }

    fun showFixture(apps: LauncherApps) = instrumentation.runOnMainSync {
        checkNotNull(activity.launcher).showApps(apps)
        view.route(NativePage.Home, 0)
    }

    fun systemBack() = instrumentation.runOnMainSync { activity.onBackPressedDispatcher.onBackPressed() }

    fun press(code: Int, held: Long = 30) {
        val now = SystemClock.uptimeMillis()
        val automation = instrumentation.uiAutomation
        assertTrue(automation.injectInputEvent(KeyEvent(now, now, KeyEvent.ACTION_DOWN, code, 0), true))
        SystemClock.sleep(held)
        assertTrue(automation.injectInputEvent(KeyEvent(now, SystemClock.uptimeMillis(), KeyEvent.ACTION_UP, code, 0), true))
    }

    data class State(val page: NativePage, val nodes: List<HomeNode>) {
        val focused get() = nodes.singleOrNull { it.selected }?.label
    }

    fun state(): State {
        val result = AtomicReference<State>()
        val done = CountDownLatch(1)
        view.queueEvent {
            result.set(State(NativePage.entries[NativeBridge.currentPage()], NativeBridge.accessibilityNodes().asList()))
            done.countDown()
        }
        assertTrue("GL thread did not respond", done.await(5, TimeUnit.SECONDS))
        return result.get()
    }

    fun expectPage(page: NativePage, focus: String) = await("$page focused on $focus") {
        val shown = state()
        shown.page == page && shown.focused?.startsWith(focus) == true
    }

    fun await(description: String, ready: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 10000
        do {
            if (ready()) return
            SystemClock.sleep(30)
        } while (SystemClock.uptimeMillis() < deadline)
        fail("Timed out waiting for $description")
    }

    fun screenshot(): Bitmap = checkNotNull(instrumentation.uiAutomation.takeScreenshot())

    override fun close() {
        try {
            instrumentation.runOnMainSync { activity.finish() }
            instrumentation.waitForIdleSync()
        } finally {
            restoreSettings()
        }
    }

    private fun restoreSettings() {
        if (savedSettings == null) settings.delete()
        else settings.writeAtomically { it.write(savedSettings) }
    }
}
