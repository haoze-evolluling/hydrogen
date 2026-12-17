package com.hydrogen.launcher.render

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.util.Locale
import kotlin.math.abs

/**
 * Phase 1 Task 7: the wgpu 2D batch pipeline must match the GLES 3.0 baseline
 * of a deterministic composition (gradient, rounded shape, band, rounded
 * clip, uv crop, multi-texture run switching) within the confirmed threshold:
 * mean absolute channel difference <= 1/255, max channel difference <= 3/255.
 */
class BatchParityTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val out = File(
        context.getExternalMediaDirs().firstOrNull() ?: context.getExternalFilesDir(null)!!,
        "additional_test_output",
    )

    @Test
    fun batchCompositionMatchesGlesReference() {
        val w = 240
        val h = 160
        // Frozen GLES 3.0 reference captured before the Phase 2 GL removal.
        val reference = InstrumentationRegistry.getInstrumentation().context.assets
            .open("phase1-batch-gles.rgba").use { it.readBytes() }
        val actual = GpuPhaseOneNative.nativeBatchWgpu(w, h)
        assertNotNull("wgpu batch output not produced", actual)
        assertEquals(w * h * 4, reference!!.size)
        assertEquals(reference.size, actual!!.size)

        var sum = 0L
        var max = 0
        var differing = 0
        var maxX = -1
        var maxY = -1
        for (i in reference.indices) {
            val d = abs((reference[i].toInt() and 255) - (actual[i].toInt() and 255))
            sum += d
            if (d > 0) differing++
            if (d > max) {
                max = d
                maxX = (i / 4) % w
                maxY = (i / 4) / w
            }
        }
        val channels = w * h * 4
        val mean = sum.toDouble() / channels
        fun pixel(data: ByteArray, x: Int, y: Int): String {
            val p = (y * w + x) * 4
            return "(${data[p].toInt() and 255},${data[p + 1].toInt() and 255},${data[p + 2].toInt() and 255},${data[p + 3].toInt() and 255})"
        }
        val samples = listOf(0 to 0, w / 2 to h / 2, 10 to 135, 200 to 120)
            .joinToString(" ") { (x, y) -> "($x,$y) ref=${pixel(reference, x, y)} wgpu=${pixel(actual, x, y)}" }
        val report = "size=${w}x$h\nchannels=$channels\nmeanAbsDiff=${String.format(Locale.ROOT, "%.4f", mean)}\n" +
            "maxChannelDiff=$max\nmaxAt=($maxX,$maxY)\ndifferingChannels=$differing\n" +
            "thresholdMean=1.0000\nthresholdMax=3\n$samples\n"
        out.mkdirs()
        File(out, "phase1-batch-parity.txt").writeText(report)
        File(out, "phase1-batch-gles.rgba").writeBytes(reference)
        File(out, "phase1-batch-wgpu.rgba").writeBytes(actual)
        assertTrue("mean absolute difference $mean > 1/255\n$report", mean <= 1.0)
        assertTrue("max channel difference $max > 3/255\n$report", max <= 3)
    }

}
