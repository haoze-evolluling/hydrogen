package com.hydrogen.launcher.render

import android.graphics.Bitmap
import android.view.Surface
import androidx.annotation.Keep
import com.hydrogen.launcher.data.ArtworkStore

internal enum class NativePage { Home, Panel, Picker, Library, Menu, Options }
internal enum class HomeAction { None, Library, Settings, Activate, Edit, ReturnHome, LaunchApp, AppInfo,
    Quick, MoveLeft, MoveRight, Remove, Replace, Insert, Option, OptionsBack }

internal data class NativeOption(val label: String, val detail: String, val enabled: Boolean)
internal data class NativeOptions(
    val title: String,
    val rows: List<NativeOption>,
    val library: Boolean,
    val wallpaperPreview: Boolean,
    val cover: Bitmap?,
    val settingsDepth: Int = 0,
    val replace: Boolean = false,
) {
    fun upload(landing: Int = -1) = NativeBridge.options(title, rows.map { it.label }.toTypedArray(),
        rows.map { it.detail }.toTypedArray(), BooleanArray(rows.size) { rows[it].enabled },
        library, wallpaperPreview, cover, settingsDepth, landing, replace)
}

@Keep
internal class NativeTile(entry: DockEntry) {
    @JvmField val kind = when (entry) {
        DockEntry.Library -> 0
        DockEntry.Settings -> 1
        is DockEntry.AppEntry -> 2
    }
    @JvmField val label = entry.label
    @JvmField val initials = label.take(2)
    private val app = entry as? DockEntry.AppEntry
    @JvmField val key = app?.app?.packageName.orEmpty()
    @JvmField val coverPath = app?.coverPath.orEmpty()
    private val art = app?.app?.art
    @JvmField val back = art?.back
    @JvmField val fore = art?.fore
    @JvmField val at = art?.foreAt?.let { floatArrayOf(it.left, it.top, it.width(), it.height()) } ?: FloatArray(4)

    companion object {
        @JvmStatic fun decodeCover(path: String): Bitmap? = ArtworkStore.decodeSaved(path)
    }
}

/** All entry points run on the LauncherView's dedicated render thread. */
@Keep
internal object NativeBridge {
    init { System.loadLibrary("hydrogen") }

    const val STATIC_CLOCK = 1 shl 28

    external fun surfaceCreated(wallpaper: Bitmap, sdk: Int): Boolean
    external fun surfaceCreatedSurface(surface: Surface, width: Int, height: Int, sdk: Int): Boolean
    external fun surfaceChanged(width: Int, height: Int): Boolean
    external fun surfaceDestroyed()
    external fun createOffscreen(width: Int, height: Int, sdk: Int): Boolean
    external fun resetSceneState()
    external fun readPixels(x: Int, y: Int, width: Int, height: Int): ByteArray?
    external fun wallpaper(wallpaper: Bitmap, crossfade: Boolean): Boolean
    external fun ambient(seconds: Int, dark: Boolean)
    external fun options(title: String, labels: Array<String>, details: Array<String>, enabled: BooleanArray,
                         library: Boolean, wallpaperPreview: Boolean, cover: Bitmap?, settingsDepth: Int,
                         landing: Int, replace: Boolean)
    external fun dock(entries: Array<NativeTile>): Boolean
    external fun grid(entries: Array<NativeTile>, picker: Boolean, loaded: Boolean): Boolean
    external fun settings(strings: Array<String>, stage: Int, progress: Float)
    external fun currentPage(): Int
    external fun frame(rasterizer: TextRasterizer, width: Int, height: Int, density: Float,
                       blurMode: Int, hint: Boolean, now: Long): Int
    external fun clock(hour: Int, period: String, time: String, date: String, top: String)
    external fun changedText(rtl: Boolean)
    external fun layoutVersion(): Int
    external fun accessibilityNodes(): Array<HomeNode>
    external fun key(code: Int, action: Int, now: Long): Int
    external fun touch(action: Int, x: Float, y: Float, now: Long): Int
    external fun click(x: Float, y: Float, held: Boolean, now: Long): Int
    external fun page(page: Int, landing: Int, now: Long)
    external fun reset(now: Long): Int
    external fun resume(now: Long)
}
