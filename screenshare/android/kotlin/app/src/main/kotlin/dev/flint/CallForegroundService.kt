package dev.flint

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper

/** The service keeps Android's notification and microphone lifetime scoped to the call owner. */
class CallForegroundService : Service() {
    private val main = Handler(Looper.getMainLooper())
    private var owner = ""
    private var lastStart = 0

    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        lastStart = startId
        val id = intent?.data?.lastPathSegment.orEmpty()
        val session = CallSession.peek()
        if (intent?.action == END) {
            session?.end(id)
            if (owner.isEmpty()) stopSelfResult(startId)
            return START_NOT_STICKY
        }
        if (session?.canStartService(id) != true) {
            if (owner.isEmpty()) stopSelfResult(startId)
            return START_NOT_STICKY
        }
        owner = id
        try {
            getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CHANNEL, "Active call", NotificationManager.IMPORTANCE_LOW)
            )
            val alert = notification(id, true)
            if (Build.VERSION.SDK_INT >= 29) startForeground(NOTIFICATION, alert, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
            else startForeground(NOTIFICATION, alert)
            if (!session.serviceReady(id, this)) {
                finish(id)
                session.serviceFailed(id)
            }
        } catch (_: Exception) {
            finish(id)
            session.serviceFailed(id)
        }
        return START_NOT_STICKY
    }

    private fun notification(id: String, muted: Boolean): Notification {
        val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val open = Intent(this, FlintActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .setData(intent(this, id).data)
        val stop = intent(this, id).setAction(END)
        return Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_flint_notification)
            .setContentTitle("Flint call in progress")
            .setContentText(if (muted) "Microphone muted" else "Microphone active")
            .setCategory(Notification.CATEGORY_CALL).setVisibility(Notification.VISIBILITY_PRIVATE)
            .setOngoing(true).setContentIntent(PendingIntent.getActivity(this, 0, open, flags))
            .addAction(Notification.Action.Builder(null, "End call", PendingIntent.getService(this, 0, stop, flags)).build())
            .build()
    }

    fun update(id: String, muted: Boolean) {
        if (Looper.myLooper() != Looper.getMainLooper()) { main.post { update(id, muted) }; return }
        if (owner == id) getSystemService(NotificationManager::class.java).notify(NOTIFICATION, notification(id, muted))
    }

    fun finish(id: String) {
        if (Looper.myLooper() != Looper.getMainLooper()) { main.post { finish(id) }; return }
        if (owner != id) return
        owner = ""
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelfResult(lastStart)
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        CallSession.peek()?.end(owner)
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        CallSession.peek()?.serviceDestroyed(owner, this)
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL = "flint-call"
        private const val END = "dev.flint.END_CALL"
        private const val NOTIFICATION = 4
        fun intent(context: Context, id: String) = Intent(context, CallForegroundService::class.java)
            .setData(Uri.Builder().scheme("flint-call").authority("session").appendPath(id).build())
    }
}
