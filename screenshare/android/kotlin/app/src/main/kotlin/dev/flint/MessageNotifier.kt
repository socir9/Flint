package dev.flint

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import java.time.Instant

internal fun RealtimeEvent.shouldNotify(userId: String, openConversation: String?, now: Instant): Boolean {
    if (type != "message.created" || conversationId.isEmpty() || actorId.isEmpty() ||
        actorId == userId || conversationId == openConversation || messageId.isEmpty()) return false
    val sent = runCatching { Instant.parse(occurredAt) }.getOrNull() ?: return false
    return sent >= now.minusSeconds(300)
}

internal class MessageNotifier(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val active = mutableSetOf<String>()

    init {
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Messages", NotificationManager.IMPORTANCE_HIGH))
    }

    fun show(conversation: String, sender: String?): Boolean {
        if (!enabled(context)) return false
        val open = Intent(context, FlintActivity::class.java)
            .setData(Uri.Builder().scheme("flint").authority("notification").appendPath(conversation).build())
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            .putExtra(CONVERSATION, conversation)
        val notification = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_flint_notification)
            .setContentTitle(sender?.takeIf(String::isNotBlank) ?: "Flint")
            .setContentText("New message")
            .setPublicVersion(Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_flint_notification).setContentTitle("Flint")
                .setContentText("New message").build())
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setCategory(Notification.CATEGORY_MESSAGE)
            .setAutoCancel(true)
            .setContentIntent(PendingIntent.getActivity(context, 0, open,
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            .build()
        try {
            manager.notify(conversation, ID, notification)
            active.add(conversation)
            return true
        } catch (_: SecurityException) {
            return false // Permission may be revoked between checking and posting.
        }
    }

    fun cancel(conversation: String) {
        manager.cancel(conversation, ID)
        active.remove(conversation)
    }

    fun clear() {
        // The system can outlive our process. Do not clear calls or service notifications.
        val posted = try { manager.activeNotifications } catch (_: SecurityException) { emptyArray() }
        posted.mapNotNullTo(active) { messageTag(it.id, it.notification.channelId, it.tag) }
        active.toList().forEach(::cancel)
    }

    companion object {
        const val CONVERSATION = "dev.flint.notification.conversation"
        const val CHANNEL = "flint_messages"

        fun enabled(context: Context): Boolean {
            val manager = context.getSystemService(NotificationManager::class.java)
            val channel = manager.getNotificationChannel(CHANNEL) ?: return false
            return manager.areNotificationsEnabled() && channel.importance != NotificationManager.IMPORTANCE_NONE
        }

        private const val ID = 1802

        internal fun messageTag(id: Int, channel: String?, tag: String?): String? =
            tag?.takeIf { id == ID && channel == CHANNEL }
    }
}
