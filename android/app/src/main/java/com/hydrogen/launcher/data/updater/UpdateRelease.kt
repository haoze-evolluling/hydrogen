package com.hydrogen.launcher.data.updater

import androidx.annotation.Keep

@Keep
internal data class UpdateInfo(
    val version: String,
    val downloadUrl: String,
    val fileName: String,
    val releaseNotes: String,
)

@Keep
internal sealed interface ReleaseLookup {
    @Keep
    data class Available(val info: UpdateInfo) : ReleaseLookup

    @Keep
    data object UpToDate : ReleaseLookup

    @Keep
    data class Failed(val message: String) : ReleaseLookup
}

@Keep
internal object ReleaseDocument {
    init { System.loadLibrary("hydrogen") }

    external fun parseLatestRelease(payload: String, currentVersion: String): ReleaseLookup
}
