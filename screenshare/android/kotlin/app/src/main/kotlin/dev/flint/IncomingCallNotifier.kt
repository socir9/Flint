package dev.flint

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent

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
        val decline = Intent(context, FlintActivity::class.java).setAction(ACTION_DECLINE)
            .putExtra(EXTRA_CALL_ID, invite.id).setData(intentData(invite.id))
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_flint_notification)
            .setContentTitle(caller)
            .setContentText("Incoming call")
            .setCategory(Notification.CATEGORY_CALL)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setOngoing(true)
            .setContentIntent(PendingIntent.getActivity(context, 0, open, flags))
            .addAction(Notification.Action.Builder(null, "Answer", PendingIntent.getActivity(context, 1, open, flags)).build())
            .addAction(Notification.Action.Builder(null, "Decline", PendingIntent.getActivity(context, 2, decline, flags)).build())
            .build()
        manager.notify(ID, notification)
    }

    fun cancel() = manager.cancel(ID)

    private fun intentData(id: String) = android.net.Uri.Builder().scheme("flint-call")
        .authority("incoming").appendPath(id).build()

    companion object {
        const val ID = 5
        const val CHANNEL = "flint-incoming"
        const val ACTION_DECLINE = "dev.flint.DECLINE_CALL"
        const val EXTRA_CALL_ID = "call_id"
    }
}
