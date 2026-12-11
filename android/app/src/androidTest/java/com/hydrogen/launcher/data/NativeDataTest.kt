package com.hydrogen.launcher.data

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.SharedPreferences
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.UUID
import java.util.zip.CRC32
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream

class NativeDataTest {
    @Test
    fun catalogueReusesItsIndexUntilRefresh() = runBlocking {
        sandbox().use { context ->
            val width = 240
            val resources = "catalogue"
            val scanned = AppRepository.load(context, width, resources, refresh = true)
            assertTrue("A device needs at least one launchable app", scanned.isNotEmpty())

            val index = File(context.cacheDir, "launcher-apps.json")
            val contents = JSONObject(index.readText())
            val cachedLabel = "${scanned.first().label} · 缓存"
            contents.getJSONArray("apps").getJSONObject(0).put("label", cachedLabel)
            index.writeText(contents.toString())

            val cached = AppRepository.load(context, width, resources, refresh = false)
            assertEquals(scanned.map(AppItem::packageName), cached.map(AppItem::packageName))
            assertEquals(cachedLabel, cached.first().label)

            val refreshed = AppRepository.load(context, width, resources, refresh = true)
            assertEquals(scanned.associate { it.packageName to it.label }, refreshed.associate { it.packageName to it.label })
        }
    }

    @Test
    fun catalogueIncludesAppsWithOnlyAnInfoEntry() = runBlocking {
        sandbox().use { context ->
            val fixture = ComponentName(InstrumentationRegistry.getInstrumentation().context, InfoOnlyActivity::class.java)
            val android = AndroidData(context)
            assertTrue(android.query(Intent.CATEGORY_INFO).any { it.activityInfo?.name == fixture.className })
            for (category in listOf(Intent.CATEGORY_LAUNCHER, Intent.CATEGORY_LEANBACK_LAUNCHER)) {
                assertFalse(android.query(category).any { it.activityInfo?.packageName == fixture.packageName })
            }

            for (refresh in listOf(true, false)) {
                val apps = AppRepository.load(context, 240, "info-only", refresh)
                val matching = apps.filter { it.packageName == fixture.packageName }
                assertEquals("Expected one app for the INFO-only package", 1, matching.size)
                val intent = matching.single().launchIntent
                assertEquals(fixture, intent.component)
                assertEquals(setOf(Intent.CATEGORY_INFO), intent.categories)
            }
        }
    }

    @Test
    fun automaticDockRanksAppsAndCountsOnlySuccessfulLaunches() {
        sandbox().use { context ->
            val alpha = AppItem("Alpha", "test.alpha", Intent("test.alpha"), null)
            val beta = AppItem("Beta", "test.beta", Intent("test.beta"), null)
            val settings = AppItem("Settings", "com.android.settings", Intent(), null)
            val apps = listOf(alpha, beta, settings)
            val counts = context.getSharedPreferences("launch_stats", Context.MODE_PRIVATE)
            counts.edit().putInt(beta.packageName, 13).putInt(settings.packageName, 100).commit()
            val alphaSlot = DockSlot.AppEntry(alpha.packageName)
            val betaSlot = DockSlot.AppEntry(beta.packageName)
            assertEquals(listOf(DockSlot.Library, betaSlot, alphaSlot, DockSlot.Settings),
                AppRepository.defaultDock(context, apps))
            assertTrue(NativeData.launch(AndroidData(context), beta))
            assertEquals(beta.launchIntent, context.started)
            assertEquals(14, counts.getInt(beta.packageName, 0))
            context.rejectLaunch = true
            assertFalse(NativeData.launch(AndroidData(context), beta))
            assertEquals(14, counts.getInt(beta.packageName, 0))
        }
    }

    @Test
    fun desktopSettingsRoundTripWithImagesAndMissingAppsInOneBackup() {
        sandbox().use { context ->
            val source = File(context.cacheDir, "portrait.png")
            val bitmap = Bitmap.createBitmap(300, 600, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.GREEN) }
            source.outputStream().use { assertTrue(bitmap.compress(Bitmap.CompressFormat.PNG, 100, it)) }
            bitmap.recycle()
            val art = ArtworkStore(context)
            val wallpaper = art.decodeDocument(Uri.fromFile(source), cover = false)
            val cover = art.decodeDocument(Uri.fromFile(source), cover = true)
            assertEquals(300 to 600, wallpaper.width to wallpaper.height)
            assertEquals(640 to 384, cover.width to cover.height)
            val photoId = art.save(wallpaper)
            val coverId = art.save(cover)
            wallpaper.recycle()
            cover.recycle()

            val family = listOf(DockSlot.Settings, DockSlot.Library, DockSlot.AppEntry("test.missing"))
            val store = DesktopStore(context)
            assertEquals(DesktopConfig(), store.load())
            val alpha = AppItem("Alpha", "test.alpha", Intent(), null)
            val beta = AppItem("Beta", "test.beta", Intent(), null)
            val gamma = AppItem("Gamma", "test.gamma", Intent(), null)
            val restoredConfiguration = DesktopConfig(wallpaper = photoId, idleSeconds = 30, darkClock = true,
                hidden = setOf(alpha.packageName), recentFirst = true, scene = DockScene.Games,
                docks = mapOf(DockScene.Family to family,
                    DockScene.Games to listOf(DockSlot.Library, DockSlot.AppEntry(beta.packageName))),
                covers = mapOf(beta.packageName to coverId), blurMode = BlurMode.Approximate)
            store.save(restoredConfiguration)
            assertEquals(restoredConfiguration, store.load())
            store.recordLaunch(gamma.packageName, store.recent())
            assertEquals(listOf(gamma, beta), restoredConfiguration.library(listOf(alpha, beta, gamma), store.recent()))

            val archive = File(context.cacheDir, "desk.zip")
            val backup = DesktopBackup(context, store, art)
            backup.export(Uri.fromFile(archive), restoredConfiguration)
            ZipFile(archive).use { zip ->
                val entries = zip.entries().toList()
                assertEquals(setOf("desktop.json", "art/$photoId.jpg", "art/$coverId.jpg"),
                    entries.map { it.name }.toSet())
                assertTrue(entries.all { it.method == ZipEntry.STORED })
            }
            store.save(DesktopConfig())
            art.prune(emptySet())
            val restored = backup.restore(Uri.fromFile(archive))
            assertEquals(restoredConfiguration, restored.copy(wallpaper = photoId, covers = mapOf(beta.packageName to coverId)))
            assertEquals(restored, store.load())
            assertTrue(restored.artworkIds().all { art.file(it).isFile })
            val dock = restored.copy(scene = DockScene.Family)
            val apps = LauncherApps(listOf(alpha, beta, gamma), listOf(DockSlot.Library))
            assertEquals(family.take(2), dock.dock(apps))
            val missing = AppItem("Missing", "test.missing", Intent(), null)
            assertEquals(family, dock.dock(apps.copy(items = apps.items + missing)))

            val settings = restored.encode().toByteArray()
            ZipOutputStream(archive.outputStream()).use { zip ->
                zip.putNextEntry(ZipEntry("desktop.json").apply {
                    method = ZipEntry.STORED
                    size = settings.size.toLong()
                    crc = CRC32().apply { update(settings) }.value
                })
                zip.write(settings)
                zip.closeEntry()
            }
            assertThrows(IllegalArgumentException::class.java) { backup.restore(Uri.fromFile(archive)) }
            assertEquals(restored, store.load())
            assertTrue(restored.artworkIds().all { art.file(it).isFile })
        }
    }

    private class Sandbox(private val target: Context) : ContextWrapper(target), AutoCloseable {
        private val root = File(target.cacheDir, "native-data-${UUID.randomUUID()}").apply { mkdirs() }
        var started: Intent? = null
        var rejectLaunch = false

        override fun getCacheDir(): File = File(root, "cache").apply { mkdirs() }
        override fun getFilesDir(): File = File(root, "files").apply { mkdirs() }
        override fun getSharedPreferences(name: String, mode: Int): SharedPreferences =
            target.getSharedPreferences("${root.name}-$name", mode)

        override fun startActivity(intent: Intent) {
            if (rejectLaunch) throw ActivityNotFoundException()
            started = intent
        }

        override fun close() {
            listOf("launch_stats", "recent_apps").forEach {
                target.deleteSharedPreferences("${root.name}-$it")
            }
            root.deleteRecursively()
        }
    }

    private fun sandbox(): Sandbox = Sandbox(InstrumentationRegistry.getInstrumentation().targetContext)
}

class InfoOnlyActivity : Activity()
