package com.hydrogen.launcher

import android.app.ActivityManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ConfigurationInfo
import android.content.res.Configuration
import android.os.Bundle
import android.util.Log
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.AppRepository
import com.hydrogen.launcher.data.LauncherApps
import com.hydrogen.launcher.data.updater.AppUpdateManager
import com.hydrogen.launcher.render.LauncherController
import com.hydrogen.launcher.render.LauncherView
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.min
import kotlin.math.roundToInt

class MainActivity : ComponentActivity() {

    internal var launcher: LauncherController? = null
        private set
    private var apps: LauncherApps? = null
    private var loadJob: Job? = null
    private var defaultHomeJob: Job? = null
    private var reportedDrawn = false
    private var canvasWidth = 0
    private var resourceKey = ""
    private val packages = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // A replacement ends with PACKAGE_REPLACED after the remove/add pair.
            if (intent.getBooleanExtra(Intent.EXTRA_REPLACING, false) && intent.action != Intent.ACTION_PACKAGE_REPLACED) return
            preload(canvasWidth, refresh = true)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        hideSystemBars()
        val config = getSystemService(ActivityManager::class.java).deviceConfigurationInfo
        if (config.reqGlEsVersion != ConfigurationInfo.GL_ES_VERSION_UNDEFINED && config.reqGlEsVersion < 0x30000) {
            Log.e("HydrogenRender", "GLES 3.0 required, device reports ${config.glEsVersion}")
            renderFailed()
            return
        }

        val view = LauncherView(this) { failed ->
            if (launcher?.view === failed) renderFailed()
        }
        val controller = LauncherController(this, view, savedInstanceState,
            { preload(canvasWidth, refresh = true) }, ::refreshDock)
        launcher = controller
        AppUpdateManager.attach(this)
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_PACKAGE_ADDED)
            addAction(Intent.ACTION_PACKAGE_REMOVED)
            addAction(Intent.ACTION_PACKAGE_REPLACED)
            addAction(Intent.ACTION_PACKAGE_CHANGED)
            addDataScheme("package")
        }
        ContextCompat.registerReceiver(this, packages, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        view.onFirstFrame = {
            reportDrawnIfReady()
            AppUpdateManager.startupCheck()
            launcher?.refreshWallpaper()
        }
        view.addOnLayoutChangeListener { _, left, top, right, bottom, _, _, _, _ ->
            updateViewport(right - left, bottom - top)
        }
        setContentView(view)
        onBackPressedDispatcher.addCallback(this) { view.back() }
        val metrics = resources.displayMetrics
        updateViewport(metrics.widthPixels, metrics.heightPixels)
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                AppUpdateManager.state.collect { controller.refreshSettings() }
            }
        }
    }

    private fun renderFailed() {
        Toast.makeText(this, R.string.launcher_render_failed, Toast.LENGTH_LONG).show()
        finish()
    }

    private fun updateViewport(width: Int, height: Int) {
        if (width <= 0 || height <= 0) return
        // The library tile at its focused size in the 1280 × 720 layout.
        val density = resources.displayMetrics.density
        val scale = min(width / (1280f * density), height / (720f * density)).coerceIn(0.5f, 2.5f)
        preload((200f * scale * density).roundToInt().coerceIn(240, 1200))
    }

    private fun preload(width: Int, refresh: Boolean = false) {
        val config = resources.configuration
        val key = "${config.locales.toLanguageTags()}#${config.densityDpi}#${config.uiMode}"
        if (!refresh && canvasWidth == width && resourceKey == key) return
        canvasWidth = width
        resourceKey = key
        loadJob?.cancel()
        loadJob = lifecycleScope.launch {
            // Package replacement can briefly return an empty list. Keep the last complete Dock
            // during the retry, but allow a confirmed last uninstall to clear the app library.
            suspend fun load(): List<AppItem>? = try {
                AppRepository.load(this@MainActivity, width, key, refresh)
            } catch (cancel: CancellationException) {
                throw cancel
            } catch (failure: RuntimeException) {
                Log.w("AppRepository", "Unable to load launchable apps", failure)
                null
            }
            var loaded = load()
            if (loaded == null || (loaded.isEmpty() && !apps?.items.isNullOrEmpty())) {
                delay(400)
                loaded = load()
            }
            if (loaded == null && apps != null) return@launch
            val items = loaded.orEmpty()
            // Keep a newer default Dock computation if the usage changed during the preference read.
            do {
                val before = apps
                val slots = withContext(Dispatchers.IO) { AppRepository.defaultDock(this@MainActivity, items) }
                if (apps === before) {
                    publishApps(LauncherApps(items, slots))
                    break
                }
            } while (true)
        }
    }

    private fun publishApps(value: LauncherApps) {
        apps = value
        launcher?.showApps(value)
        reportDrawnIfReady()
    }

    private fun reportDrawnIfReady() {
        if (!reportedDrawn && apps != null && launcher?.view?.firstFrame == true) {
            reportedDrawn = true
            reportFullyDrawn()
        }
    }

    /** The default Dock follows usage changes made while the library was open. */
    private fun refreshDock() {
        val shown = apps ?: return
        lifecycleScope.launch {
            val slots = withContext(Dispatchers.IO) { AppRepository.defaultDock(this@MainActivity, shown.items) }
            if (apps === shown && slots != shown.dockSlots) publishApps(shown.copy(dockSlots = slots))
        }
    }

    override fun onResume() {
        super.onResume()
        launcher?.let {
            it.view.onResume()
            it.refreshWallpaper()
            refreshDefaultHome(it)
        }
    }

    override fun onPause() {
        defaultHomeJob?.cancel()
        launcher?.view?.onPause()
        super.onPause()
    }

    private fun refreshDefaultHome(controller: LauncherController) {
        defaultHomeJob?.cancel()
        defaultHomeJob = lifecycleScope.launch {
            val active = withContext(Dispatchers.IO) {
                runCatching {
                    packageManager.resolveActivity(
                        Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME), 0,
                    )?.activityInfo?.packageName == packageName
                }.getOrDefault(false)
            }
            controller.setDefaultHome(active)
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        launcher?.view?.let { updateViewport(it.width, it.height) }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        launcher?.saveState(outState)
        super.onSaveInstanceState(outState)
    }

    override fun onDestroy() {
        if (launcher != null) unregisterReceiver(packages)
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        launcher?.let {
            it.resetHome()
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) refreshDefaultHome(it)
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
        else launcher?.view?.resumeInput()
    }

    private fun hideSystemBars() {
        val controller = WindowInsetsControllerCompat(window, window.decorView)
        controller.hide(WindowInsetsCompat.Type.systemBars())
        controller.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    }
}
