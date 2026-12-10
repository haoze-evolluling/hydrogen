package com.hydrogen.launcher.data

import android.content.Context
import android.net.Uri
import java.io.File
import java.io.IOException
import java.util.UUID

internal class DesktopBackup(
    private val context: Context,
    private val store: DesktopStore,
    private val artwork: ArtworkStore,
) {
    fun export(uri: Uri, config: DesktopConfig) {
        val archive = File.createTempFile("desk-", ".zip", context.cacheDir)
        try {
            NativeDesktop.exportBackup(config.fields(), archive.path, artwork.directory.path)
            val output = context.contentResolver.openOutputStream(uri, "wt") ?: throw IOException("Backup unavailable")
            output.use { stream -> archive.inputStream().use { it.copyTo(stream) } }
        } finally {
            archive.delete()
        }
    }

    fun restore(uri: Uri): DesktopConfig {
        val archive = File.createTempFile("desk-", ".zip", context.cacheDir)
        val staging = File(context.cacheDir, "desk-art-${UUID.randomUUID()}")
        val installed = mutableMapOf<String, String>()
        var committed = false
        try {
            check(staging.mkdir()) { "Cannot stage artwork" }
            val input = context.contentResolver.openInputStream(uri) ?: throw IOException("Backup unavailable")
            input.use { stream ->
                archive.outputStream().use { stream.copyBounded(it, NativeDesktop.archiveLimit()) }
            }
            val config = NativeDesktop.restoreBackup(archive.path, staging.path).config()
            val covers = config.covers.values.toSet()
            for (id in config.artworkIds()) {
                installed[id] = artwork.importFile(File(staging, "$id.jpg"), id in covers)
            }
            val restored = config.withArtworkIds(installed)
            store.save(restored)
            committed = true
            return restored
        } finally {
            archive.delete()
            staging.deleteRecursively()
            if (!committed) installed.values.forEach { artwork.file(it).delete() }
        }
    }
}
