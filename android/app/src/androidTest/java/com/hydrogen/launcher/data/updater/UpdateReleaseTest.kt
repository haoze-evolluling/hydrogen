package com.hydrogen.launcher.data.updater

import java.io.IOException
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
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
        assertEquals(
            ReleaseLookup.Failed("安装包下载地址无效"),
            ReleaseDocument.parseLatestRelease(
                """
                    {"tag_name":"v0.2.0","assets":[
                      {"name":"Hydrogen.apk","browser_download_url":"http://example.com/hydrogen.apk"}
                    ]}
                """.trimIndent(),
                "0.1.0",
            ),
        )
        assertEquals(
            ReleaseLookup.Failed("最新版本号无效"),
            ReleaseDocument.parseLatestRelease("""{"tag_name":"latest"}""", "0.1.0"),
        )
    }

    @Test
    fun downloadRejectsPlainHttpWithoutTouchingTheNetwork() {
        val directory = Files.createTempDirectory("hydrogen-update").toFile()
        try {
            val error = assertThrows(IOException::class.java) {
                UpdateClient.download(
                    url = "http://example.com/hydrogen.apk",
                    directory = directory,
                    fileName = "Hydrogen.apk",
                ) { _, _ -> }
            }
            assertTrue(error.message.orEmpty().contains("HTTPS"))
        } finally {
            directory.deleteRecursively()
        }
    }
}
