package com.hydrogen.launcher.data

import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException
import java.util.Locale
import javax.net.ssl.SSLException

/** Fetches Bing's daily wallpaper; the caller decodes and caches the image through [ArtworkStore]. */
internal object BingWallpaper {
    /** An expected failure whose message can be shown to the user as is. */
    class Failure(message: String, cause: Throwable? = null) : IOException(message, cause)

    /** How long a downloaded image stays current before the launcher looks for a newer one. */
    const val REFRESH_INTERVAL_MS = 6L * 60L * 60L * 1000L
    private const val ARCHIVE_URL = "https://www.bing.com/HPImageArchive.aspx?format=js&idx=0&n=1"
    private const val JSON_LIMIT = 256 * 1024
    private const val IMAGE_LIMIT = 20L * 1024 * 1024
    private const val CONNECT_TIMEOUT_MS = 15_000
    private const val READ_TIMEOUT_MS = 30_000
    private const val USER_AGENT = "Hydrogen-Launcher"

    /** Chinese systems use Bing China; everything else follows the international feed. */
    fun market(locale: Locale = Locale.getDefault()): String =
        if (locale.language == "zh") "zh-CN" else "en-US"

    /** Downloads today's image into [destination]; failures surface as user-facing [IOException]s. */
    fun download(destination: File): File = try {
        downloadImage(destination)
    } catch (error: UnknownHostException) {
        throw Failure("网络不可用，无法连接必应", error)
    } catch (error: SocketTimeoutException) {
        throw Failure("连接必应超时，请重试", error)
    } catch (error: SSLException) {
        throw Failure("无法安全连接必应，请检查网络", error)
    }

    private fun downloadImage(destination: File): File {
        val source = URL(imageUrl())
        if (source.protocol != "https") throw Failure("必应壁纸地址无效")
        val connection = open(source)
        try {
            val code = connection.responseCode
            if (code != HttpURLConnection.HTTP_OK) throw Failure("必应壁纸下载失败（HTTP $code）")
            var total = 0L
            connection.inputStream.use { input ->
                destination.outputStream().use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        total += read
                        if (total > IMAGE_LIMIT) throw Failure("必应壁纸文件过大")
                        output.write(buffer, 0, read)
                    }
                }
            }
            if (total == 0L) throw Failure("必应壁纸下载失败")
            return destination
        } finally {
            connection.disconnect()
        }
    }

    private fun imageUrl(): String {
        val connection = open(URL("$ARCHIVE_URL&mkt=${market()}"))
        val body = try {
            val code = connection.responseCode
            if (code != HttpURLConnection.HTTP_OK) throw Failure("必应壁纸服务异常（HTTP $code）")
            val builder = StringBuilder()
            connection.inputStream.bufferedReader(Charsets.UTF_8).use { reader ->
                val buffer = CharArray(8192)
                while (true) {
                    val read = reader.read(buffer)
                    if (read < 0) break
                    builder.append(buffer, 0, read)
                    if (builder.length > JSON_LIMIT) throw Failure("必应壁纸数据过大")
                }
            }
            builder.toString()
        } finally {
            connection.disconnect()
        }
        val path = try {
            JSONObject(body).getJSONArray("images").getJSONObject(0).getString("url")
        } catch (failure: JSONException) {
            throw Failure("必应壁纸数据无效", failure)
        }
        return if (path.startsWith("/")) "https://www.bing.com$path" else path
    }

    private fun open(url: URL): HttpURLConnection =
        (url.openConnection() as? HttpURLConnection)?.apply {
            instanceFollowRedirects = true
            connectTimeout = CONNECT_TIMEOUT_MS
            readTimeout = READ_TIMEOUT_MS
            setRequestProperty("User-Agent", USER_AGENT)
        } ?: throw Failure("必应壁纸地址无效")
}
