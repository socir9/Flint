package dev.flint

import android.icu.lang.UCharacter
import android.icu.lang.UProperty
import android.icu.text.BreakIterator
import java.util.Locale

/** Classify complete graphemes so digits, ordinary text, and mixed emoji stay inline. */
internal fun isEmojiOnly(body: String): Boolean {
    val text = body.trim()
    if (text.isEmpty()) return false
    val graphemes = BreakIterator.getCharacterInstance(Locale.ROOT).apply { setText(text) }
    var start = graphemes.first()
    var end = graphemes.next()
    while (end != BreakIterator.DONE) {
        val glyph = text.substring(start, end)
        if (!glyph.isBlank()) {
            val points = glyph.codePoints().toArray()
            val base = points.first()
            val hasEmojiPresentation = UCharacter.hasBinaryProperty(base, UProperty.EMOJI_PRESENTATION) ||
                (0xfe0f in points && UCharacter.hasBinaryProperty(base, UProperty.EMOJI))
            val keycap = (base in '0'.code..'9'.code || base == '#'.code || base == '*'.code) &&
                points.last() == 0x20e3
            if (0xfe0e in points || (!keycap && (!hasEmojiPresentation ||
                        base in '0'.code..'9'.code || base == '#'.code || base == '*'.code ||
                        UCharacter.hasBinaryProperty(base, UProperty.EMOJI_MODIFIER)))) return false
        }
        start = end
        end = graphemes.next()
    }
    return true
}
