package com.hydrogen.launcher.data

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorSpace
import android.graphics.Matrix
import android.media.ExifInterface
import android.net.Uri
import android.os.Build
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID
import kotlin.math.max
import kotlin.math.roundToInt

internal enum class BuiltInWallpaper(val id: String, val label: String, val asset: String?) {
    Coast("coast", "海岸列车", "wallpaper.webp"),
    Bing("bing", "必应每日壁纸", null);

    companion object {
        fun forId(id: String) = entries.firstOrNull { it.id == id }
    }
}

internal class ArtworkStore(private val context: Context) {
    val directory = File(context.filesDir, "desktop-art")
    private val bingFile: File get() = File(directory, "bing.jpg")

    fun file(id: String): File {
        require(isFileId(id))
        return File(directory, "$id.jpg")
    }

    fun loadWallpaper(id: String): Bitmap? {
        val builtIn = BuiltInWallpaper.forId(id)
        if (builtIn == BuiltInWallpaper.Bing) return bingWallpaper()
        return builtIn?.asset?.let { NativeData.asset(AndroidData(context), it) }
            ?: if (isFileId(id)) decodeSaved(file(id).path) else null
    }

    fun decodeDocument(uri: Uri, cover: Boolean): Bitmap {
        val source = File.createTempFile("image-", ".tmp", context.cacheDir)
        try {
            val input = context.contentResolver.openInputStream(uri) ?: throw IOException("Image unavailable")
            input.use { stream -> source.outputStream().use { stream.copyBounded(it, 48L * 1024 * 1024) } }
            return decodeImage(source, cover)
        } finally {
            source.delete()
        }
    }

    /** Decodes a downloaded file with the same limits as an imported wallpaper. */
    fun decodeWallpaper(file: File): Bitmap = decodeImage(file, cover = false)

    fun bingWallpaper(): Bitmap? = decodeSaved(bingFile.path)

    /** Milliseconds since the Bing image was saved, or [Long.MAX_VALUE] when there is none. */
    fun bingAge(): Long = if (bingFile.isFile) System.currentTimeMillis() - bingFile.lastModified() else Long.MAX_VALUE

    fun saveBing(bitmap: Bitmap) {
        ensureDirectory()
        val temp = File.createTempFile("bing-", ".part", directory)
        try {
            writeSynced(temp) { stream ->
                check(bitmap.compress(Bitmap.CompressFormat.JPEG, 92, stream)) { "Cannot encode artwork" }
            }
            if (!temp.renameTo(bingFile) && (!bingFile.delete() || !temp.renameTo(bingFile))) {
                throw IOException("Cannot save artwork")
            }
        } finally {
            temp.delete()
        }
    }

    private fun decodeImage(source: File, cover: Boolean): Bitmap {
        val bounds = bounds(source.path)
        require(bounds.outWidth > 0 && bounds.outHeight > 0) { "Unsupported image" }
        val limit = if (cover) CoverWidth else WallpaperLimit
        val largest = max(bounds.outWidth, bounds.outHeight)
        var sample = 1
        while (largest / sample > limit * 2 ||
            (bounds.outWidth / sample).toLong() * (bounds.outHeight / sample) > 8_000_000) sample *= 2
        var image = checkNotNull(BitmapFactory.decodeFile(source.path, bitmapOptions().apply {
            inSampleSize = sample
        }))
        fun replace(next: Bitmap) {
            if (next !== image) image.recycle()
            image = next
        }
        try {
            replace(orient(image, source))
            val width = image.width
            val height = image.height
            if (cover) {
                val cropWidth = minOf(width, (height.toLong() * 5 / 3).toInt()).coerceAtLeast(1)
                val cropHeight = minOf(height, (width.toLong() * 3 / 5).toInt()).coerceAtLeast(1)
                replace(Bitmap.createBitmap(image, (width - cropWidth) / 2, (height - cropHeight) / 2,
                    cropWidth, cropHeight))
                replace(Bitmap.createScaledBitmap(image, CoverWidth, CoverHeight, true))
            } else if (max(width, height) > limit) {
                val scale = limit.toDouble() / max(width, height)
                replace(Bitmap.createScaledBitmap(image, (width * scale).roundToInt().coerceAtLeast(1),
                    (height * scale).roundToInt().coerceAtLeast(1), true))
            }
            if (image.hasAlpha() || image.config != Bitmap.Config.ARGB_8888) {
                val opaque = Bitmap.createBitmap(image.width, image.height, Bitmap.Config.ARGB_8888)
                Canvas(opaque).apply {
                    drawColor(Color.BLACK)
                    drawBitmap(image, 0f, 0f, null)
                }
                opaque.setHasAlpha(false)
                replace(opaque)
            }
            return image
        } catch (failure: Exception) {
            image.recycle()
            throw failure
        }
    }

    fun save(bitmap: Bitmap): String = create { stream ->
        check(bitmap.compress(Bitmap.CompressFormat.JPEG, 94, stream)) { "Cannot encode artwork" }
    }

    fun importFile(source: File, cover: Boolean): String {
        val info = bounds(source.path)
        require(info.outMimeType == "image/jpeg" && info.outWidth in 1..WallpaperLimit &&
            info.outHeight in 1..WallpaperLimit)
        if (cover) require(info.outWidth == CoverWidth && info.outHeight == CoverHeight)
        checkNotNull(decodeSaved(source.path)).recycle()
        return create { stream -> source.inputStream().use { it.copyTo(stream) } }
    }

    fun prune(keep: Set<String>) {
        directory.listFiles()?.forEach { file ->
            val id = file.nameWithoutExtension
            if (file.extension == "jpg" && isFileId(id) && id !in keep) file.delete()
        }
    }

    private fun create(write: (OutputStream) -> Unit): String {
        ensureDirectory()
        val id = UUID.randomUUID().toString().replace("-", "")
        val target = file(id)
        try {
            writeSynced(target, write)
        } catch (failure: Exception) {
            target.delete()
            throw failure
        }
        return id
    }

    private fun ensureDirectory() {
        if (!directory.isDirectory && !directory.mkdirs() && !directory.isDirectory) {
            throw IOException("Cannot create artwork directory")
        }
    }

    private inline fun writeSynced(target: File, write: (OutputStream) -> Unit) {
        target.outputStream().use { stream ->
            write(stream)
            stream.fd.sync()
        }
    }

    private fun orient(bitmap: Bitmap, file: File): Bitmap {
        val orientation = runCatching {
            ExifInterface(file.path).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
        }.getOrDefault(ExifInterface.ORIENTATION_NORMAL)
        val matrix = Matrix()
        when (orientation) {
            ExifInterface.ORIENTATION_FLIP_HORIZONTAL -> matrix.setScale(-1f, 1f)
            ExifInterface.ORIENTATION_ROTATE_180 -> matrix.setRotate(180f)
            ExifInterface.ORIENTATION_FLIP_VERTICAL -> matrix.setScale(1f, -1f)
            ExifInterface.ORIENTATION_TRANSPOSE -> { matrix.setRotate(90f); matrix.postScale(-1f, 1f) }
            ExifInterface.ORIENTATION_ROTATE_90 -> matrix.setRotate(90f)
            ExifInterface.ORIENTATION_TRANSVERSE -> { matrix.setRotate(-90f); matrix.postScale(-1f, 1f) }
            ExifInterface.ORIENTATION_ROTATE_270 -> matrix.setRotate(-90f)
            else -> return bitmap
        }
        return Bitmap.createBitmap(bitmap, 0, 0, bitmap.width, bitmap.height, matrix, true)
    }

    companion object {
        private const val WallpaperLimit = 2048
        private const val CoverWidth = 640
        private const val CoverHeight = 384
        fun isFileId(value: String) = NativeDesktop.isArtworkId(value)

        private fun bounds(path: String) = BitmapFactory.Options().apply {
            inJustDecodeBounds = true
            BitmapFactory.decodeFile(path, this)
        }

        private fun bitmapOptions() = BitmapFactory.Options().apply {
            inPreferredConfig = Bitmap.Config.ARGB_8888
            if (Build.VERSION.SDK_INT >= 26) inPreferredColorSpace = ColorSpace.get(ColorSpace.Named.SRGB)
        }

        fun decodeSaved(path: String): Bitmap? = BitmapFactory.decodeFile(path, bitmapOptions())
    }
}

internal fun InputStream.copyBounded(output: OutputStream, limit: Long): Long {
    val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
    var bytes = 0L
    while (true) {
        val count = read(buffer)
        if (count < 0) return bytes
        bytes += count
        if (bytes > limit) throw IOException("File exceeds size limit")
        output.write(buffer, 0, count)
    }
}
