package com.hydrogen.launcher.render

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.graphics.Bitmap
import android.opengl.GLSurfaceView
import android.os.Build
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityManager
import androidx.core.content.ContextCompat
import com.hydrogen.launcher.data.ArtworkStore
import com.hydrogen.launcher.data.BlurMode
import com.hydrogen.launcher.data.BuiltInWallpaper
import java.util.Calendar
import java.util.concurrent.ConcurrentLinkedQueue
import javax.microedition.khronos.egl.EGLConfig
import javax.microedition.khronos.opengles.GL10
import kotlin.math.abs

internal data class WallpaperFrame(val id: String = BuiltInWallpaper.Coast.id, val preview: Bitmap? = null)
internal data class AmbientSettings(val idleSeconds: Int = 75, val dark: Boolean = false)

internal class LauncherView(
    context: Context,
    private val onFailure: (LauncherView) -> Unit,
) : GLSurfaceView(context) {
    private val events = ConcurrentLinkedQueue<() -> Unit>()
    private val artwork = ArtworkStore(context.applicationContext)
    private val renderer = SurfaceRenderer()
    private val accessibility = HomeAccessibility(this, ::accessibilityClick)
    private val accessibilityManager = context.getSystemService(AccessibilityManager::class.java)
    private val accessibilityListener = AccessibilityManager.AccessibilityStateChangeListener { requestRender() }
    private val clockEvents = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action != Intent.ACTION_TIME_TICK) queueEvent { renderer.invalidateClock() }
            requestRender()
        }
    }
    @Volatile var snapshot: NativeSnapshot? = null
        set(value) {
            if (field === value) return
            field = value
            if (value != null) enqueue { renderer.uploadSnapshot(value) }
        }
    @Volatile var settings: NativeSettings? = null
        set(value) {
            if (field == value) return
            field = value
            if (value != null) enqueue { NativeBridge.settings(value.strings.toTypedArray(), value.stage, value.progress) }
        }
    @Volatile var blurMode = BlurMode.Advanced.effectiveOn(Build.VERSION.SDK_INT)
        set(value) {
            if (field == value) return
            field = value
            requestRender()
        }
    @Volatile var wallpaper = WallpaperFrame()
        set(value) {
            if (field == value) return
            field = value
            enqueue { if (wallpaper == value) renderer.uploadWallpaper(value) }
        }
    @Volatile var ambientSettings = AmbientSettings()
        set(value) {
            if (field == value) return
            field = value
            enqueue { NativeBridge.ambient(value.idleSeconds, value.dark) }
        }
    @Volatile var defaultHint = false
        set(value) {
            if (field == value) return
            field = value
            requestRender()
        }
    @Volatile var firstFrame = false
        private set
    var onFirstFrame: () -> Unit = {}
    @Volatile private var configVersion = 0
    @Volatile private var ambient = false
    @Volatile private var page = NativePage.Home
    @Volatile private var options: NativeOptions? = null
    @Volatile private var serial = 0
    private var downX = 0f
    private var downY = 0f
    private var touchCanceled = false
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    var onAction: (HomeAction, Int, Int, NativeSnapshot) -> Unit = { _, _, _, _ -> }
    var onOption: (Int?) -> Unit = { resumeInput() }

    init {
        isFocusableInTouchMode = true
        setEGLContextClientVersion(3)
        setEGLConfigChooser(8, 8, 8, 8, 0, 0)
        setRenderer(renderer)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        requestFocus()
    }

    private fun enqueue(event: () -> Unit) {
        events.add(event)
        requestRender()
    }

    fun route(next: NativePage, landing: Int = -1) {
        options = null
        page = next
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        val now = SystemClock.uptimeMillis()
        enqueue {
            if (landing >= 0 && (next == NativePage.Home || next == NativePage.Menu))
                snapshot?.let { renderer.uploadSnapshot(it) }
            NativeBridge.page(next.ordinal, landing, now)
        }
    }

    fun showOptions(value: NativeOptions, landing: Int) {
        options = value
        page = NativePage.Options
        val now = SystemClock.uptimeMillis()
        enqueue {
            if (options === value) {
                renderer.uploadOptions(value, landing)
                NativeBridge.page(NativePage.Options.ordinal, landing, now)
            }
        }
    }

    fun resumeInput() {
        val now = SystemClock.uptimeMillis()
        enqueue { NativeBridge.resume(now) }
    }

    /** Re-reads the wallpaper for [wallpaper] and crossfades to it, e.g. after a Bing refresh. */
    fun reloadWallpaper() {
        enqueue { renderer.reloadWallpaper() }
    }

    fun resetHome() {
        ++serial
        options = null
        page = NativePage.Home
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        val now = SystemClock.uptimeMillis()
        enqueue { renderer.deliver(NativeBridge.reset(now)) }
    }

    override fun onResume() {
        ++configVersion
        super.onResume()
        val filter = IntentFilter(Intent.ACTION_TIME_TICK).apply {
            addAction(Intent.ACTION_TIME_CHANGED)
            addAction(Intent.ACTION_TIMEZONE_CHANGED)
        }
        ContextCompat.registerReceiver(context, clockEvents, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        accessibilityManager.addAccessibilityStateChangeListener(accessibilityListener)
        resumeInput()
    }

    override fun onPause() {
        accessibilityManager.removeAccessibilityStateChangeListener(accessibilityListener)
        context.unregisterReceiver(clockEvents)
        super.onPause()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        ++configVersion
        requestRender()
    }

    fun back() {
        val now = SystemClock.uptimeMillis()
        enqueue {
            renderer.deliver(NativeBridge.key(KeyEvent.KEYCODE_BACK, KeyEvent.ACTION_DOWN, now))
            renderer.deliver(NativeBridge.key(KeyEvent.KEYCODE_BACK, KeyEvent.ACTION_UP, now))
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val code = event.keyCode
        val action = event.action
        if (action != KeyEvent.ACTION_DOWN && action != KeyEvent.ACTION_UP) return super.dispatchKeyEvent(event)
        val time = event.eventTime
        val canceled = event.isCanceled
        enqueue {
            if (canceled) NativeBridge.resume(time)
            else renderer.deliver(NativeBridge.key(code, action, time))
        }
        return ambient || when (code) {
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_DPAD_UP,
            KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER,
            KeyEvent.KEYCODE_NUMPAD_ENTER, KeyEvent.KEYCODE_BUTTON_A, KeyEvent.KEYCODE_MENU,
            KeyEvent.KEYCODE_BACK -> true
            else -> super.dispatchKeyEvent(event)
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val x = event.x
        val y = event.y
        val time = event.eventTime
        var action = event.actionMasked
        if (action == MotionEvent.ACTION_DOWN) {
            downX = x
            downY = y
            touchCanceled = false
        } else if (touchCanceled) return true
        if (action == MotionEvent.ACTION_POINTER_DOWN ||
            (page == NativePage.Home && action == MotionEvent.ACTION_MOVE && (abs(x-downX) > slop || abs(y-downY) > slop))) {
            action = MotionEvent.ACTION_CANCEL
            touchCanceled = true
        }
        enqueue { renderer.deliver(NativeBridge.touch(action, x, y, time)) }
        return true
    }

    override fun dispatchHoverEvent(event: MotionEvent): Boolean =
        accessibility.dispatchHoverEvent(event) || super.dispatchHoverEvent(event)

    private fun accessibilityClick(node: HomeNode, held: Boolean): Boolean {
        val x = (node.left + node.right) / 2f
        val y = (node.top + node.bottom) / 2f
        val now = SystemClock.uptimeMillis()
        enqueue { renderer.deliver(NativeBridge.click(x, y, held, now)) }
        return true
    }

    private inner class SurfaceRenderer : Renderer {
        private var ready = false
        private var width = 0
        private var height = 0
        private var uploaded: NativeSnapshot? = null
        private var uploadedWallpaper: WallpaperFrame? = null
        private var uploadedOptions: NativeOptions? = null
        private val rasterizer = TextRasterizer(resources)
        private var lastMinute = Long.MIN_VALUE
        private var lastConfig = -1
        private var staticClock = false
        private var reported = false
        private var lastAccessibleLayout = -1
        private var lastAccessibilityCheck = 0L

        override fun onSurfaceCreated(gl: GL10?, config: EGLConfig?) {
            uploaded = null
            uploadedOptions = null
            lastConfig = -1
            lastAccessibleLayout = -1
            ready = runCatching {
                val current = wallpaper
                val bitmap = checkNotNull(resolveWallpaper(current))
                uploadedWallpaper = current
                NativeBridge.surfaceCreated(bitmap, Build.VERSION.SDK_INT)
            }.onFailure { Log.e("HydrogenRender", "Cannot initialize the render surface", it) }.getOrDefault(false)
            if (!ready) return fail()
            options?.let { uploadOptions(it, -1) }
            NativeBridge.page(page.ordinal, -1, SystemClock.uptimeMillis())
            settings?.let { NativeBridge.settings(it.strings.toTypedArray(), it.stage, it.progress) }
            val ambient = ambientSettings
            NativeBridge.ambient(ambient.idleSeconds, ambient.dark)
        }

        fun invalidateClock() {
            lastMinute = Long.MIN_VALUE
        }

        private fun resolveWallpaper(frame: WallpaperFrame): Bitmap? = frame.preview ?: runCatching {
            artwork.loadWallpaper(frame.id)
        }.getOrNull() ?: artwork.loadWallpaper(BuiltInWallpaper.Coast.id)

        fun uploadWallpaper(value: WallpaperFrame) {
            if (uploadedWallpaper == value) return
            val bitmap = resolveWallpaper(value)
            val crossfade = value.preview != null || uploadedWallpaper?.preview != null
            if (bitmap == null || !NativeBridge.wallpaper(bitmap, crossfade)) {
                Log.w("HydrogenRender", "Could not apply the selected wallpaper")
                return
            }
            uploadedWallpaper = value
        }

        fun reloadWallpaper() {
            if (!ready) return
            val value = wallpaper
            val bitmap = resolveWallpaper(value)
            if (bitmap == null || !NativeBridge.wallpaper(bitmap, true)) {
                Log.w("HydrogenRender", "Could not refresh the wallpaper")
                return
            }
            uploadedWallpaper = value
        }

        fun uploadOptions(value: NativeOptions, landing: Int) {
            if (uploadedOptions === value) return
            value.upload(landing)
            uploadedOptions = value
        }

        override fun onSurfaceChanged(gl: GL10?, width: Int, height: Int) {
            this.width = width
            this.height = height
        }

        fun uploadSnapshot(snapshot: NativeSnapshot) {
            if (snapshot === uploaded) return
            val old = uploaded
            val loaded = snapshot.apps != null
            val sameAvailability = (old?.apps != null) == loaded

            fun uploadGridIfChanged(entries: List<DockEntry>, previous: List<DockEntry>?, picker: Boolean): Boolean {
                if (sameAvailability && previous === entries) return true
                val tiles = Array(entries.size) { NativeTile(entries[it]) }
                return NativeBridge.grid(tiles, picker, loaded)
            }

            val dockReady = old?.dock === snapshot.dock ||
                NativeBridge.dock(Array(snapshot.dock.size) { NativeTile(snapshot.dock[it]) })
            if (!dockReady ||
                !uploadGridIfChanged(snapshot.library, old?.library, picker = false) ||
                !uploadGridIfChanged(snapshot.choices, old?.choices, picker = true)
            ) {
                fail()
                return
            }
            uploaded = snapshot
        }

        override fun onDrawFrame(gl: GL10?) {
            if (!ready) return
            // A new EGL context also needs the last snapshot if the catalogue hasn't changed.
            if (uploaded == null) snapshot?.let(::uploadSnapshot)
            val config = configVersion
            val minute = System.currentTimeMillis() / 60000
            if (minute != lastMinute || config != lastConfig) {
                if (config != lastConfig) NativeBridge.changedText(resources.configuration.layoutDirection == LAYOUT_DIRECTION_RTL)
                val now = Calendar.getInstance()
                val clock = readClock(now)
                NativeBridge.clock(now.get(Calendar.HOUR_OF_DAY), clock.period,
                    "%d:%02d".format(clock.hour, clock.minute), formatDate(now), formatClock(now))
                lastMinute = minute
                lastConfig = config
            }
            while (ready) (events.poll() ?: break).invoke()
            if (!ready) return
            val now = SystemClock.uptimeMillis()
            val result = NativeBridge.frame(rasterizer, width, height, resources.displayMetrics.density,
                blurMode.nativeId, defaultHint, now)
            if (result < 0) fail() else {
                page = NativePage.entries[NativeBridge.currentPage()]
                deliver(result)
                val idle = result and NativeBridge.STATIC_CLOCK != 0
                if (staticClock != idle) {
                    staticClock = idle
                    renderMode = if (idle) RENDERMODE_WHEN_DIRTY else RENDERMODE_CONTINUOUSLY
                }
                if (idle || now - lastAccessibilityCheck >= 120) {
                    lastAccessibilityCheck = now
                    if (accessibilityManager.isEnabled) {
                        val version = NativeBridge.layoutVersion()
                        if (version != lastAccessibleLayout) {
                            val nodes = NativeBridge.accessibilityNodes().asList()
                            post { accessibility.update(nodes) }
                            lastAccessibleLayout = version
                        }
                    }
                }
                if (!reported && width > 0 && height > 0) {
                    reported = true
                    post {
                        firstFrame = true
                        onFirstFrame()
                    }
                }
            }
        }

        fun deliver(result: Int) {
            ambient = result and (1 shl 24) != 0
            val action = HomeAction.entries[result and 0xff]
            // These transitions are already complete on the GL thread. An acknowledgement
            // from the main thread could cancel a new key press on the destination page.
            when (action) {
                HomeAction.None, HomeAction.Library, HomeAction.Settings, HomeAction.Edit -> return
                else -> Unit
            }
            val index = (result ushr 8) and 0xffff
            val generation = serial
            if (action == HomeAction.Option || action == HomeAction.OptionsBack) {
                val shown = uploadedOptions ?: return
                post {
                    if (isAttachedToWindow && generation == serial && shown === options)
                        onOption(index.takeIf { action == HomeAction.Option })
                }
                return
            }
            val shown = uploaded ?: return
            if (action == HomeAction.Activate && shown.dock.getOrNull(index) !is DockEntry.AppEntry) return
            val origin = (result ushr 25) and 7
            post {
                if (isAttachedToWindow && generation == serial)
                    onAction(action, index, origin, shown)
            }
        }

        private fun fail() {
            ready = false
            Log.e("HydrogenRender", "Cannot draw the native launcher")
            post { onFailure(this@LauncherView) }
        }
    }
}
