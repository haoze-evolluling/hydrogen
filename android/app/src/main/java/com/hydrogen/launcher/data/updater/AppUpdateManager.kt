package com.hydrogen.launcher.data.updater

import android.content.Context
import android.content.Intent
import androidx.core.content.FileProvider
import com.hydrogen.launcher.BuildConfig
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException

internal enum class UpdateStage {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Downloaded,
    Failed,
}

internal data class UpdateState(
    val stage: UpdateStage = UpdateStage.Idle,
    val info: UpdateInfo? = null,
    val progress: Float = 0f,
    val downloadedBytes: Long = 0L,
    val totalBytes: Long = -1L,
    val message: String? = null,
)

/**
 * App-wide update flow: check the GitHub latest release, download the APK, then hand it to the
 * system installer. This is DITING's pipeline (checker, downloader and FileProvider hand-off)
 * brought in-process, since Hydrogen has no Flutter/Rust layer to bridge to.
 */
internal object AppUpdateManager {
    private const val UPDATE_DIR = "app-update"
    private const val PREFS = "app_update"
    private const val KEY_LAST_CHECK = "last_auto_check"
    private const val AUTO_CHECK_INTERVAL_MS = 6L * 60L * 60L * 1000L

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var appContext: Context? = null
    private var downloadedFile: File? = null
    private var checking = false
    private var downloading = false

    private val updateState = MutableStateFlow(UpdateState())
    val state = updateState.asStateFlow()

    fun attach(context: Context) {
        appContext = context.applicationContext
    }

    /** At most one silent check per six hours, so the panel can hint at a new build without popups. */
    fun startupCheck() {
        if (appContext == null) return
        if (checking || downloading || state.value.stage != UpdateStage.Idle) return
        val last = preferences()?.getLong(KEY_LAST_CHECK, 0L) ?: 0L
        if (System.currentTimeMillis() - last < AUTO_CHECK_INTERVAL_MS) return
        check()
    }

    /** OK on the update tile: check, then download, then hand over to the system installer. */
    fun onActivate() {
        when (state.value.stage) {
            UpdateStage.Idle, UpdateStage.UpToDate, UpdateStage.Failed -> check()
            UpdateStage.Available -> download()
            UpdateStage.Downloaded -> install()
            UpdateStage.Checking, UpdateStage.Downloading -> Unit
        }
    }

    private fun preferences() = appContext?.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun check() {
        if (checking || downloading) return
        checking = true
        updateState.value = UpdateState(stage = UpdateStage.Checking)
        scope.launch {
            try {
                val result = withContext(Dispatchers.IO) {
                    UpdateClient.fetchLatest(BuildConfig.VERSION_NAME)
                }
                updateState.value = when (result) {
                    is ReleaseLookup.Available ->
                        UpdateState(stage = UpdateStage.Available, info = result.info)
                    ReleaseLookup.UpToDate ->
                        UpdateState(stage = UpdateStage.UpToDate)
                    is ReleaseLookup.Failed ->
                        UpdateState(stage = UpdateStage.Failed, message = result.message)
                }
                // Only a completed lookup resets the timer; a network failure may retry on next start.
                if (result !is ReleaseLookup.Failed) {
                    preferences()?.edit()
                        ?.putLong(KEY_LAST_CHECK, System.currentTimeMillis())
                        ?.apply()
                }
            } catch (cancellation: CancellationException) {
                throw cancellation
            } catch (error: Exception) {
                updateState.value = UpdateState(
                    stage = UpdateStage.Failed,
                    message = "检查更新失败：${error.message ?: error.javaClass.simpleName}",
                )
            } finally {
                checking = false
            }
        }
    }

    private fun download() {
        val context = appContext ?: return
        val info = state.value.info ?: return
        if (downloading || checking) return
        downloading = true
        updateState.value = state.value.copy(
            stage = UpdateStage.Downloading,
            progress = 0f,
            downloadedBytes = 0L,
            totalBytes = -1L,
            message = null,
        )
        scope.launch {
            val result = runCatching {
                withContext(Dispatchers.IO) {
                    UpdateClient.download(
                        url = info.downloadUrl,
                        directory = File(context.filesDir, UPDATE_DIR),
                        fileName = "Hydrogen-v${safeName(info.version)}.apk",
                    ) { downloaded, total ->
                        scope.launch {
                            val current = state.value
                            if (current.stage == UpdateStage.Downloading) {
                                updateState.value = current.copy(
                                    progress = if (total > 0L) {
                                        (downloaded.toFloat() / total).coerceIn(0f, 1f)
                                    } else {
                                        0f
                                    },
                                    downloadedBytes = downloaded,
                                    totalBytes = total,
                                )
                            }
                        }
                    }
                }
            }
            downloading = false
            val file = result.getOrNull()
            if (file == null) {
                val error = result.exceptionOrNull()
                updateState.value = state.value.copy(
                    stage = UpdateStage.Available,
                    progress = 0f,
                    downloadedBytes = 0L,
                    totalBytes = -1L,
                    message = when (error) {
                        is IOException -> error.message ?: "下载更新失败"
                        null -> "下载更新失败"
                        else -> "下载更新失败：${error.message ?: error.javaClass.simpleName}"
                    },
                )
            } else {
                downloadedFile = file
                updateState.value = state.value.copy(
                    stage = UpdateStage.Downloaded,
                    progress = 1f,
                    downloadedBytes = file.length(),
                    totalBytes = file.length(),
                    message = null,
                )
            }
        }
    }

    private fun safeName(version: String): String =
        version.ifEmpty { "latest" }.replace(Regex("[^0-9A-Za-z._-]"), "_")

    private fun install() {
        val context = appContext ?: return
        val file = downloadedFile
        if (file == null) {
            updateState.value = state.value.copy(message = "更新包已丢失，请重新下载")
            return
        }
        val failure = openInstaller(context, file)
        if (failure != null) updateState.value = state.value.copy(message = failure)
    }

    /** Verifies the package belongs to Hydrogen, then opens the system installer over FileProvider. */
    @Suppress("DEPRECATION")
    private fun openInstaller(context: Context, file: File): String? {
        if (!file.exists()) return "更新包已丢失，请重新下载"
        val archive = runCatching {
            context.packageManager.getPackageArchiveInfo(file.absolutePath, 0)
        }.getOrNull()
        if (archive?.packageName != context.packageName) return "更新包校验失败，请重新下载"
        return runCatching {
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                file,
            )
            context.startActivity(
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(uri, "application/vnd.android.package-archive")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                },
            )
        }.exceptionOrNull()?.let { "无法调起系统安装器" }
    }
}
