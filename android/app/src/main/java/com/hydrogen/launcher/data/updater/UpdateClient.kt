package com.hydrogen.launcher.data.updater

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException

/**
 * Network side of the update flow, mirroring DITING's `UpdateApkDownloader`: a plain
 * HttpURLConnection with generous timeouts and a download that only replaces the previous package
 * once every byte has arrived.
 */
internal object UpdateClient {
    private const val RELEASE_URL =
        "https://api.github.com/repos/haoze-evolluling/hydrogen/releases/latest"
    private const val CONNECT_TIMEOUT_MS = 15_000
    private const val READ_TIMEOUT_MS = 30_000
    private const val PROGRESS_STEP_BYTES = 256L * 1024L
    private const val BODY_LIMIT_BYTES = 512 * 1024
    private const val USER_AGENT = "Hydrogen-Launcher"

    /**
     * Reads a response body in chunks and gives up past [BODY_LIMIT_BYTES], so a misbehaving server
     * cannot stream an unbounded body into memory.
     */
    private fun readBounded(input: InputStream, limit: Int = BODY_LIMIT_BYTES): String? {
        val body = ByteArrayOutputStream()
        val buffer = ByteArray(16 * 1024)
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            if (body.size() + read > limit) return null
            body.write(buffer, 0, read)
        }
        return body.toString(Charsets.UTF_8.name())
    }

    fun fetchLatest(currentVersion: String): ReleaseLookup {
        val connection = try {
            (URL(RELEASE_URL).openConnection() as? HttpURLConnection)
        } catch (error: IOException) {
            null
        } ?: return ReleaseLookup.Failed("无法连接 GitHub 检查更新")
        return try {
            connection.connectTimeout = CONNECT_TIMEOUT_MS
            connection.readTimeout = READ_TIMEOUT_MS
            connection.instanceFollowRedirects = true
            connection.setRequestProperty("Accept", "application/vnd.github+json")
            connection.setRequestProperty("User-Agent", USER_AGENT)
            val code = connection.responseCode
            when {
                code == HttpURLConnection.HTTP_OK -> {
                    val payload = connection.inputStream.use { readBounded(it) }
                    if (payload == null) {
                        ReleaseLookup.Failed("GitHub 响应过大")
                    } else {
                        ReleaseDocument.parseLatestRelease(payload, currentVersion)
                    }
                }
                code == HttpURLConnection.HTTP_NOT_FOUND ->
                    ReleaseLookup.Failed("GitHub 上暂无发布版本")
                code == HttpURLConnection.HTTP_FORBIDDEN -> {
                    val body = connection.errorStream
                        ?.use { readBounded(it) }
                        .orEmpty()
                    ReleaseLookup.Failed(
                        if (body.contains("rate limit", ignoreCase = true)) {
                            "GitHub 接口限流，请稍后重试"
                        } else {
                            "GitHub 拒绝访问（403）"
                        },
                    )
                }
                code >= 500 -> ReleaseLookup.Failed("GitHub 服务异常（HTTP $code）")
                else -> ReleaseLookup.Failed("检查更新失败（HTTP $code）")
            }
        } catch (error: UnknownHostException) {
            ReleaseLookup.Failed("网络不可用，无法连接 GitHub")
        } catch (error: SocketTimeoutException) {
            ReleaseLookup.Failed("连接 GitHub 超时，请重试")
        } catch (error: IOException) {
            ReleaseLookup.Failed("检查更新失败：${error.message ?: error.javaClass.simpleName}")
        } finally {
            connection.disconnect()
        }
    }

    /**
     * Streams the APK into a temp file beside the target and renames it only after the byte count
     * checks out, so a dropped connection never leaves a half package behind.
     */
    fun download(
        url: String,
        directory: File,
        fileName: String,
        onProgress: (downloaded: Long, total: Long) -> Unit,
    ): File {
        val source = URL(url)
        if (source.protocol != "https") {
            throw IOException("下载地址必须使用 HTTPS")
        }
        if (!directory.isDirectory && !directory.mkdirs()) {
            throw IOException("无法创建更新下载目录")
        }
        // A previous process may have died mid-download; its temp file is never resumable.
        directory.listFiles { file -> file.name.endsWith(".part") }
            ?.forEach { runCatching { it.delete() } }
        val target = File(directory, fileName)
        val temp = File.createTempFile(".update-", ".part", directory)
        var connection: HttpURLConnection? = null
        try {
            val http = source.openConnection() as? HttpURLConnection
                ?: throw IOException("下载地址必须使用 HTTPS")
            connection = http
            http.instanceFollowRedirects = true
            http.connectTimeout = CONNECT_TIMEOUT_MS
            http.readTimeout = READ_TIMEOUT_MS
            http.setRequestProperty("User-Agent", USER_AGENT)
            val code = http.responseCode
            if (code !in 200..299 || code == HttpURLConnection.HTTP_PARTIAL) {
                throw IOException("服务器返回 $code")
            }
            val total = http.contentLengthLong.takeIf { it > 0L } ?: -1L
            var downloaded = 0L
            var lastReported = 0L
            http.inputStream.use { input ->
                temp.outputStream().buffered().use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        output.write(buffer, 0, read)
                        downloaded += read
                        if (downloaded - lastReported >= PROGRESS_STEP_BYTES) {
                            lastReported = downloaded
                            onProgress(downloaded, total)
                        }
                    }
                }
            }
            if (downloaded == 0L || (total > 0L && downloaded != total)) {
                throw IOException("安装包下载不完整，请重试")
            }
            // Both files live in the same directory; a rename publishes the new package at once.
            if ((target.exists() && !target.delete()) || !temp.renameTo(target)) {
                throw IOException("无法保存更新包")
            }
            onProgress(downloaded, total)
            return target
        } finally {
            runCatching { connection?.disconnect() }
            runCatching { temp.delete() }
        }
    }
}
