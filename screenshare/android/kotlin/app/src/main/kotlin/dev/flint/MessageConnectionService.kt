package dev.flint

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build

/** Keeps the signed-in chat session eligible for realtime delivery while minimized.
 * The activity owns the WebSocket. Removing the task ends both lifetimes. */
class MessageConnectionService : Service() {
    override fun onBind(intent: Intent?) = null

    private var running = false

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Returning to the app must not repost a dismissed notification.
        if (running) return START_NOT_STICKY
        val open = Intent(this, FlintActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        val notification = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_flint_notification)
            .setContentTitle("Flint")
            .setContentText("Keeping chat connected")
            .setCategory(Notification.CATEGORY_SERVICE)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(PendingIntent.getActivity(this, ID, open, PendingIntent.FLAG_IMMUTABLE))
            .build()
        // Visibility and notification permission can change between the
        // activity's request and delivery of this start command.
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING)
            } else {
                startForeground(ID, notification)
            }
            running = true
            if (!MessageNotifier.enabled(this) || !channelAllowed(this) ||
                !getSharedPreferences("appearance", MODE_PRIVATE).getBoolean("keepChatConnected", false)) {
                stopSelfResult(startId)
            }
        } catch (_: IllegalStateException) {
            stopSelfResult(startId)
        } catch (_: SecurityException) {
            stopSelfResult(startId)
        }
        return START_NOT_STICKY
    }

    companion object {
        const val ID = 1803
        const val CHANNEL = "flint_message_connection"

        fun channelAllowed(context: Context): Boolean {
            val manager = context.getSystemService(NotificationManager::class.java)
            if (manager.getNotificationChannel(CHANNEL) == null) {
                manager.createNotificationChannel(
                    NotificationChannel(CHANNEL, "Background messaging", NotificationManager.IMPORTANCE_LOW)
                )
            }
            return manager.getNotificationChannel(CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, MessageConnectionService::class.java))
        }
    }
}
