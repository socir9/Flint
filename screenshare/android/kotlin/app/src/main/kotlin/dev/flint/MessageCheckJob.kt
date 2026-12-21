package dev.flint

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import java.io.IOException
import java.time.Instant
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** Realtime remains the fast path. Android can run this check after freezing
 * the socket or reclaiming a remembered session. No message bodies are stored. */
class MessageCheckJob : JobService() {
    private var running: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        running = CoroutineScope(Dispatchers.Main).launch {
            try {
                MessageChecks.tryCheck(applicationContext)
            } finally {
                if (isActive) jobFinished(params, false)
            }
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        running?.cancel()
        running = null
        return false
    }
}

// State transitions and notification posts are serialized on Main.
internal object MessageChecks {
    const val JOB = 1803
    private const val INTERVAL = 15 * 60 * 1000L
    private val restoreLock = Mutex()
    private val checkLock = Mutex()
    private var live: OrbitApi? = null
    private var visible = false
    private var generation = 0L
    private fun prefs(context: Context) = context.getSharedPreferences("message-checks", Context.MODE_PRIVATE)

    // A cold job and Activity must never rotate a saved refresh cookie concurrently.
    suspend fun restore(api: OrbitApi): Person? = restoreLock.withLock {
        api.restore().also { if (it != null) live = api }
    }

    fun visibility(value: Boolean) {
        visible = value
        if (value) generation++
    }

    fun detach(context: Context, api: OrbitApi) {
        if (live !== api) return
        // The Activity/ViewModel may be destroyed when the task is swiped away.
        // Keep the notification service alive when background messaging remains
        // enabled. Explicit sign-out and the settings toggle call cancel().
        if (!context.getSharedPreferences("appearance", Context.MODE_PRIVATE)
                .getBoolean("keepChatConnected", true)) {
            MessageConnectionService.stop(context)
        }
        live = null
        visible = false
        generation++
        if (!prefs(context).getBoolean("remember", false)) cancel(context)
    }

    fun cancel(context: Context) {
        MessageConnectionService.stop(context)
        generation++
        live = null
        context.getSystemService(JobScheduler::class.java).cancel(JOB)
        prefs(context).edit().clear().apply()
    }

    fun schedule(context: Context, api: OrbitApi, user: String, remember: Boolean): Boolean {
        val state = prefs(context)
        if (state.getString("account", null) != user) {
            cancel(context)
            state.edit().putString("account", user).putLong("since", System.currentTimeMillis()).apply()
        }
        live = api
        state.edit().putBoolean("remember", remember).apply()
        val scheduler = context.getSystemService(JobScheduler::class.java)
        if (scheduler.getPendingJob(JOB)?.isPersisted == remember) return true
        val info = JobInfo.Builder(JOB, ComponentName(context, MessageCheckJob::class.java))
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPersisted(remember)
            .setPeriodic(INTERVAL)
            .build()
        return scheduler.schedule(info) == JobScheduler.RESULT_SUCCESS
    }

    fun alreadyAlerted(context: Context, chat: String, message: String): Boolean =
        prefs(context).getString("message:$chat", null) == message

    fun alerted(context: Context, chat: String, message: String, time: String) {
        val state = prefs(context)
        val sent = instant(time) ?: return
        if (sent < state.getLong("time:$chat", 0)) return
        state.edit().putLong("time:$chat", sent).putString("message:$chat", message).apply()
    }

    private fun instant(value: String) = runCatching { Instant.parse(value).toEpochMilli() }.getOrNull()

    suspend fun tryCheck(context: Context) {
        try {
            withTimeoutOrNull(60_000) { check(context) }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // Offline, expired session or locked keystore. Keep the checkpoint for the next job.
        }
    }

    suspend fun check(context: Context) = checkLock.withLock { checkUnread(context) }

    private suspend fun checkUnread(context: Context) {
        val state = prefs(context)
        val account = state.getString("account", null) ?: return
        val started = generation
        fun allowed() = started == generation && !visible &&
            context.getSharedPreferences("appearance", Context.MODE_PRIVATE).getBoolean("backgroundMessages", true) &&
            MessageNotifier.enabled(context)
        if (!allowed()) return
        val api = live ?: restoreLock.withLock {
            if (!allowed() || !state.getBoolean("remember", false)) return
            live ?: OrbitApi(SessionStore(context)).also {
                val user = it.restore()
                if (!allowed()) return
                if (user?.id != account) {
                    cancel(context)
                    return
                }
            }
        }
        if (!allowed()) return
        val since = state.getLong("since", Long.MAX_VALUE)
        val notifier = MessageNotifier(context)
        val chats = api.call("GET", "direct-conversations").items()
        for (chat in chats) {
            if (!allowed()) return
            val id = chat.string("id")
            val activity = instant(chat.string("last_activity_at")) ?: continue
            val checkpoint = maxOf(since, state.getLong("time:$id", 0))
            if (id.isBlank() || activity <= checkpoint) continue
            try {
                val path = "direct-conversations/$id"
                val read = api.call("GET", "$path/read-state")
                if (read.optInt("unread_count") > 0) {
                    val latest = api.call("GET", "$path/messages", query = mapOf("limit" to "20"))
                        .items().sortedByDescending { instant(it.string("created_at")) ?: 0 }
                        .takeWhile { it.string("id") != read.string("last_read_message_id") }
                        .firstOrNull { it.string("author_id").isNotBlank() && it.string("author_id") != account &&
                            it.isNull("deleted_at") && it.string("id").isNotBlank() }
                    if (latest != null) {
                        val sent = latest.string("created_at")
                        val message = latest.string("id")
                        if (!allowed()) return
                        if ((instant(sent) ?: 0) > maxOf(checkpoint, state.getLong("time:$id", 0)) &&
                            !alreadyAlerted(context, id, message)) {
                            val incoming = ChatMessage.from(latest)
                            val sender = chat.items("participants").firstOrNull { it.string("id") == incoming.author }
                                ?.let { Person.from(it).name }
                            if (!notifier.show(id, sender, message, incoming.notificationPreview())) return
                            alerted(context, id, message, sent)
                        }
                    }
                }
                if (!allowed()) return
                if (activity > state.getLong("time:$id", 0)) state.edit().putLong("time:$id", activity).apply()
            } catch (_: IOException) {
                // Retry this conversation on the next scheduled check.
            }
        }
    }
}
