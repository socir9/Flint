package dev.flint

import java.io.File
import java.nio.file.Files
import java.nio.file.LinkOption
import java.util.UUID

/** Separate disposable viewer copies from persistent checksum-named media. */
internal object ViewerFiles {
    private val preparedRoots = mutableSetOf<File>()

    @Synchronized
    fun directory(cache: File): File {
        val directory = File(cache, "media-viewers")
        if (preparedRoots.add(directory)) {
            discardOrphans(directory)
            // Older versions kept viewer copies beside each account's audio cache.
            val media = File(cache, "media")
            if (Files.isDirectory(media.toPath(), LinkOption.NOFOLLOW_LINKS)) {
                media.listFiles()?.filter { account ->
                    runCatching { UUID.fromString(account.name).toString() == account.name }.getOrDefault(false)
                }?.forEach(::discardOrphans)
            }
        }
        return directory.apply { mkdirs() }
    }

    private fun discardOrphans(directory: File) {
        if (!Files.isDirectory(directory.toPath(), LinkOption.NOFOLLOW_LINKS)) return
        directory.listFiles()?.filter {
            it.name.startsWith("viewer-") && it.name.endsWith(".media") &&
                Files.isRegularFile(it.toPath(), LinkOption.NOFOLLOW_LINKS)
        }?.forEach { it.delete() }
    }
}
