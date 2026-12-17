package com.hydrogen.launcher.data

import androidx.annotation.Keep

/**
 * Path of the cached tile artwork written by the catalogue loader. The renderer
 * decodes the bitmaps on demand for the visible rows, so the app list itself
 * never keeps a bitmap per installed app alive.
 */
@Keep
class TileArt(val path: String)
