package dev.flint;

import android.app.*;
import android.content.*;
import android.content.pm.ServiceInfo;
import android.net.Uri;
import android.os.Build;
import android.os.IBinder;
import android.os.Handler;
import android.os.Looper;

/** OS lifetime anchor only. Room, credentials and microphone belong to CallSession. */
public final class CallForegroundService extends Service {
    private static final String CHANNEL = "flint-call";
    private static final String END = "dev.flint.END_CALL";
    private final Handler main = new Handler(Looper.getMainLooper());
    private String owner = "";
    private int lastStart;
    static Intent intent(Context context, String token) {
        return new Intent(context, CallForegroundService.class)
            .setData(new Uri.Builder().scheme("flint-call").authority("session").appendPath(token).build());
    }
    @Override public IBinder onBind(Intent intent) { return null; }
    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        lastStart = startId;
        String token = intent == null || intent.getData() == null ? "" : intent.getData().getLastPathSegment();
        CallSession session = CallSession.peek();
        if (END.equals(intent == null ? null : intent.getAction())) {
            if (session != null) session.end(token);
            if (owner.isEmpty()) stopSelfResult(startId);
            return START_NOT_STICKY;
        }
        if (session == null || !session.canStartService(token)) {
            if (owner.isEmpty()) stopSelfResult(startId);
            return START_NOT_STICKY;
        }
        owner = token;
        try {
            getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, "Active call", NotificationManager.IMPORTANCE_LOW));
            Notification notification = notification(token, true);
            if (Build.VERSION.SDK_INT >= 29) startForeground(4, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
            else startForeground(4, notification);
            if (!session.serviceReady(token, this)) { finish(token); session.serviceFailed(token); }
        } catch (Exception failure) {
            finish(token); session.serviceFailed(token);
        }
        return START_NOT_STICKY;
    }
    private Notification notification(String token, boolean muted) {
        Intent open = new Intent(this, FlintActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
        open.setData(intent(this, token).getData());
        PendingIntent content = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        PendingIntent end = PendingIntent.getService(this, 0, intent(this, token).setAction(END), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_flint_notification)
            .setContentTitle("Flint call in progress").setContentText(muted ? "Microphone muted" : "Microphone active")
            .setCategory(Notification.CATEGORY_CALL).setVisibility(Notification.VISIBILITY_PRIVATE)
            .setOngoing(true).setContentIntent(content).addAction(new Notification.Action.Builder(
                null, "End call", end).build()).build();
    }
    public void update(String token, boolean muted) {
        if (Looper.myLooper() != Looper.getMainLooper()) { main.post(() -> update(token, muted)); return; }
        if (owner.equals(token)) getSystemService(NotificationManager.class).notify(4, notification(token, muted));
    }
    public void finish(String token) {
        // Serialize token check + stop against onStartCommand, including JNI worker callers.
        if (Looper.myLooper() != Looper.getMainLooper()) { main.post(() -> finish(token)); return; }
        if (!owner.equals(token)) return;
        owner = ""; stopForeground(STOP_FOREGROUND_REMOVE); stopSelfResult(lastStart);
    }
    @Override public void onTaskRemoved(Intent rootIntent) {
        CallSession session = CallSession.peek();
        if (session != null) session.end(owner);
        super.onTaskRemoved(rootIntent);
    }
    @Override public void onDestroy() {
        CallSession session = CallSession.peek();
        if (session != null) session.serviceDestroyed(owner, this);
        stopForeground(STOP_FOREGROUND_REMOVE); super.onDestroy();
    }
}
