package dev.flint

import java.time.Instant
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ChatReceiptsTest {
    private val now = Instant.parse("2026-12-12T12:00:00Z")

    @Test
    fun keepsReadMarkerOnItsMessageWhenANewerOneIsSent() {
        val older = message("a", "me", now.minusSeconds(1))
        val peer = message("b", "peer", now)
        val newer = message("c", "me", now)
        val rows = listOf(newer, peer, older)
        assertEquals(MessageReceipt.Delivered, receiptMarkers(rows, "me", null, newer.position())["c"])
        assertEquals(MessageReceipt.Read, receiptMarkers(rows, "me", newer.position(), newer.position())["c"])
        assertEquals(MessageReceipt.Sent, receiptMarkers(rows, "me", null, older.position())["c"])
        assertEquals(mapOf("c" to MessageReceipt.Sent), receiptMarkers(rows, "me", null))
        assertEquals(mapOf("a" to MessageReceipt.Read, "c" to MessageReceipt.Sent),
            receiptMarkers(rows, "me", peer.position()))
        assertEquals(mapOf("c" to MessageReceipt.Read), receiptMarkers(rows, "me", newer.position()))
        assertEquals(mapOf("a" to MessageReceipt.Read),
            receiptMarkers(listOf(newer.copy(deleted = true), peer, older), "me", peer.position()))
    }

    @Test
    fun carriesPeerAndScopeOnReadEventsAndFiltersMessageAlerts() {
        val read = RealtimeEvent.from(JSONObject("""
            {"type":"read_state.updated","data":{"scope":"d:chat","user_id":"peer","last_read_message_id":"a"}}
        """.trimIndent()))
        assertEquals(RealtimeEvent("read_state.updated", "a", "chat", "peer"), read)
        val alert = RealtimeEvent.from(JSONObject("""
            {"type":"message.created","occurred_at":"$now","data":{"message":{
                "id":"a","direct_conversation_id":"chat","author_id":"peer","created_at":"$now"
            }}}
        """.trimIndent()))!!
        assertEquals(now.toString(), alert.createdAt)
        assertTrue(alert.shouldNotify("me", null, now))
        assertFalse(alert.shouldNotify("peer", null, now))
        assertFalse(alert.shouldNotify("me", "chat", now))
        assertFalse(alert.shouldNotify("me", null, now.plusSeconds(301)))
        assertFalse(alert.copy(conversationId = "").shouldNotify("me", null, now))
    }

    private fun message(id: String, author: String, timestamp: Instant) =
        ChatMessage(id, author, "", timestamp.toString(), false, "", "", emptyList(), emptyList(), false)
}
