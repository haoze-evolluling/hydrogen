package com.hydrogen.launcher.render

import android.annotation.SuppressLint
import android.content.res.Resources
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import androidx.annotation.Keep
import androidx.core.graphics.PathParser
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.min

/** Called on a GL texture-cache miss. Android shapes the entire line, including fallback fonts and bidi. */
internal class TextRasterizer(private val resources: Resources) {
    @Keep
    fun rasterize(
        text: String, family: String?, sp: Float, weight: Int, argb: Int, tracking: Float, lineHeight: Float,
        shadowRadius: Float, shadowX: Float, shadowY: Float, shadowColor: Int, pageText: Boolean,
        maxWidth: Int, maxLines: Int, metrics: IntArray,
    ): Bitmap {
        fun px(value: Float) = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, value, resources.displayMetrics)
        // Use Android font hinting and whole-pixel advances for static text.
        val paint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
            density = resources.displayMetrics.density
            textSize = px(sp)
            color = argb
            val adjustment = if (Build.VERSION.SDK_INT >= 31) resources.configuration.fontWeightAdjustment else 0
            val resolvedWeight = if (adjustment == Configuration.FONT_WEIGHT_ADJUSTMENT_UNDEFINED) weight
                else (weight + adjustment).coerceIn(1, 1000)
            typeface = when {
                Build.VERSION.SDK_INT >= 28 -> {
                    val base = family?.let { Typeface.create(it, Typeface.NORMAL) } ?: Typeface.DEFAULT
                    Typeface.create(base, resolvedWeight, false)
                }
                family != null -> Typeface.create(family, if (weight >= 700) Typeface.BOLD else Typeface.NORMAL)
                else -> when (weight) {
                    300 -> Typeface.create("sans-serif-light", Typeface.NORMAL)
                    500, 600 -> Typeface.create("sans-serif-medium", Typeface.NORMAL)
                    700 -> Typeface.DEFAULT_BOLD
                    else -> Typeface.DEFAULT
                }
            }
            letterSpacing = px(tracking) / textSize
            textLocales = resources.configuration.locales
        }
        val lineBox = if (lineHeight > 0) ceil(px(lineHeight)).toInt() else 0
        // Shadow distances arrive in device pixels.
        val shadowExtent = maxOf(shadowRadius * 1.5f, shadowRadius + maxOf(abs(shadowX), abs(shadowY)))
        val pad = ceil(shadowExtent).toInt() + 1
        if (shadowRadius > 0f) {
            paint.setShadowLayer(shadowRadius, shadowX, shadowY, shadowColor)
        }
        val width = min(ceil(Layout.getDesiredWidth(text, paint)).toInt(), maxWidth).coerceAtLeast(1)
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, paint, width)
            .setIncludePad(false)
            .setAlignment(Layout.Alignment.ALIGN_NORMAL)
            .setEllipsize(TextUtils.TruncateAt.END)
            .setMaxLines(maxLines)
            .apply {
                if (lineBox > 0) setLineSpacing(maxOf(0f, lineBox - paint.fontSpacing), 1f)
                if (Build.VERSION.SDK_INT >= 28) setUseLineSpacingFromFallbacks(!pageText || lineBox > 0)
            }
            .build()
        metrics[0] = width
        metrics[1] = maxOf(layout.height, lineBox * layout.lineCount)
        metrics[2] = pad
        return Bitmap.createBitmap(width + 2 * pad, metrics[1] + 2 * pad, Bitmap.Config.ARGB_8888).also {
            val canvas = Canvas(it)
            canvas.translate(pad.toFloat(), pad + (metrics[1] - layout.height) / 2f)
            layout.draw(canvas)
        }
    }

    /** Rasterizes one Lucide path as a white alpha mask; the batch vertex color supplies the tint. */
    @SuppressLint("RestrictedApi")
    @Keep
    fun rasterizeIcon(pathData: String, viewBox: Float, strokeWidth: Float, sizePx: Int): Bitmap {
        val size = sizePx.coerceAtLeast(1)
        val path = PathParser.createPathFromPathData(pathData)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.WHITE
            if (strokeWidth > 0f) {
                style = Paint.Style.STROKE
                this.strokeWidth = strokeWidth
                strokeCap = Paint.Cap.ROUND
                strokeJoin = Paint.Join.ROUND
            } else {
                style = Paint.Style.FILL
            }
        }
        return Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888).also {
            val canvas = Canvas(it)
            val scale = size / viewBox
            canvas.scale(scale, scale)
            canvas.drawPath(path, paint)
        }
    }
}
