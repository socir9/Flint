package dev.flint

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatMergeTest {
    private fun message(index: Int) = ChatMessage("id-$index", "author", "body $index",
        Instant.ofEpochSecond(1_767_000_000L + index * 60).toString(), false, "", "",
        emptyList(), emptyList(), false)

    private fun history(count: Int) = (0 until count).map(::message)

    @Test
    fun appendsANewMessageAndKeepsOlderCursor() {
        val current = history(120)
        val page = (70 until 121).map(::message)
        val merged = mergeLatestPage(current, page, "latest", "older")
        assertEquals(121, merged.messages.size)
        assertEquals("id-120", merged.messages.last().id)
        assertEquals("older", merged.older)
    }

    @Test
    fun usesTheLatestCursorWhenNoOlderHistoryExists() {
        val merged = mergeLatestPage(emptyList(), history(50), "latest", "")
        assertEquals(50, merged.messages.size)
        assertEquals("latest", merged.older)
    }

    @Test
    fun replacesAnUpdatedMessageInTheOverlap() {
        val current = history(120)
        val page = (70 until 119).map(::message) + message(119).copy(body = "edited")
        val merged = mergeLatestPage(current, page, "latest", "older")
        assertEquals(120, merged.messages.size)
        assertEquals("edited", merged.messages.last().body)
    }

    @Test
    fun deduplicatesRepeatedIdsInsideThePage() {
        val current = history(10)
        val page = listOf(message(10), message(10), message(11))
        val merged = mergeLatestPage(current, page, "latest", "older")
        assertEquals(12, merged.messages.size)
        assertEquals(listOf("id-10", "id-11"), merged.messages.takeLast(2).map(ChatMessage::id))
    }

    @Test
    fun unchangedPageReturnsTheSameInstance() {
        val current = history(1000)
        val page = current.takeLast(50)
        val merged = mergeLatestPage(current, page, "latest", "older")
        assertSame(current, merged.messages)
        assertEquals("older", merged.older)
    }

    @Test
    fun newestPageRetainsAnEditAndATombstoneFromNewerReads() {
        val older = Instant.parse("2026-01-02T10:00:00Z")
        val newer = Instant.parse("2026-01-02T10:01:00Z")
        val firstEdit = message(0).copy(body = "first edit", edited = true, editedAt = older)
        val lastEdit = firstEdit.copy(body = "last edit", editedAt = newer)
        val deleted = message(1).copy(deleted = true, body = "")
        val current = listOf(lastEdit, deleted, message(2))
        val merged = mergeLatestPage(current, listOf(firstEdit, message(1)), "latest", "")
        assertEquals(current, merged.messages)
    }

    @Test
    fun olderPageWithStaleReactionsKeepsTheNewerRevision() {
        val earlier = message(0).copy(reactionsRevision = 1)
        val later = earlier.copy(reactions = listOf(MessageReaction("👍", "user")), reactionsRevision = 2)
        assertEquals(listOf(later), mergeOlderPage(listOf(later), listOf(earlier)))
    }

    @Test
    fun emptyPageKeepsTheExistingContract() {
        val merged = mergeLatestPage(history(5), emptyList(), "latest", "older")
        assertTrue(merged.messages.isEmpty())
        assertEquals("latest", merged.older)
    }

    @Test
    fun olderPageKeepsOrderingAndDeduplicates() {
        val current = history(100)
        val page = (40 until 60).map(::message)
        val merged = mergeOlderPage(current, page)
        assertEquals(100, merged.size)
        assertEquals(merged, merged.sortedBy(ChatMessage::time))
    }

    @Test
    fun overlappingOlderPageIsResorted() {
        val current = history(100)
        val page = (80 until 95).map { message(it).copy(body = "old copy") }
        val merged = mergeOlderPage(current, page)
        assertEquals(merged, merged.sortedBy(ChatMessage::time))
        assertEquals("old copy", merged.first { it.id == "id-90" }.body)
    }

    @Test
    fun reconcilingByIdKeepsOrderAndOnlyTouchesTheLoadedRow() {
        val current = history(10)
        val edited = message(4).copy(body = "edited")
        val reconciled = reconcileMessage(current, edited)
        assertEquals("edited", reconciled[4].body)
        assertEquals(current.map { it.id }, reconciled.map { it.id })
        assertSame(current, reconcileMessage(current, message(99)))
        assertSame(current, reconcileMessage(current, message(4)))
    }

    @Test
    fun aDeletionSnapshotIsAppliedToTheLoadedRow() {
        val current = history(6)
        val deleted = message(2).copy(deleted = true, body = "")
        val reconciled = reconcileMessage(current, deleted)
        assertTrue(reconciled[2].deleted)
        assertEquals("", reconciled[2].body)
        assertEquals(6, reconciled.size)
    }

    /**
     * Comparative micro-benchmark of the realtime merge: the pre-change algorithm
     * (scan + distinctBy + full list equality) versus mergeLatestPage, at the chat
     * sizes used by the scale scenarios. Prints `CHAT_MERGE` lines for the report.
     */
    @Test
    fun benchmarkMerge() {
        for (size in listOf(100, 1000, 10000)) {
            val current = history(size)
            val withNew = (size - 50 until size + 1).map(::message)
            val unchanged = current.takeLast(50)
            repeat(200) { mergeLatestPage(current, withNew, "latest", "older") }
            var started = System.nanoTime()
            repeat(300) { mergeLatestPage(current, withNew, "latest", "older") }
            val appended = (System.nanoTime() - started) / 300 / 1000.0
            started = System.nanoTime()
            repeat(300) { legacyMerge(current, withNew, "older") }
            val legacyAppended = (System.nanoTime() - started) / 300 / 1000.0
            started = System.nanoTime()
            repeat(300) { mergeLatestPage(current, unchanged, "latest", "older") }
            val untouched = (System.nanoTime() - started) / 300 / 1000.0
            started = System.nanoTime()
            repeat(300) { legacyMerge(current, unchanged, "older") }
            val legacyUntouched = (System.nanoTime() - started) / 300 / 1000.0
            println("CHAT_MERGE size=$size append_new_us=${"%.2f".format(appended)} legacy_append_new_us=${
                "%.2f".format(legacyAppended)} unchanged_us=${"%.2f".format(untouched)} legacy_unchanged_us=${
                "%.2f".format(legacyUntouched)}")
        }
    }

    private fun legacyMerge(current: List<ChatMessage>, latest: List<ChatMessage>, older: String): List<ChatMessage> {
        val lowerBound = latest.firstOrNull()?.time.orEmpty()
        val previous = if (lowerBound.isEmpty()) emptyList() else current.filter { it.time < lowerBound }
        val updated = (previous + latest).distinctBy(ChatMessage::id)
        if (updated != current) return updated
        return current
    }
}
