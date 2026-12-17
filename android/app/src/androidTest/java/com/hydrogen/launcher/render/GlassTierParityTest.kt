package com.hydrogen.launcher.render

import org.junit.Test

/**
 * Phase 2 glass tier matrix: the same 42 reference scenes captured at sdk 24,
 * 32 and 33 must match the tier the old renderer chose for that sdk
 * (24: everything approximate, 32: advanced degrades to normal, 33: all tiers).
 */
class GlassTierParityTest {
    @Test
    fun everyGlassTierMatchesItsReferenceAtSdk24_32_33() {
        for (sdk in listOf(24, 32, 33)) {
            println("glass tier parity sdk=$sdk")
            val parity = WgpuPhaseTwoParityTest()
            parity.sdk = sdk
            parity.referenceFramesMatchWithinThreshold()
        }
    }
}
