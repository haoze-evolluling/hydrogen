package com.hydrogen.launcher.render

import android.view.Surface

/** JNI bridge used by the Phase 1 GPU infrastructure instrumented tests. */
internal object GpuPhaseOneNative {
    init { System.loadLibrary("hydrogen") }

    external fun nativeContextSelfTest(): String
    external fun nativeContextLifecycle(surface: Surface, width: Int, height: Int): String
    external fun nativeShaderSelfTest(): String
    external fun nativeTextureSelfTest(): String
    external fun nativeBatchReference(width: Int, height: Int): ByteArray?
    external fun nativeBatchWgpu(width: Int, height: Int): ByteArray?
}
