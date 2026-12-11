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
 * the boundary, so older entries cannot collide with it by time.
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
    val merged = ArrayList<ChatMessage>(prefix + page.size)
    merged.addAll(current.subList(0, prefix))
    merged.addAll(page)
    return MergedPage(merged, if (prefix == 0) latestCursor else olderCursor)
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
    if (messages[index] == updated) return messages
    return ArrayList<ChatMessage>(messages.size).apply {
        addAll(messages)
        set(index, updated)
    }
}

internal fun reconcileMessages(messages: List<ChatMessage>, updates: Map<String, ChatMessage?>): List<ChatMessage> {
    if (updates.isEmpty() || messages.none { it.id in updates && it != updates[it.id] }) return messages
    return messages.mapNotNull { if (it.id in updates) updates[it.id] else it }
}

/**
 * Prepends an older page to the held history, keeping it ordered by time.
 *
 * A well-behaved cursor returns strictly older messages; if the server overlaps
 * the held history, the merged list is re-sorted so [mergeLatestPage] can keep
 * binary-searching it.
 */
internal fun mergeOlderPage(current: List<ChatMessage>, page: List<ChatMessage>): List<ChatMessage> {
    val combined = (page + current).distinctBy(ChatMessage::id)
    val ordered = page.isEmpty() || current.isEmpty() || page.last().time <= current.first().time
    return if (ordered) combined else combined.sortedBy(ChatMessage::time)
}
