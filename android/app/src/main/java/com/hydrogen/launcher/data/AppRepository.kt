package com.hydrogen.launcher.data

import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.annotation.Keep
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible

/** Published only after the art lookup has finished. An unreadable icon uses the tile's letter plate. */
@Keep
class AppItem(
    val label: String,
    val packageName: String,
    val launchIntent: Intent,
    val art: TileArt?,
)

data class LauncherApps(val items: List<AppItem>, val dockSlots: List<DockSlot>)

object AppRepository {
    suspend fun load(
        context: Context,
        width: Int,
        resourcesKey: String,
        refresh: Boolean,
    ): List<AppItem> = runInterruptible(Dispatchers.IO) {
        NativeData.load(AndroidData(context), width, resourcesKey, refresh, Thread.currentThread()).asList()
    }

    internal fun defaultDock(context: Context, apps: List<AppItem>): List<DockSlot> =
        NativeData.defaultDock(AndroidData(context), apps.toTypedArray()).map(::dockSlot)

    fun launch(context: Context, app: AppItem): Boolean {
        if (NativeData.launch(AndroidData(context), app)) return true
        Toast.makeText(context, "无法启动 ${app.label}", Toast.LENGTH_SHORT).show()
        return false
    }
}
