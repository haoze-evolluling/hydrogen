package com.hydrogen.launcher.data

import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.ApplicationInfo
import android.content.pm.ResolveInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Drawable
import android.util.AtomicFile
import androidx.annotation.Keep
import java.io.File
import java.io.IOException

/** Framework operations used by the native catalogue and stores. */
@Keep
internal class AndroidData(private val context: Context) {
    private val pm get() = context.packageManager
    val packageName: String get() = context.packageName
    val cachePath: String get() = context.cacheDir.absolutePath

    @Suppress("DEPRECATION")
    fun query(category: String): Array<ResolveInfo> =
        pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(category), 0).toTypedArray()

    fun label(info: ApplicationInfo): String? = runCatching { pm.getApplicationLabel(info).toString() }.getOrNull()
    fun banner(info: ApplicationInfo): Drawable? = runCatching { info.loadBanner(pm) }.getOrNull()
    fun icon(info: ApplicationInfo): Drawable = pm.getApplicationIcon(info)

    @Suppress("DEPRECATION")
    fun hasPackage(name: String): Boolean = runCatching { pm.getPackageInfo(name, 0) }.isSuccess

    fun launch(intent: Intent): Boolean = runCatching { context.startActivity(intent) }.isSuccess

    fun launchIntent(packageName: String, activity: String, category: String): Intent =
        Intent(Intent.ACTION_MAIN)
            .addCategory(category)
            .setPackage(packageName)
            .setClassName(packageName, activity)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    fun preferences(name: String): SharedPreferences = context.getSharedPreferences(name, Context.MODE_PRIVATE)
    fun lastModified(path: String): Long = File(path).lastModified()
    fun lowercase(text: String): String = text.lowercase()
    fun readAtomic(name: String): String? = runCatching {
        AtomicFile(File(context.cacheDir, name)).readFully().toString(Charsets.UTF_8)
    }.getOrNull()

    fun writeAtomic(name: String, contents: String) {
        try {
            AtomicFile(File(context.cacheDir, name)).writeAtomically { it.write(contents.toByteArray()) }
        } catch (_: IOException) {
            // A failed cache write does not affect the loaded app list.
        }
    }

    fun decodeAsset(name: String): Bitmap? = runCatching {
        context.assets.open(name).use { BitmapFactory.decodeStream(it) }
    }.getOrNull()
}
