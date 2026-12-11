package dev.flint

import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.produceIn

/** Coalesce refresh work while keeping each distinct message and event type in the batch. */
@OptIn(FlowPreview::class)
internal fun Flow<RealtimeEvent>.synchronizationBatches(
    wait: suspend () -> Unit = { delay(120) }
): Flow<Set<RealtimeEvent>> = flow {
    coroutineScope {
        val queue = produceIn(this)
        for (first in queue) {
            wait()
            val batch = linkedSetOf(first)
            for (index in 1 until 64) {
                batch += queue.tryReceive().getOrNull() ?: break
            }
            emit(batch)
        }
    }
}
