package dev.flint

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Deferred

/** Admission fence shared by JNI callers, permission results and serialized SDK operations. */
internal class CaptureFence {
    data class State(val generation: Long = 0, val phase: String = "idle")
    private val sources = mutableMapOf("camera" to State(), "screen" to State())
    private val cancellations = mutableMapOf("camera" to CompletableDeferred<Unit>(), "screen" to CompletableDeferred<Unit>())
    private var closed = false
    @Volatile var rejected: Long = 0; private set

    @Synchronized fun state(source: String): State = sources.getValue(source)
    @Synchronized fun reject() { rejected++ }
    @Synchronized fun request(source: String, generation: Long): Boolean {
        if (closed || generation <= state(source).generation) { rejected++; return false }
        cancellations.getValue(source).complete(Unit)
        cancellations[source] = CompletableDeferred()
        sources[source] = State(generation, "requested")
        return true
    }
    @Synchronized fun owns(source: String, generation: Long): Boolean =
        !closed && state(source).generation == generation
    @Synchronized fun live(source: String, generation: Long): Boolean =
        owns(source, generation) && state(source).phase in listOf("starting", "active")
    @Synchronized fun starting(source: String, generation: Long): Boolean =
        owns(source, generation) && state(source).phase == "starting"
    @Synchronized fun start(source: String, generation: Long): Boolean {
        if (!owns(source, generation) || state(source).phase != "requested") { rejected++; return false }
        sources[source] = State(generation, "starting")
        return true
    }
    @Synchronized fun stop(source: String, generation: Long): Boolean {
        if (!owns(source, generation)) { rejected++; return false }
        cancellations.getValue(source).complete(Unit)
        sources[source] = State(generation, "stopping")
        return true
    }
    @Synchronized fun complete(source: String, generation: Long, phase: String): Boolean {
        if (!owns(source, generation) || (phase == "active" && !starting(source, generation))) {
            rejected++; return false
        }
        sources[source] = State(generation, phase)
        return true
    }
    @Synchronized fun cancellation(source: String, generation: Long): Deferred<Unit> =
        if (owns(source,generation)) cancellations.getValue(source) else CompletableDeferred(Unit)
    @Synchronized fun invalidatePending() {
        sources.keys.toList().forEach { source ->
            val state = state(source)
            if (state.phase == "requested" || state.phase == "starting") {
                cancellations.getValue(source).complete(Unit)
                sources[source] = state.copy(phase = "failed")
            }
        }
    }
    @Synchronized fun close() {
        closed = true
        cancellations.values.forEach { it.complete(Unit) }
        sources.keys.toList().forEach { sources[it] = state(it).copy(phase = "idle") }
    }
}
