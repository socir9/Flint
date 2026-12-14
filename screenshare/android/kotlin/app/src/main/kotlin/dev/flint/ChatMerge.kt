package dev.flint

/** The merged message list plus the pagination cursor that stays valid after the merge. */
internal data class MergedPage(val messages: List<ChatMessage>, val older: String)

/**
 * Merges the newest server page into the locally held history.
 *
 * `current` is kept sorted by [ChatMessage.time] ascending (every mutation preserves
 * that invariant), so the boundary between the page and the older history is found
 * with a binary search instead of scanning and re-hashing the whole history on every
 * realtime event. Deduplication only has to touch the page itself: the page starts at
 * the boundary, so older entries cannot collide with it by time. A page may
 * predate a concurrently loaded row, so absence from that page is not a deletion.
 *
 * Returns [current] unchanged (same instance) when the page adds nothing, which keeps
 * downstream state comparisons cheap.
 */
internal fun mergeLatestPage(
    current: List<ChatMessage>, latest: List<ChatMessage>, latestCursor: String, olderCursor: String
): MergedPage {
    if (latest.isEmpty()) return MergedPage(latest, latestCursor)
    val lowerBound = latest.first().time
    var low = 0
    var high = current.size
    while (low < high) {
        val mid = (low + high) ushr 1
        if (current[mid].time < lowerBound) low = mid + 1 else high = mid
    }
    val prefix = low
    val page = if (latest.size > 1) latest.distinctBy(ChatMessage::id) else latest
    if (prefix == current.size - page.size) {
        var same = true
        for (index in page.indices) if (page[index] != current[prefix + index]) { same = false; break }
        if (same) return MergedPage(current, if (prefix == 0) latestCursor else olderCursor)
    }
    val previous = current.subList(prefix, current.size).associateByTo(linkedMapOf(), ChatMessage::id)
    val reconciled = page.map { incoming ->
        previous.remove(incoming.id)?.let { newestMessageSnapshot(it, incoming) } ?: incoming
    }
    val merged = ArrayList<ChatMessage>(prefix + reconciled.size + previous.size)
    merged.addAll(current.subList(0, prefix))
    merged.addAll(if (previous.isEmpty()) reconciled else (reconciled + previous.values).sortedBy(ChatMessage::time))
    return MergedPage(merged, if (prefix == 0) latestCursor else olderCursor)
}

// Deletes are irreversible. An older body version can still carry current reactions or pins.
private fun newestMessageSnapshot(current: ChatMessage, incoming: ChatMessage): ChatMessage {
    if (incoming.deleted) return incoming
    if (current.deleted) return current
    val editedAt = current.editedAt
    val message = if (editedAt != null && (incoming.editedAt == null || incoming.editedAt < editedAt))
        incoming.copy(body = current.body, edited = current.edited, editedAt = editedAt)
    else incoming
    return if (current.reactionsRevision > message.reactionsRevision)
        message.copy(reactions = current.reactions, reactionsRevision = current.reactionsRevision)
    else message
}

/**
 * Replaces one already-loaded message by id (edit, delete or reaction snapshot).
 *
 * Returns [messages] unchanged (same instance) when the id is not in the window, so the
 * caller can skip a state update. Order is preserved: the row keeps its position.
 */
internal fun reconcileMessage(messages: List<ChatMessage>, updated: ChatMessage): List<ChatMessage> {
    val index = messages.indexOfFirst { it.id == updated.id }
    if (index < 0) return messages
    val newest = newestMessageSnapshot(messages[index], updated)
    if (messages[index] == newest) return messages
    return ArrayList<ChatMessage>(messages.size).apply {
        addAll(messages)
        set(index, newest)
    }
}

internal fun reconcileMessages(messages: List<ChatMessage>, updates: Map<String, ChatMessage?>): List<ChatMessage> {
    if (updates.isEmpty()) return messages
    val reconciled = messages.mapNotNull { current ->
        if (current.id in updates) updates[current.id]?.let { newestMessageSnapshot(current, it) } else current
    }
    return if (reconciled == messages) messages else reconciled
}

/**
 * Prepends an older page to the held history, keeping it ordered by time.
 *
 * A well-behaved cursor returns strictly older messages; if the server overlaps
 * the held history, the merged list is re-sorted so [mergeLatestPage] can keep
 * binary-searching it.
 */
internal fun mergeOlderPage(current: List<ChatMessage>, page: List<ChatMessage>): List<ChatMessage> {
    if (page.isEmpty()) return current
    val incomingIds = page.mapTo(hashSetOf(), ChatMessage::id)
    val overlapping = current.asSequence().filter { it.id in incomingIds }.associateBy(ChatMessage::id)
    val reconciled = page.map { incoming ->
        overlapping[incoming.id]?.let { newestMessageSnapshot(it, incoming) } ?: incoming
    }
    val combined = (reconciled + current).distinctBy(ChatMessage::id)
    val ordered = page.isEmpty() || current.isEmpty() || page.last().time <= current.first().time
    return if (ordered) combined else combined.sortedBy(ChatMessage::time)
}
