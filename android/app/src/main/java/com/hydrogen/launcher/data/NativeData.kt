package com.hydrogen.launcher.data

import android.graphics.Bitmap
import androidx.annotation.Keep

@Keep
internal object NativeData {
    init {
        System.loadLibrary("hydrogen")
    }

    external fun load(
        android: AndroidData, width: Int, resources: String, refresh: Boolean, caller: Thread,
    ): Array<AppItem>

    external fun artworkWidthForViewport(width: Int, height: Int, density: Float): Int

    external fun launch(android: AndroidData, app: AppItem): Boolean
    external fun defaultDock(android: AndroidData, apps: Array<AppItem>): Array<String>
    external fun asset(android: AndroidData, name: String): Bitmap?
}
