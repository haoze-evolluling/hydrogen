package com.hydrogen.launcher.data

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader.TileMode.CLAMP
import android.graphics.drawable.AdaptiveIconDrawable
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.os.Build
import androidx.annotation.Keep
import java.io.ByteArrayOutputStream

/** Android rasterization and PNG codecs for the native tile generator. */
@Keep
internal object AndroidTileCanvas {
    @JvmStatic fun bitmap(width: Int, height: Int): Bitmap =
        Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)

    @JvmStatic fun crop(bitmap: Bitmap, x: Int, y: Int, width: Int, height: Int): Bitmap =
        Bitmap.createBitmap(bitmap, x, y, width, height)

    @JvmStatic fun scale(bitmap: Bitmap, width: Int, height: Int): Bitmap =
        Bitmap.createScaledBitmap(bitmap, width, height, true)

    @JvmStatic fun drawableBitmap(drawable: Drawable): Bitmap? = (drawable as? BitmapDrawable)?.bitmap

    @JvmStatic fun adaptiveLayers(drawable: Drawable): Array<Drawable?>? =
        if (Build.VERSION.SDK_INT >= 26 && drawable is AdaptiveIconDrawable) {
            arrayOf(drawable.foreground, drawable.background)
        } else null

    @JvmStatic fun drawDrawable(target: Bitmap, drawable: Drawable, l: Int, t: Int, r: Int, b: Int) {
        drawable.setBounds(l, t, r, b)
        drawable.draw(Canvas(target))
    }

    @JvmStatic fun drawBitmap(
        target: Bitmap, source: Bitmap, l: Float, t: Float, r: Float, b: Float, clip: Path?,
    ) {
        val canvas = Canvas(target)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        if (clip == null) {
            canvas.drawBitmap(source, null, RectF(l, t, r, b), paint)
        } else {
            paint.shader = BitmapShader(source, CLAMP, CLAMP).apply {
                setLocalMatrix(Matrix().apply {
                    setScale((r - l) / source.width, (b - t) / source.height)
                    postTranslate(l, t)
                })
            }
            canvas.drawPath(clip, paint)
        }
    }

    @JvmStatic fun linear(
        target: Bitmap, x0: Float, y0: Float, x1: Float, y1: Float, start: Int, end: Int,
    ) {
        target.draw(LinearGradient(x0, y0, x1, y1, start, end, CLAMP))
    }

    @JvmStatic fun radial(target: Bitmap, x: Float, y: Float, radius: Float, start: Int, end: Int) {
        target.draw(RadialGradient(x, y, radius, start, end, CLAMP))
    }

    @JvmStatic fun mask(
        target: Bitmap, x0: Float, y0: Float, x1: Float, y1: Float, edge: Float,
    ) {
        target.draw(
            LinearGradient(x0, y0, x1, y1, intArrayOf(0, -0x1000000, -0x1000000, 0),
                floatArrayOf(0f, edge, 1f - edge, 1f), CLAMP),
            PorterDuffXfermode(PorterDuff.Mode.DST_IN),
        )
    }

    private fun Bitmap.draw(shader: android.graphics.Shader, mask: PorterDuffXfermode? = null) {
        Canvas(this).drawRect(0f, 0f, width.toFloat(), height.toFloat(), Paint().apply {
            this.shader = shader
            xfermode = mask
        })
    }

    @JvmStatic fun encodePng(bitmap: Bitmap): ByteArray? = ByteArrayOutputStream().let { stream ->
        if (bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream)) stream.toByteArray() else null
    }

    @JvmStatic fun decodePng(bytes: ByteArray): Bitmap? = BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
}
