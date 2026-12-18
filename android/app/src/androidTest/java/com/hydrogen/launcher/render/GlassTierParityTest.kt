package com.hydrogen.launcher.render

import org.junit.Test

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
