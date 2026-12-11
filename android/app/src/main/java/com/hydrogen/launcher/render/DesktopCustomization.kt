package com.hydrogen.launcher.render

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.util.Log
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.net.toUri
import androidx.lifecycle.lifecycleScope
import com.hydrogen.launcher.data.AppItem
import com.hydrogen.launcher.data.ArtworkStore
import com.hydrogen.launcher.data.BingWallpaper
import com.hydrogen.launcher.data.BlurMode
import com.hydrogen.launcher.data.BuiltInWallpaper
import com.hydrogen.launcher.data.DesktopBackup
import com.hydrogen.launcher.data.DesktopConfig
import com.hydrogen.launcher.data.DesktopStore
import com.hydrogen.launcher.data.DockScene
import com.hydrogen.launcher.data.DockSlot
import com.hydrogen.launcher.data.LauncherApps
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal class DesktopCustomization(
    private val activity: ComponentActivity,
    private val view: LauncherView,
    savedState: Bundle?,
    private val apps: () -> LauncherApps?,
    private val onAppsChanged: () -> Unit,
    private val onSettingsChanged: () -> Unit,
) {
    private class Command(val row: NativeOption, val invoke: () -> Unit)
    private class Screen(val title: String, val rows: List<Command>, val wallpaper: Bitmap? = null,
                         val cover: Bitmap? = null)
    private class Panel(val screen: () -> Screen, var focus: Int, var replace: Boolean = false)
    private enum class Document { Wallpaper, Cover, Export, Restore }
    private data class Request(val kind: Document, val packageName: String = "", val label: String = "")

    private val store = DesktopStore(activity)
    private val artwork = ArtworkStore(activity)
    private val backup = DesktopBackup(activity, store, artwork)
    var config = store.load()
        private set
    var recentApps = store.recent()
        private set
    private val stack = ArrayDeque<Panel>()
    private var origin = NativePage.Panel
    private var originIndex = -1
    private var displayed: Screen? = null
    private var navigation = 0
    private var working = false
    private var bingRefreshing = false
    private var request = savedState?.getBundle("desktopRequest")?.let { data ->
        Document.entries.firstOrNull { it.name == data.getString("kind") }?.let {
            Request(it, data.getString("package").orEmpty(), data.getString("label").orEmpty())
        }
    }
    private val documents = activity.registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
        receiveDocument(result.data?.data?.takeIf { result.resultCode == Activity.RESULT_OK })
    }

    init {
        view.onOption = ::onOption
        applyAppearance()
    }

    fun details(): List<String> = listOf(wallpaperName(), idleText(config.idleSeconds), "${config.scene.label}场景")

    fun covers(): Map<String, String> = config.covers.mapValues { (_, id) -> artwork.file(id).path }

    fun saveState(out: Bundle) {
        request?.let {
            out.putBundle("desktopRequest", Bundle().apply {
                putString("kind", it.kind.name)
                putString("package", it.packageName)
                putString("label", it.label)
            })
        }
    }

    fun reset() {
        ++navigation
        stack.clear()
        request = null
        displayed = null
        applyAppearance()
    }

    fun launched(app: AppItem) {
        if (recentApps.firstOrNull() == app.packageName) return
        recentApps = store.recordLaunch(app.packageName, recentApps)
        if (config.recentFirst) onAppsChanged()
    }

    fun saveDock(slots: List<DockSlot>, finished: () -> Unit) = save(
        config.copy(docks = config.docks + (config.scene to slots)),
    ) { if (it) finished() }

    fun openBlur() = open(NativePage.Panel, 4, BlurMode.entries.indexOf(view.blurMode), ::blurSettings)
    fun openWallpaper() = open(NativePage.Panel, 5, screen = ::wallpapers)
    fun openClock() = open(NativePage.Panel, 6, screen = ::clock)
    fun openManagement() = open(NativePage.Panel, 7, screen = ::management)
    fun openApp(app: AppItem) = openApp(app.packageName, app.label)

    private fun openApp(packageName: String, label: String) =
        open(NativePage.Library, -1) { appMenu(packageName, label) }

    private fun open(page: NativePage, index: Int, focus: Int = 0, screen: () -> Screen) {
        stack.clear()
        origin = page
        originIndex = index
        push(focus = focus, screen = screen)
    }

    private fun push(focus: Int = 0, replace: Boolean = false, screen: () -> Screen) {
        ++navigation
        stack.addLast(Panel(screen, focus, replace))
        render()
    }

    private fun back() {
        ++navigation
        stack.removeLastOrNull()
        render()
    }

    private fun leave(page: NativePage) {
        reset()
        view.route(page)
    }

    private fun render() {
        val panel = stack.lastOrNull()
        displayed = panel?.screen?.invoke()
        applyAppearance()
        val screen = displayed
        if (panel == null || screen == null) {
            view.route(origin, originIndex)
        } else {
            view.showOptions(NativeOptions(screen.title, screen.rows.map { it.row }, origin == NativePage.Library,
                screen.wallpaper != null, screen.cover, if (origin == NativePage.Panel) stack.size else 0,
                panel.replace), panel.focus)
            panel.replace = false
        }
    }

    private fun applyAppearance() {
        view.wallpaper = WallpaperFrame(config.wallpaper, displayed?.wallpaper)
        view.ambientSettings = AmbientSettings(config.idleSeconds, config.darkClock)
        view.blurMode = config.blurMode.effectiveOn(Build.VERSION.SDK_INT)
    }

    private fun onOption(index: Int?) {
        if (index == null) return back()
        if (working) return view.resumeInput()
        val option = displayed?.rows?.getOrNull(index) ?: return view.resumeInput()
        stack.lastOrNull()?.focus = index
        option.invoke()
    }

    private fun row(label: String, detail: String = "", enabled: Boolean = true, action: () -> Unit) =
        Command(NativeOption(label, detail, enabled), action)

    private fun wallpaperName() = BuiltInWallpaper.forId(config.wallpaper)?.label ?: "本地图片"

    private fun blurSettings() = Screen("模糊效果", BlurMode.entries.map { mode ->
        val available = mode.availableOn(Build.VERSION.SDK_INT)
        val detail = when {
            !available -> if (mode == BlurMode.Normal) "需要 Android 12 或更高版本" else "需要 Android 13 或更高版本"
            mode == view.blurMode -> "当前"
            else -> ""
        }
        row(mode.label, detail, available) {
            if (config.blurMode == mode) back()
            else save(config.copy(blurMode = mode)) { if (it) back() }
        }
    })

    private fun wallpapers() = Screen("壁纸", buildList {
        add(row("导入本地图片", "从设备或 U 盘选图") { pick(Request(Document.Wallpaper)) })
        add(row("内置图集", wallpaperName()) { push { gallery() } })
        if (config.wallpaper == BuiltInWallpaper.Bing.id) {
            add(row("刷新必应壁纸", "获取今天的图片") { fetchBing() })
        }
        add(row("必应壁纸自动更新", if (config.bingAutoUpdate) "已开启" else "已关闭") {
            push(if (config.bingAutoUpdate) 0 else 1) { bingUpdates() }
        })
        if (config.wallpaper != BuiltInWallpaper.Coast.id) {
            add(row("恢复默认壁纸", BuiltInWallpaper.Coast.label) { previewBuiltIn(BuiltInWallpaper.Coast) })
        }
    })

    private fun bingUpdates() = Screen("必应壁纸自动更新", listOf(true, false).map { auto ->
        val label = if (auto) "每日自动更新" else "仅手动更新"
        row(label, if (config.bingAutoUpdate == auto) "当前" else "") {
            save(config.copy(bingAutoUpdate = auto)) { if (it) back() }
        }
    })

    private fun gallery() = Screen("内置图集", BuiltInWallpaper.entries.map { wallpaper ->
        val detail = when {
            wallpaper.id == config.wallpaper -> "当前壁纸"
            wallpaper == BuiltInWallpaper.Bing -> if (config.bingAutoUpdate) "每日自动更新" else "手动更新"
            else -> ""
        }
        row(wallpaper.label, detail) { previewBuiltIn(wallpaper) }
    })

    private fun previewBuiltIn(wallpaper: BuiltInWallpaper) {
        if (wallpaper == BuiltInWallpaper.Bing) return previewBing()
        perform("无法打开壁纸", { checkNotNull(artwork.loadWallpaper(wallpaper.id)) }) { image, here ->
            if (here) previewWallpaper(image, wallpaper)
        }
    }

    private fun previewBing() {
        if (artwork.bingAge() < BingWallpaper.REFRESH_INTERVAL_MS) {
            perform("无法打开壁纸", { checkNotNull(artwork.bingWallpaper()) }) { image, here ->
                if (here) previewWallpaper(image, BuiltInWallpaper.Bing)
            }
        } else {
            fetchBing()
        }
    }

    /** Replaces the gallery with a loading row until the download finishes. */
    private fun fetchBing() {
        if (working) return view.resumeInput()
        working = true
        push { Screen("必应每日壁纸", listOf(row("正在获取今天的必应壁纸…", enabled = false) {})) }
        val before = navigation
        activity.lifecycleScope.launch {
            val result = withContext(Dispatchers.IO) { runCatching { downloadBing() } }
            working = false
            if (before == navigation) {
                stack.removeLastOrNull()
                result.fold({ image -> previewWallpaper(image, BuiltInWallpaper.Bing, replace = true) }, { failure ->
                    Log.w("HydrogenDesktop", "Cannot fetch the Bing wallpaper", failure)
                    message((failure as? BingWallpaper.Failure)?.message ?: "无法获取必应壁纸")
                    render()
                })
            }
            view.resumeInput()
        }
    }

    private fun downloadBing(): Bitmap {
        val temp = File.createTempFile("bing-", ".jpg", activity.cacheDir)
        try {
            BingWallpaper.download(temp)
            return artwork.decodeWallpaper(temp)
        } finally {
            temp.delete()
        }
    }

    /** Runs in the background when Bing is the current wallpaper and its image is stale. */
    fun refreshWallpaperIfNeeded() {
        if (config.wallpaper != BuiltInWallpaper.Bing.id || !config.bingAutoUpdate) return
        if (bingRefreshing) return
        val age = artwork.bingAge()
        if (age < BingWallpaper.REFRESH_INTERVAL_MS) return
        val hadImage = age != Long.MAX_VALUE
        bingRefreshing = true
        activity.lifecycleScope.launch {
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val image = downloadBing()
                    try {
                        artwork.saveBing(image)
                    } finally {
                        image.recycle()
                    }
                }
            }
            bingRefreshing = false
            result.fold({
                if (config.wallpaper == BuiltInWallpaper.Bing.id) view.reloadWallpaper()
            }, { failure ->
                Log.w("HydrogenDesktop", "Cannot refresh the Bing wallpaper", failure)
                if (!hadImage && config.wallpaper == BuiltInWallpaper.Bing.id) {
                    message((failure as? BingWallpaper.Failure)?.message ?: "无法获取必应壁纸")
                }
            })
        }
    }

    private fun previewWallpaper(bitmap: Bitmap, builtIn: BuiltInWallpaper? = null, replace: Boolean = false) =
        push(replace = replace) {
            Screen("壁纸预览", listOf(
                row("应用壁纸", builtIn?.label.orEmpty()) {
                    save({
                        if (builtIn == BuiltInWallpaper.Bing) artwork.saveBing(bitmap)
                        config.copy(wallpaper = builtIn?.id ?: artwork.save(bitmap))
                    }, "壁纸已应用") {
                        if (it) back()
                    }
                },
                row("取消", action = ::back),
            ), wallpaper = bitmap)
        }

    private fun idleText(value: Int): String = when {
        value == 0 -> "手动开启"
        value % 60 == 0 -> "${value / 60} 分钟"
        else -> "$value 秒"
    }

    private fun clock() = Screen("待机时钟", listOf(
        row("闲置时间", idleText(config.idleSeconds)) {
            push(DesktopConfig.idleChoices.indexOf(config.idleSeconds)) {
                Screen("闲置时间", DesktopConfig.idleChoices.map { time ->
                    row(idleText(time), if (config.idleSeconds == time) "当前" else "") {
                        save(config.copy(idleSeconds = time)) { if (it) back() }
                    }
                })
            }
        },
        row("显示样式", clockStyle(config.darkClock)) {
            push(if (config.darkClock) 1 else 0) {
                Screen("显示样式", listOf(false, true).map { dark ->
                    row(clockStyle(dark), if (config.darkClock == dark) "当前" else "") {
                        save(config.copy(darkClock = dark)) { if (it) back() }
                    }
                })
            }
        },
    ))

    private fun clockStyle(dark: Boolean) = if (dark) "低亮度黑底时钟" else "壁纸时钟"

    private fun management() = Screen("桌面管理", listOf(
        row("应用库设置", sortLabel(config.recentFirst)) { push { library() } },
        row("Dock 场景", "当前 · ${config.scene.label}") { push(config.scene.ordinal) { scenes() } },
        row("备份与恢复") { push { transfer() } },
    ))

    private fun sortLabel(recent: Boolean) = if (recent) "最近打开" else "默认顺序"

    private fun library() = Screen("应用库设置", listOf(
        row("应用排序", sortLabel(config.recentFirst)) {
            push(if (config.recentFirst) 1 else 0) {
                Screen("应用排序", listOf(false, true).map { recent ->
                    row(sortLabel(recent), if (config.recentFirst == recent) "当前" else "") {
                        save(config.copy(recentFirst = recent)) { if (it) back() }
                    }
                })
            }
        },
        row("恢复隐藏应用", if (config.hidden.isEmpty()) "暂无隐藏应用" else "${config.hidden.size} 个应用",
            config.hidden.isNotEmpty()) { push { hiddenApps() } },
    ))

    private fun hiddenApps(): Screen {
        val labels = apps()?.items.orEmpty().associate { it.packageName to it.label }
        return Screen("恢复隐藏应用", config.hidden.sortedBy { labels[it] ?: it }.map { name ->
            row(labels[name] ?: name, if (name in labels) "恢复到应用库" else "尚未安装") {
                val next = config.copy(hidden = config.hidden - name)
                save(next, "应用已恢复") { here ->
                    if (here && next.hidden.isEmpty()) back()
                    else if (here) render()
                }
            }
        })
    }

    private fun appMenu(name: String, label: String) = Screen(label, buildList {
        add(row("应用信息") {
            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, "package:$name".toUri())
            if (runCatching { activity.startActivity(intent) }.isFailure) message("此设备无法打开应用信息")
            view.resumeInput()
        })
        add(row("更换封面", "预览 5:3 应用磁贴") { pick(Request(Document.Cover, name, label)) })
        if (name in config.covers) {
            add(row("恢复默认封面") { save(config.copy(covers = config.covers - name), "已恢复默认封面") })
        }
        add(row("从应用库隐藏") {
            save(config.copy(hidden = config.hidden + name), "应用已隐藏") { if (it) back() }
        })
        add(row("应用库设置") { push { library() } })
    })

    private fun previewCover(image: Bitmap, request: Request) = push {
        Screen("${request.label} · 封面预览", listOf(
            row("应用封面") {
                save({ config.copy(covers = config.covers + (request.packageName to artwork.save(image))) },
                    "封面已应用") { if (it) back() }
            },
            row("取消", action = ::back),
        ), cover = image)
    }

    private fun scenes() = Screen("Dock 场景", buildList {
        DockScene.entries.forEach { scene ->
            val status = if (scene in config.docks) "已保存排列" else "自动排列"
            add(row(scene.label, if (scene == config.scene) "当前 · $status" else status) {
                save(config.copy(scene = scene), "已切换到${scene.label}场景") { if (it) leave(NativePage.Home) }
            })
        }
        if (config.scene in config.docks) {
            add(row("恢复当前场景默认排列", config.scene.label) {
                save(config.copy(docks = config.docks - config.scene)) { if (it) leave(NativePage.Home) }
            })
        }
    })

    private fun transfer() = Screen("备份与恢复", listOf(
        row("导出配置", "保存为 ZIP") { pick(Request(Document.Export)) },
        row("恢复配置", "选择 Hydrogen 备份文件") { pick(Request(Document.Restore)) },
    ))

    private fun pick(next: Request) {
        request = next
        view.resumeInput()
        val image = next.kind == Document.Wallpaper || next.kind == Document.Cover
        val intent = when (next.kind) {
            Document.Wallpaper, Document.Cover -> Intent(Intent.ACTION_OPEN_DOCUMENT).setType("image/*")
            Document.Export -> Intent(Intent.ACTION_CREATE_DOCUMENT).setType("application/zip")
                .putExtra(Intent.EXTRA_TITLE, "Hydrogen-桌面.zip")
            Document.Restore -> Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*")
        }.addCategory(Intent.CATEGORY_OPENABLE)
        val opened = launchPicker(intent) || (image && launchPicker(Intent(Intent.ACTION_GET_CONTENT)
            .setType("image/*").addCategory(Intent.CATEGORY_OPENABLE)))
        if (!opened) {
            request = null
            message("此设备没有可用的文件选择器")
        }
    }

    private fun launchPicker(intent: Intent): Boolean = try {
        documents.launch(intent)
        true
    } catch (_: ActivityNotFoundException) {
        false
    } catch (_: SecurityException) {
        false
    }

    private fun receiveDocument(uri: Uri?) {
        val chosen = request ?: return
        request = null
        if (uri == null) return
        when (chosen.kind) {
            Document.Wallpaper, Document.Cover -> {
                val cover = chosen.kind == Document.Cover
                if (stack.isEmpty()) {
                    if (cover) openApp(chosen.packageName, chosen.label) else openWallpaper()
                }
                perform("无法读取所选图片", { artwork.decodeDocument(uri, cover) }) { image, here ->
                    if (here && cover) previewCover(image, chosen)
                    else if (here) previewWallpaper(image)
                }
            }
            Document.Export -> {
                val current = config
                perform("导出备份失败", { backup.export(uri, current) }) { _, _ -> message("备份已导出") }
            }
            Document.Restore -> {
                if (stack.isEmpty()) {
                    openManagement()
                    push { transfer() }
                }
                push {
                    Screen("恢复配置", listOf(
                        row("确认恢复", "替换当前壁纸、封面和桌面设置") { restore(uri) },
                        row("取消", action = ::back),
                    ))
                }
            }
        }
    }

    private fun restore(uri: Uri) {
        perform("无法恢复配置，请检查备份文件", {
            backup.restore(uri).also { artwork.prune(it.artworkIds()) }
        }) { restored, here ->
            publish(restored)
            val missing = apps()?.items?.mapTo(hashSetOf()) { it.packageName }
                ?.let { installed -> restored.referencedApps().count { it !in installed } } ?: 0
            message(if (missing == 0) "配置已恢复" else "配置已恢复 · $missing 个应用尚未安装")
            if (here) back()
        }
    }

    private fun save(next: DesktopConfig, notice: String? = null, done: (Boolean) -> Unit = { if (it) render() }) =
        save({ next }, notice, done)

    private fun save(next: () -> DesktopConfig, notice: String?, done: (Boolean) -> Unit) {
        val before = config
        perform("保存设置失败", {
            val updated = try {
                next().also(store::save)
            } catch (failure: Exception) {
                artwork.prune(before.artworkIds())
                throw failure
            }
            val previousArtworkIds = before.artworkIds()
            val updatedArtworkIds = updated.artworkIds()
            if (previousArtworkIds != updatedArtworkIds) artwork.prune(updatedArtworkIds)
            updated
        }) { saved, here ->
            publish(saved)
            notice?.let(::message)
            done(here)
        }
    }

    private fun publish(next: DesktopConfig) {
        val previous = config
        config = next
        applyAppearance()
        if (previous.docks[previous.scene] != next.docks[next.scene] || previous.hidden != next.hidden ||
            previous.recentFirst != next.recentFirst || previous.covers != next.covers) {
            onAppsChanged()
        }
        onSettingsChanged()
        refreshWallpaperIfNeeded()
    }

    private fun <T> perform(failureMessage: String, work: () -> T, done: (T, Boolean) -> Unit) {
        if (working) return view.resumeInput()
        val before = navigation
        working = true
        activity.lifecycleScope.launch {
            val result = withContext(Dispatchers.IO) { runCatching(work) }
            working = false
            result.fold({ done(it, before == navigation) }, { failure ->
                Log.w("HydrogenDesktop", failureMessage, failure)
                message(failureMessage)
            })
            view.resumeInput()
        }
    }

    private fun message(text: String) = Toast.makeText(activity, text, Toast.LENGTH_SHORT).show()
}
