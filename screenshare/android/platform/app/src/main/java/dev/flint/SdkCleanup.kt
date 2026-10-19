package dev.flint

/** Sanitized, bounded diagnostics; never retain SDK resources or credential-bearing messages. */
internal class CleanupDiagnostics {
    data class Failure(val step: String, val attempt: Int, val type: String, val uncertain: Boolean)
    private val recent = ArrayDeque<Failure>()
    var total = 0L; private set
    @Synchronized fun failures(): List<Failure> = recent.toList()
    @Synchronized fun record(step: String, attempt: Int, failure: Exception, uncertain: Boolean) {
        total++
        if (recent.size == 64) recent.removeFirst()
        recent.addLast(Failure(step, attempt, failure.javaClass.simpleName, uncertain))
        // Logging must not interrupt cleanup. Do not log SDK exception messages/tokens.
        try { android.util.Log.w("FlintCleanup", "$step attempt=$attempt type=${failure.javaClass.simpleName} uncertain=$uncertain") }
        catch (_: Exception) { /* diagnostics remain available in memory */ }
    }
}

/** One detached snapshot, one execution. Only explicitly idempotent steps get one retry.
 * A throwing dispose/release may already have freed native memory: never blindly repeat it.
 * Reentrant close sees running=true; successful steps are never performed a second time. */
internal class SdkCleanup(private val diagnostics: CleanupDiagnostics) {
    companion object {
        private val depth = ThreadLocal<Int>()
        fun onSdkStack(): Boolean = (depth.get() ?: 0) != 0
    }
    private data class Step(val name: String, val retry: Boolean, val action: () -> Unit)
    private val steps = mutableListOf<Step>()
    private var running = false
    private var finished = false
    fun step(name: String, retry: Boolean = false, action: () -> Unit): SdkCleanup = apply {
        check(!running && !finished)
        steps.add(Step(name, retry, action))
    }
    @Synchronized fun run(): List<Exception> {
        if (running || finished) return emptyList()
        running = true
        val previousDepth = depth.get() ?: 0
        depth.set(previousDepth + 1)
        val failures = mutableListOf<Exception>()
        try {
            for (step in steps) {
                for (attempt in 1..if (step.retry) 2 else 1) {
                    try { step.action(); break }
                    catch (failure: Exception) {
                        failures.add(failure)
                        diagnostics.record(step.name, attempt, failure, !step.retry || attempt == 2)
                    }
                }
            }
        } finally {
            steps.clear() // do not retain detached native objects after the bounded attempts
            running = false
            finished = true
            if (previousDepth == 0) depth.remove() else depth.set(previousDepth)
        }
        return failures
    }
}
