package com.hydrogen.launcher.data

internal enum class DockScene(val id: String, val label: String) {
    Family("family", "家庭"), Movies("movies", "观影"), Games("games", "游戏"),
}

internal enum class BlurMode(val nativeId: Int, val label: String, val minSdk: Int) {
    Normal(1, "普通模糊效果", 31),
    Advanced(2, "高级模糊效果", 33),
    Approximate(0, "类模糊效果", 24);

    fun availableOn(sdk: Int) = sdk >= minSdk

    fun effectiveOn(sdk: Int) = when {
        availableOn(sdk) -> this
        this == Advanced && Normal.availableOn(sdk) -> Normal
        else -> Approximate
    }
}

/** Settings snapshot used by the Android UI. Rust evaluates and serializes it. */
internal data class DesktopConfig(
    val wallpaper: String = BuiltInWallpaper.Coast.id,
    val bingAutoUpdate: Boolean = true,
    val idleSeconds: Int = 75,
    val darkClock: Boolean = false,
    val hidden: Set<String> = emptySet(),
    val recentFirst: Boolean = false,
    val scene: DockScene = DockScene.Family,
    val docks: Map<DockScene, List<DockSlot>> = emptyMap(),
    val covers: Map<String, String> = emptyMap(),
    val blurMode: BlurMode = BlurMode.Advanced,
) {
    fun dock(apps: LauncherApps): List<DockSlot> =
        NativeDesktop.dock(fields(), apps.items.map { it.packageName }.toTypedArray(),
            apps.dockSlots.map(DockSlot::id).toTypedArray()).map(::dockSlot)

    fun library(items: List<AppItem>, recent: List<String>): List<AppItem> =
        NativeDesktop.library(fields(), items.map { it.packageName }.toTypedArray(), recent.toTypedArray())
            .map { items[it] }

    fun artworkIds(): Set<String> = NativeDesktop.artworkIds(fields()).toSet()

    fun referencedApps(): Set<String> = NativeDesktop.referencedApps(fields()).toSet()

    fun withArtworkIds(ids: Map<String, String>): DesktopConfig {
        val replacements = ids.entries.toList()
        return NativeDesktop.remapArtwork(fields(), replacements.map { it.key }.toTypedArray(),
            replacements.map { it.value }.toTypedArray()).config()
    }

    fun encode(): String = NativeDesktop.encode(fields())

    fun fields(): DesktopFields {
        fun slots(scene: DockScene) = docks[scene].orEmpty().map(DockSlot::id).toTypedArray()
        val media = covers.entries.toList()
        return DesktopFields(wallpaper, idleSeconds, darkClock, hidden.toTypedArray(), recentFirst, scene.id,
            slots(DockScene.Family), slots(DockScene.Movies), slots(DockScene.Games),
            media.map { it.key }.toTypedArray(), media.map { it.value }.toTypedArray(), blurMode.nativeId,
            bingAutoUpdate)
    }

    companion object {
        val idleChoices: List<Int> by lazy { NativeDesktop.idleChoices().toList() }

        fun decode(text: String): DesktopConfig = NativeDesktop.decode(text).config()
    }
}
