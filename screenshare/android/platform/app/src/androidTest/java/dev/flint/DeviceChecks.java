package dev.flint;

import android.test.InstrumentationTestCase;
import android.content.Context;
import android.content.ContextWrapper;
import android.graphics.Bitmap;
import android.media.MediaMetadataRetriever;
import java.io.*;
import java.nio.charset.StandardCharsets;

/** Own synthetic files only; no microphone, camera or personal media access. */
public final class DeviceChecks extends InstrumentationTestCase {
    public void testLocal24HourClock() throws Exception {
        android.content.Intent intent=new android.content.Intent(getInstrumentation().getTargetContext(),FlintActivity.class).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
        FlintActivity activity=(FlintActivity)getInstrumentation().startActivitySync(intent);
        long instant=1791726600000L;
        String expected=new java.text.SimpleDateFormat("HH:mm",java.util.Locale.ROOT).format(new java.util.Date(instant));
        String actual=activity.request("formatTime",Long.toString(instant));
        assertEquals(expected,actual);assertTrue(actual.matches("[0-2][0-9]:[0-5][0-9]"));
        assertFalse(activity.request("clock","").contains("AM"));
        assertFalse(activity.request("clock","").contains("PM"));
    }
    public void testProtectedSessionRoundtripAndCorruption() throws Exception {
        Context target=getInstrumentation().getTargetContext();
        File directory=new File(target.getNoBackupFilesDir(),"device-check-session");
        assertTrue(directory.isDirectory()||directory.mkdirs());
        Context isolated=new ContextWrapper(target){@Override public File getNoBackupFilesDir(){return directory;}};
        SessionStore store=new SessionStore(isolated);
        String cookie="synthetic-device-session-0123456789-ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        store.write(cookie);assertEquals(cookie,store.read());
        byte[] blob;
        try(FileInputStream input=new FileInputStream(new File(directory,"session.enc"))){blob=new byte[(int)new File(directory,"session.enc").length()];assertEquals(blob.length,input.read(blob));}
        assertFalse(new String(blob,StandardCharsets.UTF_8).contains(cookie));
        blob[blob.length-1]^=1;
        try(FileOutputStream output=new FileOutputStream(new File(directory,"session.enc"))){output.write(blob);}
        boolean rejected=false;try{store.read();}catch(Exception expected){rejected=true;}assertTrue("Corrupted encrypted session must fail closed",rejected);
        store.clear();assertEquals("",store.read());assertTrue(directory.delete());
    }
    public void testH264Decode() throws Exception {decode("h264.mp4");}
    public void testHevcDecode() throws Exception {decode("hevc.mp4");}
    public void testAv1Decode() throws Exception {decode("av1.mp4");}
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
