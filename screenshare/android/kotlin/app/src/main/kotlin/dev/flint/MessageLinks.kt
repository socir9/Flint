package dev.flint

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.platform.ViewConfiguration
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.sp
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

private val address = Regex("""(?i)(?<![\p{L}\p{N}_:/@])https?://[^\s<>"“”„]+""")

private fun trimPunctuation(value: String): String {
    var end = value.trimEnd('.', ',', '!', '?', ';', ':', '…', '\'').length
    for ((open, close) in listOf('(' to ')', '[' to ']', '{' to '}')) {
        var extra = value.count { it == close } - value.count { it == open }
        while (extra > 0 && end > 0 && value[end - 1] == close) { end--; extra-- }
    }
    return value.substring(0, end)
}

internal fun linkedMessage(body: String, color: Color, open: (String) -> Unit): AnnotatedString =
    buildAnnotatedString {
        append(body)
        if (!body.contains("://")) return@buildAnnotatedString
        val styles = TextLinkStyles(style = SpanStyle(color = color, textDecoration = TextDecoration.Underline))
        for (match in address.findAll(body)) {
            val text = trimPunctuation(match.value)
            val authority = text.substringAfter("://").takeWhile { it !in "/?#" }
            if (authority.isBlank() || '@' in authority || text.any {
                it.isISOControl() || it == '\\' || it in '\u202A'..'\u202E' || it in '\u2066'..'\u2069'
            }) continue
            val url = text.toHttpUrlOrNull() ?: continue
            if (url.username.isNotEmpty() || url.password.isNotEmpty()) continue
            val start = match.range.first
            addLink(LinkAnnotation.Url(url.toString(), styles) { open(url.toString()) }, start, start + text.length)
        }
    }

@Composable
internal fun MessageBody(body: String, background: Color, foreground: Color,
                         modifier: Modifier = Modifier, largeEmoji: Boolean = false) {
    if (!body.contains("://")) {
        Text(body, modifier, color = foreground, fontSize = if (largeEmoji) 36.sp else 17.sp,
            lineHeight = if (largeEmoji) 42.sp else 22.sp, letterSpacing = 0.sp)
        return
    }
    val handler = LocalUriHandler.current
    val color = if (background.luminance() < 0.4f) Color(0xff90caff) else Color(0xff0055ad)
    val linked = remember(body, color, handler) {
        linkedMessage(body, color) { url ->
            try { handler.openUri(url) }
            catch (_: IllegalArgumentException) { /* No browser available. */ }
            catch (_: SecurityException) { /* Restricted device. */ }
        }
    }
    // Expanded touch targets on adjacent lines can open a URL under plain text.
    val config = LocalViewConfiguration.current
    val inline = remember(config) {
        object : ViewConfiguration by config {
            override val minimumTouchTargetSize = DpSize.Zero
        }
    }
    CompositionLocalProvider(LocalViewConfiguration provides inline) {
        Text(linked, modifier, color = foreground, fontSize = 17.sp, lineHeight = 22.sp, letterSpacing = 0.sp)
    }
}
