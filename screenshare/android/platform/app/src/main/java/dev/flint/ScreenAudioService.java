package dev.flint;

import android.app.*;
import android.content.*;
import android.content.pm.ServiceInfo;
import android.os.IBinder;

/** Keeps consented playback capture alive when the user switches to the shared app. */
public final class ScreenAudioService extends Service {
    @Override public IBinder onBind(Intent intent) { return null; }
    @Override public int onStartCommand(Intent intent, int flags, int id) {
        NotificationManager manager=getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel("flint-stream-audio","Screen audio",NotificationManager.IMPORTANCE_LOW));
        Notification notification=new Notification.Builder(this,"flint-stream-audio")
            .setSmallIcon(R.drawable.ic_flint_notification).setContentTitle("Flint is sharing application audio")
            .setContentText("Stop screen sharing in Flint to stop audio capture.").setOngoing(true).build();
        startForeground(3,notification,ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE);
        return START_NOT_STICKY;
    }
    @Override public void onDestroy() { stopForeground(STOP_FOREGROUND_REMOVE); super.onDestroy(); }
}
