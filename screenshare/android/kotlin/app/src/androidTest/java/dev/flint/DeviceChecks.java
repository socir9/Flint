package dev.flint;

import static org.junit.Assert.*;
import static androidx.test.platform.app.InstrumentationRegistry.getInstrumentation;

import android.content.Context;
import android.graphics.Bitmap;
import android.media.MediaMetadataRetriever;
import java.io.*;
import org.junit.Test;

/** Checks the Compose call service and decodes owned synthetic fixtures. */
public final class DeviceChecks {
    @Test public void testCallServiceHasMicrophoneTypeAndNoExternalEntryPoint() throws Exception {
        Context context=getInstrumentation().getTargetContext();
        android.content.pm.ServiceInfo info=context.getPackageManager().getServiceInfo(
            new android.content.ComponentName(context,CallForegroundService.class),0);
        assertFalse(info.exported);
        if(android.os.Build.VERSION.SDK_INT>=29)
            assertEquals(android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,info.getForegroundServiceType());
    }
    @Test public void testH264Decode() throws Exception {decode("h264.mp4");}
    @Test public void testHevcDecode() throws Exception {decode("hevc.mp4");}
    @Test public void testAv1Decode() throws Exception {decode("av1.mp4");}
    private void decode(String name) throws Exception {
        File file=new File(getInstrumentation().getTargetContext().getCacheDir(),"device-check-"+name);
        try(InputStream input=getInstrumentation().getContext().getAssets().open(name);OutputStream output=new FileOutputStream(file)) {
            byte[] buffer=new byte[8192];int count;while((count=input.read(buffer))!=-1)output.write(buffer,0,count);
        }
        MediaMetadataRetriever decoder=new MediaMetadataRetriever();
        try {
            decoder.setDataSource(file.getAbsolutePath());
            Bitmap frame=decoder.getFrameAtTime(250000,MediaMetadataRetriever.OPTION_CLOSEST);
            assertNotNull("Device must decode "+name,frame);assertEquals(160,frame.getWidth());assertEquals(90,frame.getHeight());
            assertTrue(frame.getPixel(20,20)!=frame.getPixel(140,70));frame.recycle();
        } finally {decoder.release();assertTrue(file.delete());}
    }
}
