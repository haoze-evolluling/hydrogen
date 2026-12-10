package com.hydrogen.launcher.data

import android.content.Context
import android.util.AtomicFile
import android.util.Log
import java.io.File
import java.io.FileNotFoundException

internal class DesktopStore(context: Context) {
    private val file = AtomicFile(File(context.filesDir, FILE_NAME))
    private val history = context.getSharedPreferences("recent_apps", Context.MODE_PRIVATE)

    fun load(): DesktopConfig = try {
        DesktopConfig.decode(file.readFully().toString(Charsets.UTF_8))
    } catch (_: FileNotFoundException) {
        DesktopConfig()
    } catch (failure: Exception) {
        Log.w("HydrogenDesktop", "Cannot read desktop settings", failure)
        DesktopConfig()
    }

    fun save(config: DesktopConfig) {
        val data = config.encode().toByteArray()
        file.writeAtomically { output ->
            output.write(data)
            output.fd.sync()
        }
    }

    fun recent(): List<String> = history.getString("packages", null)?.lines().orEmpty()

    fun recordLaunch(name: String, recent: List<String>): List<String> =
        NativeDesktop.recordLaunch(name, recent.toTypedArray()).asList().also {
            history.edit().putString("packages", it.joinToString("\n")).apply()
        }

    companion object {
        const val FILE_NAME = "desktop.json"
    }
}
