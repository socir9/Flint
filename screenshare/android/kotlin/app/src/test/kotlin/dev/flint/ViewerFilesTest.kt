package dev.flint

import java.io.File
import java.nio.file.Files
import java.util.UUID
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewerFilesTest {
    @Test
    fun cleansEarlierViewerCopiesOnceAndPreservesAudioAndLiveCopy() {
        val cache = Files.createTempDirectory("flint-viewer-copy").toFile()
        try {
            val account = File(cache, "media/${UUID.randomUUID()}").apply { mkdirs() }
            val legacy = File(account, "viewer-orphan.media").apply { writeText("old") }
            val audio = File(account, "cached-audio").apply { writeText("audio") }
            val directory = File(cache, "media-viewers").apply { mkdirs() }
            val orphan = File(directory, "viewer-orphan.media").apply { writeText("old") }
            val prepared = ViewerFiles.directory(cache)
            assertFalse(legacy.exists())
            assertFalse(orphan.exists())
            assertTrue(audio.exists())
            val live = File.createTempFile("viewer-", ".media", prepared)
            ViewerFiles.directory(cache)
            assertTrue(live.exists())
        } finally {
            cache.deleteRecursively()
        }
    }
}
