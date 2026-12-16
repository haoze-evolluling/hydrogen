package com.hydrogen.launcher.render

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Phase 1 Task 5: TextureStore upload/readback, target attachment + sampling,
 * limit rejection and memory accounting.
 */
class GpuTextureTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val out = File(
        context.getExternalMediaDirs().firstOrNull() ?: context.getExternalFilesDir(null)!!,
        "additional_test_output",
    )

    @Test
    fun textureStoreRoundTripTargetAndMemory() {
        val result = GpuPhaseOneNative.nativeTextureSelfTest()
        out.mkdirs()
        File(out, "phase1-texture.txt").writeText(result)
        assertTrue(result, result.startsWith("RESULT=OK"))
    }
}

/** Phase 1 Task 6: WGSL module creation succeeds / broken WGSL returns None. */
class GpuShaderTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val out = File(
        context.getExternalMediaDirs().firstOrNull() ?: context.getExternalFilesDir(null)!!,
        "additional_test_output",
    )

    @Test
    fun wgslModuleCreationAndThemeConstsWork() {
        val result = GpuPhaseOneNative.nativeShaderSelfTest()
        out.mkdirs()
        File(out, "phase1-shader.txt").writeText(result)
        assertTrue(result, result.startsWith("RESULT=OK"))
    }
}
