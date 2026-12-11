package dev.flint

import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.nio.file.Files
import java.util.UUID
import org.junit.Assert.*
import org.junit.Test

class LegacyPreferencesTest {
    @Test
    fun importsLegacySettingsOnceWithoutChangingOriginals() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = Files.createTempDirectory(context.cacheDir.toPath(), "legacy-prefs").toFile()
        val name = "legacy-prefs-${UUID.randomUUID()}"
        val prefs = context.getSharedPreferences(name, 0)
        try {
            val theme = File(directory, "flint/theme.json").apply {
                parentFile!!.mkdirs()
                writeText("""{"version":1,"mode":"custom","colors":["#3066b8","#121417","#191b1f","#d8deea","#4fac9d"]}""")
            }
            val originalTheme = theme.readBytes()
            val capture = File(directory, "flint/capture.json").apply {
                writeText("""{"capture_audio":true,"frame_rate":120,"input_volume":25.5,"output_volume":66}""")
            }
            val originalCapture = capture.readBytes()
            File(directory, "screenshare/login.json").apply {
                parentFile!!.mkdirs()
                writeText("""{"remember":true,"identifier":"fixture-account","session":"flint-session-v1"}""")
            }
            val attachment = File(directory, "exported-fixture.bin").apply { writeBytes(byteArrayOf(1, 2, 3)) }
            assertTrue(prefs.edit().putFloat("volume", 42f).commit())

            migrateLegacyPreferences(directory, prefs)
            assertEquals(0xff3066b8L, legacyPalette(prefs.getString("legacyPalette", null))?.first())
            assertTrue(prefs.getBoolean("captureAudio", false))
            assertEquals(120, prefs.getInt("captureFps", 0))
            assertEquals(25.5f, prefs.getFloat("inputVolume", 0f), 0f)
            assertEquals(42f, prefs.getFloat("volume", 0f), 0f)
            assertEquals("fixture-account", prefs.getString("loginIdentifier", null))
            assertFalse(prefs.contains("session"))
            assertArrayEquals(originalTheme, theme.readBytes())
            assertArrayEquals(originalCapture, capture.readBytes())
            assertArrayEquals(byteArrayOf(1, 2, 3), attachment.readBytes())

            assertTrue(prefs.edit().putBoolean("captureAudio", false).commit())
            migrateLegacyPreferences(directory, context.getSharedPreferences(name, 0))
            assertFalse(prefs.getBoolean("captureAudio", true))
        } finally {
            context.deleteSharedPreferences(name)
            directory.deleteRecursively()
        }
    }
}
