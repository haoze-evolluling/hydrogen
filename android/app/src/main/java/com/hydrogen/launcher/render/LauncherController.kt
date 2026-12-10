package com.hydrogen.launcher.render

import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.AppRepository
import com.hydrogen.launcher.data.DockSlot
import com.hydrogen.launcher.data.LauncherApps
import com.hydrogen.launcher.data.updater.AppUpdateManager
import com.hydrogen.launcher.data.updater.UpdateStage

/** Publishes the launcher data to the GL thread and handles its calls into Android. */
internal class LauncherController(
    activity: ComponentActivity,
    val view: LauncherView,
    savedState: Bundle?,
    private val onRefreshApps: () -> Unit,
    private val onReturnHome: () -> Unit,
) {
    private val context = view.context
    private var defaultHome = false
    private var snapshot = NativeSnapshot(null)
    private var catalogue: LauncherApps? = null
    private val desktop = DesktopCustomization(activity, view, savedState, { catalogue }, ::refreshDesktop)

    init {
        view.onAction = ::onAction
        view.snapshot = snapshot
        refreshSettings()
    }

    fun showApps(apps: LauncherApps) {
        catalogue = apps
        publishApps()
    }

    private fun refreshDesktop() {
        publishApps()
        refreshSettings()
    }

    private fun publishApps() {
        val apps = catalogue ?: return
        val config = desktop.config
        snapshot = NativeSnapshot(apps.copy(dockSlots = config.dock(apps)), snapshot,
            config.library(apps.items, desktop.recentApps), desktop.covers())
        view.snapshot = snapshot
    }

    fun saveState(out: Bundle) = desktop.saveState(out)

    fun resetHome() {
        desktop.reset()
        view.resetHome()
    }

    fun setDefaultHome(active: Boolean) {
        defaultHome = active
        view.defaultHint = !active
        refreshSettings()
    }

    fun refreshWallpaper() = desktop.refreshWallpaperIfNeeded()

    fun refreshSettings() {
        view.settings = nativeSettings(defaultHome, view.blurMode, AppUpdateManager.state.value,
            desktop.details())
    }

    private fun onAction(action: HomeAction, index: Int, origin: Int, shown: NativeSnapshot) {
        if (action == HomeAction.ReturnHome) {
            onReturnHome()
            return
        }
        if (shown !== snapshot) {
            view.resumeInput()
            return
        }
        val slots = shown.apps?.dockSlots.orEmpty()
        when (action) {
            HomeAction.Activate -> (shown.dock.getOrNull(index) as? DockEntry.AppEntry)?.let {
                launch(it.app)
            }
            HomeAction.LaunchApp, HomeAction.AppInfo -> shown.library.getOrNull(index)?.let {
                if (action == HomeAction.AppInfo) return desktop.openApp(it.app)
                launch(it.app)
            }
            HomeAction.Quick -> return activateQuickSetting(index)
            HomeAction.MoveLeft, HomeAction.MoveRight -> {
                val to = index + if (action == HomeAction.MoveLeft) -1 else 1
                if (index in slots.indices && to in slots.indices) {
                    val moved = slots.toMutableList()
                    moved.add(to, moved.removeAt(index))
                    return saveAndLand(moved, NativePage.Menu, to)
                }
            }
            HomeAction.Remove -> if (index in slots.indices && slots.size > 1 && slots[index] != DockSlot.Library) {
                val remaining = slots.toMutableList()
                remaining.removeAt(index)
                return saveAndLand(remaining, NativePage.Home, index.coerceAtMost(remaining.lastIndex))
            }
            HomeAction.Replace, HomeAction.Insert -> shown.choices.getOrNull(index)?.let { choice ->
                if (origin !in slots.indices) return@let
                val edited = slots.toMutableList()
                val landing = if (action == HomeAction.Replace) {
                    if (slots[origin] == DockSlot.Library) return@let
                    edited[origin] = choice.slot
                    origin
                } else {
                    if (slots.size >= DockSlot.MAX) return@let
                    edited.add(origin + 1, choice.slot)
                    origin + 1
                }
                return saveAndLand(edited, NativePage.Home, landing)
            }
            HomeAction.None, HomeAction.Library, HomeAction.Settings, HomeAction.Edit,
            HomeAction.ReturnHome, HomeAction.Option, HomeAction.OptionsBack -> Unit
        }
        view.resumeInput()
    }

    private fun launch(app: AppItem) {
        if (AppRepository.launch(context, app)) desktop.launched(app)
    }

    private fun saveAndLand(slots: List<DockSlot>, page: NativePage, landing: Int) {
        desktop.saveDock(slots) { view.route(page, landing) }
    }

    private fun activateQuickSetting(index: Int) {
        when (index) {
            0 -> {
                if (!openSettings(Settings.ACTION_HOME_SETTINGS)) openSettings(Settings.ACTION_SETTINGS)
                view.route(NativePage.Home)
            }
            1 -> {
                openSettings(Settings.ACTION_SETTINGS)
                view.route(NativePage.Home)
            }
            2 -> {
                onRefreshApps()
                view.route(NativePage.Home)
            }
            3 -> {
                val installing = AppUpdateManager.state.value.stage == UpdateStage.Downloaded
                AppUpdateManager.onActivate()
                if (installing) view.route(NativePage.Home)
            }
            4 -> return desktop.openBlur()
            5 -> return desktop.openWallpaper()
            6 -> return desktop.openClock()
            7 -> return desktop.openManagement()
        }
        view.resumeInput()
    }

    private fun openSettings(action: String): Boolean = runCatching {
        context.startActivity(Intent(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }.isSuccess
}
