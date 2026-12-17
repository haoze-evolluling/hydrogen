package com.hydrogen.launcher.render

import org.junit.Test

/**
 * Phase 2 tile pipeline parity: the reference scenes contain Library,
 * Settings and App tiles with back/fore composition, label text and rounded
 * corners in resting, focused, pressed and RTL states. Exact frame parity is
 * the tile bake output parity check (tile.frag -> tile.wgsl).
 */
class TileBakeTest {
    @Test
    fun bakedTilesMatchReference() {
        WgpuPhaseTwoParityTest().referenceFramesMatchWithinThreshold()
    }
}
