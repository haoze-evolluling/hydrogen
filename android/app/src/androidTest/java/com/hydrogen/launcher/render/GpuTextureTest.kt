package com.hydrogen.launcher.render

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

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
