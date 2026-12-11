package com.hydrogen.launcher.render

import com.hydrogen.launcher.BuildConfig
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.BlurMode
import com.hydrogen.launcher.data.DockSlot
import com.hydrogen.launcher.data.LauncherApps
import com.hydrogen.launcher.data.updater.UpdateStage
import com.hydrogen.launcher.data.updater.UpdateState
import java.util.Locale
import kotlin.math.roundToInt

internal sealed interface DockEntry {
    val label: String
    val slot: DockSlot

    data object Library : DockEntry {
        override val label = "应用"
        override val slot = DockSlot.Library
    }

    data object Settings : DockEntry {
        override val label = "设置"
        override val slot = DockSlot.Settings
    }

    data class AppEntry(val app: AppItem, val coverPath: String? = null) : DockEntry {
        override val label get() = app.label
        override val slot get() = DockSlot.AppEntry(app.packageName)
    }
}

internal class NativeSnapshot(
    val apps: LauncherApps?,
    previous: NativeSnapshot? = null,
    visibleItems: List<AppItem> = apps?.items.orEmpty(),
    coverPaths: Map<String, String> = emptyMap(),
) {
    val library: List<DockEntry.AppEntry>
    val dock: List<DockEntry>
    val choices: List<DockEntry>

    init {
        val byPackage = apps?.items.orEmpty().associate {
            it.packageName to DockEntry.AppEntry(it, coverPaths[it.packageName])
        }
        library = visibleItems.mapNotNull { byPackage[it.packageName] }.reuse(previous?.library)

        val slots = apps?.dockSlots.orEmpty()
        dock = buildList<DockEntry> {
            slots.forEach { slot ->
                when (slot) {
                    DockSlot.Library -> add(DockEntry.Library)
                    DockSlot.Settings -> add(DockEntry.Settings)
                    is DockSlot.AppEntry -> byPackage[slot.packageName]?.let(::add)
                }
            }
        }.reuse(previous?.dock)
        choices = buildList<DockEntry> {
            val docked = slots.mapNotNull { (it as? DockSlot.AppEntry)?.packageName }.toSet()
            if (DockSlot.Library !in slots) add(DockEntry.Library)
            if (DockSlot.Settings !in slots) add(DockEntry.Settings)
            library.filterTo(this) { it.app.packageName !in docked }
        }.reuse(previous?.choices)
    }

    private fun <T> List<T>.reuse(old: List<T>?): List<T> = if (old != null && this == old) old else this
}

internal data class NativeSettings(val strings: List<String>, val stage: Int, val progress: Float)

internal fun nativeSettings(default: Boolean, blurMode: BlurMode, update: UpdateState,
                            desktopDetails: List<String>): NativeSettings = NativeSettings(
    listOf(BuildConfig.VERSION_NAME, if (default) "已启用" else "未设置", "Android 设置", "重新扫描应用",
        when (update.stage) {
            UpdateStage.Idle -> "v${BuildConfig.VERSION_NAME}"
            UpdateStage.Checking -> "检查中…"
            UpdateStage.UpToDate -> "已是最新"
            UpdateStage.Available -> "发现 v${update.info?.version.orEmpty()}"
            UpdateStage.Downloading -> "下载中 ${(update.progress * 100).roundToInt()}%"
            UpdateStage.Downloaded -> "点击安装"
            UpdateStage.Failed -> "检查失败"
        }, blurMode.label, updateDetail(update), update.message.orEmpty(),
        firstNoteLine(update.info?.releaseNotes.orEmpty())) + desktopDetails, update.stage.ordinal, update.progress,
)

private fun updateDetail(state: UpdateState): String = when (state.stage) {
    UpdateStage.Checking -> "正在连接 GitHub 检查最新版本…"
    UpdateStage.UpToDate -> "已是最新版本 · v${BuildConfig.VERSION_NAME}"
    UpdateStage.Available ->
        "发现新版本 v${state.info?.version.orEmpty()}（当前 v${BuildConfig.VERSION_NAME}）· 按 OK 下载"
    UpdateStage.Downloading -> when {
        state.totalBytes > 0L -> "正在下载更新包 ${(state.progress * 100).roundToInt()}%"
        state.downloadedBytes > 0L -> "正在下载更新包 · 已下载 ${formatBytes(state.downloadedBytes)}"
        else -> "正在下载更新包…"
    }
    UpdateStage.Downloaded ->
        "更新包已下载（${formatBytes(state.downloadedBytes)}）· 按 OK 打开系统安装器"
    UpdateStage.Failed -> state.message ?: "检查更新失败"
    UpdateStage.Idle -> ""
}

private fun formatBytes(bytes: Long): String = when {
    bytes >= 1024L * 1024L -> String.format(Locale.US, "%.1f MB", bytes / (1024f * 1024f))
    bytes >= 1024L -> "${bytes / 1024L} KB"
    else -> "$bytes B"
}

/** The first readable line of a release body, stripped of the usual Markdown prefix marks. */
private fun firstNoteLine(notes: String): String =
    notes.lineSequence()
        .map { it.trim().trimStart('#', '-', '*', '>', ' ').replace("**", "").trim() }
        .firstOrNull { it.isNotEmpty() && !it.startsWith("```") }
        .orEmpty()
