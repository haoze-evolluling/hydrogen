package com.hydrogen.launcher.render

import android.view.Surface

internal object GpuPhaseOneNative {
    init { System.loadLibrary("hydrogen") }

    external fun nativeContextSelfTest(): String
    external fun nativeContextLifecycle(surface: Surface, width: Int, height: Int): String
    external fun nativeShaderSelfTest(): String
    external fun nativeTextureSelfTest(): String
    external fun nativeBatchWgpu(width: Int, height: Int): ByteArray?
}
