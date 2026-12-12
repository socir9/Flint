package dev.flint

import java.time.Instant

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
