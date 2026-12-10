package com.hydrogen.launcher.data

import android.graphics.Bitmap
import android.graphics.RectF
import androidx.annotation.Keep

/** The tile's background and optional parallax layer, placed in fractions of the tile. */
@Keep
class TileArt(
    val back: Bitmap,
    val fore: Bitmap?,
    val foreAt: RectF,
) {
    internal constructor(
        back: Bitmap, fore: Bitmap?, left: Float, top: Float, right: Float, bottom: Float,
    ) : this(back, fore, RectF(left, top, right, bottom))
}
