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
                "id":"a","direct_conversation_id":"chat","author_id":"peer","created_at":"$now","content":"  Hello\nthere!  "
            }}}
        """.trimIndent()))!!
        assertEquals("Hello there!", alert.preview)
        assertEquals(now.toString(), alert.createdAt)
        assertTrue(alert.shouldNotify("me", null, now))
        assertFalse(alert.shouldNotify("peer", null, now))
        assertFalse(alert.shouldNotify("me", "chat", now))
        assertFalse(alert.shouldNotify("me", null, now.plusSeconds(301)))
        assertFalse(alert.copy(conversationId = "").shouldNotify("me", null, now))
    }

    @Test
    fun receiptAndTypingEventsKeepTheirOwnTimestampsAndScope() {
        val delivery = RealtimeEvent.from(JSONObject("""
            {"type":"conversation.updated","data":{"last_delivered_message_id":"m",
             "conversation_id":"chat","user_id":"peer","created_at":"$now"}}
        """))!!
        assertEquals(MessagePosition(now, "m"), delivery.position())
        val read = RealtimeEvent.from(JSONObject("""
            {"type":"read_state.updated","data":{"last_read_message_id":"m","scope":"d:chat",
            "user_id":"peer","created_at":"$now","last_read_at":"${now.plusSeconds(5)}"}}
        """))!!
        assertEquals(delivery.position(), read.position())
        assertEquals(now.plusSeconds(5).toString(), read.readAt)
        val typing = RealtimeEvent.from(JSONObject("""
            {"type":"typing.started","data":{"conversation_id":"chat","user_id":"peer","expires_at":"${now.plusSeconds(8)}"}}
        """))!!
        assertEquals(8000L, typing.typingMillis("chat","peer",now))
        assertEquals(0L, typing.typingMillis("chat","peer",now.plusSeconds(10)))
        assertNull(typing.typingMillis("other","peer",now))
        assertNull(typing.typingMillis("chat","other",now))
        assertEquals(0L, typing.copy(type = "typing.stopped").typingMillis("chat","peer",now))
    }

    @Test
    fun previewsPreserveEmojiAndHandleGenericWebpWithoutTreatingOtherFilesAsImages() {
        val chat = message("a", "peer", now)
        assertEquals("😊".repeat(240) + "…", chat.copy(body = "😊".repeat(241)).notificationPreview())
        val webp = Attachment("id", "sample.WeBP", "application/octet-stream", 32, "")
        assertTrue(webp.image)
        assertTrue(webp.copy(type = "image/webp", name = "unknown").image)
        assertFalse(webp.copy(name = "sample.webp.exe").image)
        assertFalse(webp.copy(type = "video/mp4").image)
        assertEquals("Photo", chat.copy(attachments = listOf(webp)).notificationPreview())
        assertEquals("Video", chat.copy(attachments = listOf(webp.copy(type = "video/mp4"))).notificationPreview())
        assertEquals("Caption", chat.copy(body = "Caption", attachments = listOf(webp)).notificationPreview())
    }

    @Test
    fun onlyMessageNotificationsAreEligibleForCleanup() {
        assertEquals("dm", MessageNotifier.messageTag(1802, "flint_messages", "dm"))
        assertNull(MessageNotifier.messageTag(1802, "calls", "dm"))
        assertNull(MessageNotifier.messageTag(1801, "flint_messages", "dm"))
        assertNull(MessageNotifier.messageTag(1802, "flint_messages", null))
    }

    @Test
    fun profileRefreshUpdatesSelectedPeerWithoutLosingDraftOrSwitchingChats() {
        val old = Conversation("room", Person("peer", "sam", "Old", "online", "a"))
        val other = Conversation("other", old.person.copy(id = "other"))
        val state = FlintState(active = old, draft = Draft(text = "keep"))
        val changed = old.copy(person = old.person.copy(name = "New", avatar = "b"))
        val refreshed = state.withConversations(listOf(other, changed))
        assertEquals(changed, refreshed.active)
        assertEquals("keep", refreshed.draft.text)
        assertEquals(old, state.withConversations(listOf(other)).active)
    }

    private fun message(id: String, author: String, timestamp: Instant) =
        ChatMessage(id, author, "", timestamp.toString(), false, "", "", emptyList(), emptyList(), false)
}
