package com.hydrogen.launcher.data

import androidx.annotation.Keep

/** Android-facing settings fields exchanged with the Rust model. */
@Keep
internal class DesktopFields(
    @JvmField val wallpaper: String,
    @JvmField val idleSeconds: Int,
    @JvmField val darkClock: Boolean,
    @JvmField val hidden: Array<String>,
    @JvmField val recentFirst: Boolean,
    @JvmField val scene: String,
    @JvmField val family: Array<String>,
    @JvmField val movies: Array<String>,
    @JvmField val games: Array<String>,
    @JvmField val coverPackages: Array<String>,
    @JvmField val coverIds: Array<String>,
    @JvmField val blurMode: Int,
    @JvmField val bingAutoUpdate: Boolean,
) {
    fun config(): DesktopConfig = DesktopConfig(
        wallpaper = wallpaper,
        bingAutoUpdate = bingAutoUpdate,
        idleSeconds = idleSeconds,
        darkClock = darkClock,
        hidden = hidden.toSet(),
        recentFirst = recentFirst,
        scene = DockScene.entries.first { it.id == scene },
        docks = buildMap {
            if (family.isNotEmpty()) put(DockScene.Family, family.map(::dockSlot))
            if (movies.isNotEmpty()) put(DockScene.Movies, movies.map(::dockSlot))
            if (games.isNotEmpty()) put(DockScene.Games, games.map(::dockSlot))
        },
        covers = coverPackages.zip(coverIds).toMap(),
        blurMode = BlurMode.entries.first { it.nativeId == blurMode },
    )
}

@Keep
internal object NativeDesktop {
    init { System.loadLibrary("hydrogen") }

    external fun encode(config: DesktopFields): String
    external fun decode(text: String): DesktopFields
    external fun dock(config: DesktopFields, installed: Array<String>, fallback: Array<String>): Array<String>
    external fun library(config: DesktopFields, apps: Array<String>, recent: Array<String>): IntArray
    external fun artworkIds(config: DesktopFields): Array<String>
    external fun referencedApps(config: DesktopFields): Array<String>
    external fun remapArtwork(config: DesktopFields, oldIds: Array<String>, newIds: Array<String>): DesktopFields
    external fun recordLaunch(name: String, recent: Array<String>): Array<String>
    external fun isArtworkId(id: String): Boolean
    external fun idleChoices(): IntArray
    external fun archiveLimit(): Long
    external fun exportBackup(config: DesktopFields, destination: String, artwork: String)
    external fun restoreBackup(source: String, staging: String): DesktopFields
}
