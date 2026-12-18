package com.hydrogen.launcher.render

internal object GpuTestHarness {
    fun <T> withOffscreen(width: Int, height: Int, sdk: Int = 33, block: () -> T): T {
        check(NativeBridge.createOffscreen(width, height, sdk)) {
            "createOffscreen($width, $height, $sdk) failed"
        }
        try {
            return block()
        } finally {
            NativeBridge.surfaceDestroyed()
        }
    }

    fun bytes(x: Int, y: Int, width: Int, height: Int): ByteArray =
        checkNotNull(NativeBridge.readPixels(x, y, width, height)) {
            "readPixels($x, $y, $width, $height) returned null"
        }

    fun redChannel(x: Int, y: Int, width: Int, height: Int): List<Int> {
        val data = bytes(x, y, width, height)
        return List(width * height) { data[it * 4].toInt() and 255 }
    }
}
