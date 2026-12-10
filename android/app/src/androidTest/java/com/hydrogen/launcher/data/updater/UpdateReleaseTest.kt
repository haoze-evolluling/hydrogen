package com.hydrogen.launcher.data.updater

import org.junit.Assert.assertEquals
import org.junit.Test

class UpdateReleaseTest {
    @Test
    fun releaseOutcomesCrossTheNativeBridge() {
        val payload = """
            {"tag_name":"v0.2.0","body":"修复若干问题","assets":[
              {"name":"Hydrogen.apk","browser_download_url":"https://example.com/hydrogen.apk"}
            ]}
        """.trimIndent()
        assertEquals(
            ReleaseLookup.Available(
                UpdateInfo("0.2.0", "https://example.com/hydrogen.apk", "Hydrogen.apk", "修复若干问题"),
            ),
            ReleaseDocument.parseLatestRelease(payload, "0.1.0"),
        )
        assertEquals(ReleaseLookup.UpToDate, ReleaseDocument.parseLatestRelease(payload, "0.2.0"))
        assertEquals(
            ReleaseLookup.Failed("版本信息解析失败"),
            ReleaseDocument.parseLatestRelease("{", "0.1.0"),
        )
    }
}
