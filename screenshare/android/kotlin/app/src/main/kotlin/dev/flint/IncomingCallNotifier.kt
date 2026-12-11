package dev.flint

import android.app.Notification
import android.app.Activity
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.BroadcastReceiver
import android.content.Intent
import android.os.Bundle
import android.os.SystemClock
import java.time.Duration
import java.time.Instant
import kotlinx.coroutines.flow.MutableSharedFlow

internal object IncomingCallActions {
    val declines = MutableSharedFlow<String>(extraBufferCapacity = 8)
    private var answer: Pair<String, Long>? = null

    fun requestAnswer(id: String) {
        answer = id to (SystemClock.elapsedRealtime() + 30_000)
    }

    fun takeAnswer(invite: CallInvite): Boolean {
        val pending = answer ?: return false
        if (pending.first != invite.id && pending.second > SystemClock.elapsedRealtime()) return false
        answer = null
        return pending.first == invite.id && pending.second > SystemClock.elapsedRealtime() && !invite.expired()
    }

    fun clearAnswer() { answer = null }
}

/** Direct activity PendingIntent preserves the user gesture on Android 12+. */
internal class IncomingCallAnswerActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = intent.getStringExtra(IncomingCallNotifier.EXTRA_CALL_ID)
        if (!id.isNullOrEmpty()) {
            IncomingCallActions.requestAnswer(id)
            startActivity(Intent(this, FlintActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP))
        }
        finish()
    }
}

/** Reachable only through Flint's immutable broadcast PendingIntent. */
internal class IncomingCallDeclineReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra(IncomingCallNotifier.EXTRA_CALL_ID)
        if (!id.isNullOrEmpty()) IncomingCallActions.declines.tryEmit(id)
    }
}

/**
 * Posts the incoming-call notification while the app is in the background and removes it
 * as soon as the invitation is answered, declined, expires or the app returns to the
 * foreground. Without POST_NOTIFICATIONS the system silently drops it.
 */
internal class IncomingCallNotifier(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    fun show(invite: CallInvite, caller: String) {
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Incoming call", NotificationManager.IMPORTANCE_HIGH))
        val open = Intent(context, FlintActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .setData(intentData(invite.id))
        val answer = Intent(context, IncomingCallAnswerActivity::class.java)
            .putExtra(EXTRA_CALL_ID, invite.id).setData(intentData(invite.id))
        val decline = Intent(context, IncomingCallDeclineReceiver::class.java)
            .putExtra(EXTRA_CALL_ID, invite.id).setData(intentData(invite.id))
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val remaining = runCatching { Duration.between(Instant.now(), Instant.parse(invite.expiresAt)).toMillis() }
            .getOrDefault(30_000L).coerceIn(1L, 120_000L)
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_flint_notification)
            .setContentTitle(caller)
            .setContentText("Incoming call")
            .setCategory(Notification.CATEGORY_CALL)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setOngoing(true)
            .setTimeoutAfter(remaining)
            .setContentIntent(PendingIntent.getActivity(context, 0, open, flags))
            .addAction(Notification.Action.Builder(null, "Answer", PendingIntent.getActivity(context, 1, answer, flags)).build())
            .addAction(Notification.Action.Builder(null, "Decline", PendingIntent.getBroadcast(context, 2, decline, flags)).build())
            .build()
        manager.notify(ID, notification)
    }

    fun cancel() = manager.cancel(ID)

    private fun intentData(id: String) = android.net.Uri.Builder().scheme("flint-call")
        .authority("incoming").appendPath(id).build()

    companion object {
        const val ID = 5
        const val CHANNEL = "flint-incoming"
        const val EXTRA_CALL_ID = "call_id"
    }
}
