package dev.flint

import java.time.Instant
import org.json.JSONObject

internal data class MessagePosition(val time: Instant, val id: String) : Comparable<MessagePosition> {
    override fun compareTo(other: MessagePosition) =
        compareValuesBy(this, other, MessagePosition::time, MessagePosition::id)
}

internal fun ChatMessage.position(): MessagePosition? =
    runCatching { MessagePosition(Instant.parse(time), id) }.getOrNull()

internal enum class MessageReceipt { Sent, Delivered, Read }

internal fun receiptMarkers(
    newestFirst: List<ChatMessage>, userId: String?, peerRead: MessagePosition?,
    delivered: MessagePosition? = null
): Map<String, MessageReceipt> {
    if (userId == null) return emptyMap()
    val latest = newestFirst.firstOrNull { it.author == userId && !it.deleted } ?: return emptyMap()
    val lastRead = peerRead?.let { cutoff ->
        newestFirst.firstOrNull { message ->
            message.author == userId && !message.deleted && message.position()?.let { it <= cutoff } == true
        }
    }
    return buildMap {
        if (latest.id != lastRead?.id) {
            val received = delivered != null && latest.position()?.let { it <= delivered } == true
            put(latest.id, if (received) MessageReceipt.Delivered else MessageReceipt.Sent)
        }
        lastRead?.let { put(it.id, MessageReceipt.Read) }
    }
}

internal data class PeerRead(val position: MessagePosition, val at: Instant?)

internal fun RealtimeEvent.position(): MessagePosition? =
    if (messageId.isBlank()) null else runCatching { MessagePosition(Instant.parse(createdAt), messageId) }.getOrNull()

internal fun typingCommand(chat: String, active: Boolean) = JSONObject()
    .put("op", if (active) "typing.start" else "typing.stop").put("conversation_id", chat)

internal fun RealtimeEvent.typingMillis(chat: String, peer: String, now: Instant): Long? {
    if (conversationId != chat || actorId != peer) return null
    if (type == "typing.stopped" || type == "message.created") return 0
    if (type != "typing.started") return null
    return runCatching {
        java.time.Duration.between(now, Instant.parse(expiresAt)).toMillis().coerceIn(0L, 30_000L)
    }.getOrNull()
}
