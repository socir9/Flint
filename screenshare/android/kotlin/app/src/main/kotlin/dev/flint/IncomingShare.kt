package dev.flint

import android.content.Intent
import android.net.Uri

// Each delivery has its own identity, even when the user shares the same URL twice.
internal class IncomingShare(val text: String, val files: List<Uri>, val mime: String)

@Suppress("DEPRECATION")
internal fun readShare(intent: Intent, packageName: String): IncomingShare? = try {
    val multiple = intent.action == Intent.ACTION_SEND_MULTIPLE
    require(multiple || intent.action == Intent.ACTION_SEND)
    val raw = intent.extras?.get(Intent.EXTRA_STREAM)
    val streams = when (raw) {
        null -> emptyList()
        is Uri -> listOf(raw)
        is List<*> -> raw.map { it as Uri }
        else -> error("Invalid attachment")
    }
    val clip = intent.clipData
    val items = (0 until (clip?.itemCount ?: 0)).map { clip!!.getItemAt(it) }
    // Android mirrors EXTRA_STREAM in ClipData to carry read grants.
    val files = streams.ifEmpty { items.mapNotNull { it.uri } }.distinct()
    require(files.size <= 10 && files.all {
        it.scheme == "content" && !it.authority.isNullOrEmpty() &&
            !it.authority!!.substringAfterLast('@').equals("$packageName.updates", ignoreCase = true)
    })
    val text = when (val value = intent.extras?.get(Intent.EXTRA_TEXT)) {
        is CharSequence -> value.toString()
        is List<*> -> value.filterIsInstance<CharSequence>().joinToString("\n")
        else -> items.mapNotNull { it.text }.joinToString("\n")
    }.trim().takeUnless { it.startsWith("file:") || it.startsWith("content:") }.orEmpty()
    require(text.length <= 4000 && (text.isNotBlank() || files.isNotEmpty()))
    IncomingShare(text, files, intent.type.orEmpty())
} catch (_: RuntimeException) {
    null
}
