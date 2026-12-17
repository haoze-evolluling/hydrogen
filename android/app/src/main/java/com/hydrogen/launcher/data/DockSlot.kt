package com.hydrogen.launcher.data

/** One slot of the home Dock: a built-in screen or an app identified by package. */
sealed interface DockSlot {
    data object Library : DockSlot
    data object Settings : DockSlot
    data class AppEntry(val packageName: String) : DockSlot

    companion object {
        /** Must match Rust `desktop.rs::MAX_DOCK_SLOTS`. */
        internal const val MAX = 8
    }
}

internal fun DockSlot.id(): String = when (this) {
    DockSlot.Library -> "library"
    DockSlot.Settings -> "settings"
    is DockSlot.AppEntry -> "app:$packageName"
}

internal fun dockSlot(value: String): DockSlot = when (value) {
    "library" -> DockSlot.Library
    "settings" -> DockSlot.Settings
    else -> DockSlot.AppEntry(value.removePrefix("app:"))
}
