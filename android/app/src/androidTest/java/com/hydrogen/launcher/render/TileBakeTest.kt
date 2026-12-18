package com.hydrogen.launcher.render

import org.junit.Test

class TileBakeTest {
    @Test
    fun bakedTilesMatchReference() {
        WgpuPhaseTwoParityTest().referenceFramesMatchWithinThreshold()
    }
}
