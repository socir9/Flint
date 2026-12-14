package dev.flint;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.hardware.display.*;
import android.media.Image;
import android.media.ImageReader;
import android.media.projection.*;
import android.os.*;
import android.util.DisplayMetrics;
import org.json.JSONObject;
import java.nio.ByteBuffer;

/** MediaProjection always uses explicit OS consent and a visible notification. */
public class CaptureService extends Service {
    public static volatile String state = "stopped";
    private static final Object frameLock = new Object();
    private static Bitmap latest;
    private MediaProjection projection;
    private VirtualDisplay display;
    private ImageReader reader;
    private HandlerThread thread;
    private long lastFrame;
    private int width,height;
    private boolean closing;

    @Override public IBinder onBind(Intent intent){return null;}
    @Override public int onStartCommand(Intent intent,int flags,int startId){
        if(intent==null){stopSelf();return START_NOT_STICKY;}
        try{
            NotificationManager notifications=(NotificationManager)getSystemService(NOTIFICATION_SERVICE);
            notifications.createNotificationChannel(new NotificationChannel("flint-capture","Screen sharing",NotificationManager.IMPORTANCE_LOW));
            PendingIntent open=PendingIntent.getActivity(this,0,new Intent(this,FlintActivity.class),PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT);
            Notification notification=new Notification.Builder(this,"flint-capture").setSmallIcon(R.drawable.ic_flint_notification).setContentTitle("Flint is sharing your screen").setContentText("Tap to return to your call and stop sharing.").setContentIntent(open).setOngoing(true).build();
            startForeground(1,notification);
            Intent consent=intent.getParcelableExtra("projection");
            MediaProjectionManager manager=(MediaProjectionManager)getSystemService(MEDIA_PROJECTION_SERVICE);
            projection=manager.getMediaProjection(intent.getIntExtra("resultCode",Activity.RESULT_CANCELED),consent);
            if(projection==null)throw new IllegalStateException("Screen-capture consent is unavailable.");
            projection.registerCallback(new MediaProjection.Callback(){@Override public void onStop(){stopSelf();}},new Handler(Looper.getMainLooper()));
            DisplayMetrics metrics=getResources().getDisplayMetrics();width=metrics.widthPixels;height=metrics.heightPixels;
            JSONObject options=new JSONObject(intent.getStringExtra("options"));
            String resolution=options.optString("resolution","source");
            if(resolution.contains("x")){String[] parts=resolution.split("x");int w=Integer.parseInt(parts[0]),h=Integer.parseInt(parts[1]);if(width<height){width=h;height=w;}else{width=w;height=h;}}
            thread=new HandlerThread("flint-capture");thread.start();
            reader=ImageReader.newInstance(width,height,PixelFormat.RGBA_8888,2);
            reader.setOnImageAvailableListener(images->{
                Image image=images.acquireLatestImage();if(image==null)return;
                try{
                    // The preview is sampled at 10fps; transport/encoder settings
                    // stay separate from this small UI thumbnail.
                    long now=SystemClock.elapsedRealtime();if(now-lastFrame<100)return;lastFrame=now;
                    Image.Plane plane=image.getPlanes()[0];int stride=plane.getPixelStride(),row=plane.getRowStride();
                    if(stride!=4)return;
                    // Sample directly from the strided buffer into a small
                    // preview. This also avoids last-row padding underflow and
                    // allocating a second full-resolution screen bitmap.
                    ByteBuffer buffer=plane.getBuffer();
                    float scale=Math.min(480f/width,480f/height);
                    int outWidth=Math.max(1,(int)(width*scale)),outHeight=Math.max(1,(int)(height*scale));
                    int[] pixels=new int[outWidth*outHeight];
                    for(int y=0;y<outHeight;y++){
                        int sourceY=y*height/outHeight;
                        for(int x=0;x<outWidth;x++){
                            int offset=sourceY*row+(x*width/outWidth)*stride;
                            int r=buffer.get(offset)&255,g=buffer.get(offset+1)&255,b=buffer.get(offset+2)&255,a=buffer.get(offset+3)&255;
                            pixels[y*outWidth+x]=(a<<24)|(r<<16)|(g<<8)|b;
                        }
                    }
                    Bitmap small=Bitmap.createBitmap(pixels,outWidth,outHeight,Bitmap.Config.ARGB_8888);
                    synchronized(frameLock){if(latest!=null)latest.recycle();latest=small;}
                }catch(Exception error){state="denied";stopSelf();}finally{image.close();}
            },new Handler(thread.getLooper()));
            display=projection.createVirtualDisplay("Flint",width,height,metrics.densityDpi,DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,reader.getSurface(),null,null);
            state="active";
        }catch(Exception error){state="denied";stopSelf();}
        return START_NOT_STICKY;
    }
    public static byte[] frame(int width,int height){synchronized(frameLock){return latest==null?null:FlintActivity.rgba(latest,width,height);}}
    @Override public void onDestroy(){
        if(closing)return;closing=true;
        if(display!=null){display.release();display=null;}
        if(reader!=null){reader.close();reader=null;}
        if(projection!=null){projection.stop();projection=null;}
        if(thread!=null){thread.quitSafely();thread=null;}
        synchronized(frameLock){if(latest!=null){latest.recycle();latest=null;}}
        if(!state.equals("denied"))state="stopped";
        stopForeground(STOP_FOREGROUND_REMOVE);super.onDestroy();
    }
}
