package com.hydrogen.launcher.render

/**
 * Shared wgpu off-screen harness for the instrumented renderer tests.
 *
 * Replaces the old pbuffer harness: createOffscreen() builds a GpuContext and a
 * readable target texture without any Surface, and readPixels() returns RGBA8
 * top-down values. The old glReadPixels bottom-up helper (`viewHeight - y - h`)
 * is gone: callers pass the same top-left rectangle they mean.
 */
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

    /** Red channel of a rectangle, the same probe the old `pixels` helper read. */
    fun redChannel(x: Int, y: Int, width: Int, height: Int): List<Int> {
        val data = bytes(x, y, width, height)
        return List(width * height) { data[it * 4].toInt() and 255 }
    }
}
