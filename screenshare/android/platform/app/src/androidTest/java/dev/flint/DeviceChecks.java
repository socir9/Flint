package dev.flint;

import android.test.InstrumentationTestCase;
import android.content.Context;
import android.content.ContextWrapper;
import android.graphics.Bitmap;
import android.media.MediaMetadataRetriever;
import java.io.*;
import java.nio.charset.StandardCharsets;

/** Owned synthetic files and explicitly authorized, scoped device-audio checks. */
public final class DeviceChecks extends InstrumentationTestCase {
    private FlintActivity startFlintActivity() throws Exception {
        android.app.Instrumentation.ActivityMonitor monitor=getInstrumentation().addMonitor(FlintActivity.class.getName(),null,false);
        try {
            getInstrumentation().getTargetContext().startActivity(new android.content.Intent(getInstrumentation().getTargetContext(),FlintActivity.class)
                .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK|android.content.Intent.FLAG_ACTIVITY_CLEAR_TASK));
            android.app.Activity activity=monitor.waitForActivityWithTimeout(10000);
            assertNotNull("Native activity must start within 10 seconds",activity);
            return (FlintActivity)activity;
        } finally { getInstrumentation().removeMonitor(monitor); }
    }
    public void testCallServiceHasMicrophoneTypeAndNoExternalEntryPoint() throws Exception {
        Context context=getInstrumentation().getTargetContext();
        android.content.pm.ServiceInfo info=context.getPackageManager().getServiceInfo(
            new android.content.ComponentName(context,CallForegroundService.class),0);
        assertFalse(info.exported);
        if(android.os.Build.VERSION.SDK_INT>=29)
            assertEquals(android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,info.getForegroundServiceType());
    }
    public void testActivityRecreationReusesOwnerWithoutStartingMedia() throws Exception {
        FlintActivity first=startFlintActivity();
        CallSession session=CallSession.get(first);
        assertFalse("Run on an idle test account",session.getBridge().isConnected());
        android.app.Instrumentation.ActivityMonitor monitor=getInstrumentation().addMonitor(FlintActivity.class.getName(),null,false);
        try {
            getInstrumentation().runOnMainSync(first::recreate);
            android.app.Activity next=monitor.waitForActivityWithTimeout(10000);
            assertNotNull(next);
            assertSame(session,CallSession.get(next));
            assertFalse(session.getBridge().isConnected());
            assertFalse(session.state().getBoolean("foregroundServiceRunning"));
        } finally { getInstrumentation().removeMonitor(monitor); }
    }
    public void testNativeOriginalImageRetainsDimensionsAndPixels() throws Exception {
        Context context=getInstrumentation().getTargetContext();
        File file=new File(context.getCacheDir(),"native-original-image.png");
        Bitmap source=Bitmap.createBitmap(3840,2160,Bitmap.Config.ARGB_8888);
        source.eraseColor(android.graphics.Color.rgb(30,80,160));
        source.setPixel(900,600,android.graphics.Color.rgb(240,20,70));
        try {
            try(OutputStream output=new FileOutputStream(file)){assertTrue(source.compress(Bitmap.CompressFormat.PNG,100,output));}
            FlintActivity activity=startFlintActivity();
            org.json.JSONObject info=new org.json.JSONObject(activity.request("imageInfo",file.getAbsolutePath()));
            assertEquals(3840,info.getInt("width"));assertEquals(2160,info.getInt("height"));
            byte[] pixels=activity.frame(file.getAbsolutePath(),0,3840,2160);
            assertNotNull(pixels);assertEquals(3840*2160*4,pixels.length);
            int offset=(600*3840+900)*4;
            assertEquals(240,pixels[offset]&255);assertEquals(20,pixels[offset+1]&255);
            assertEquals(70,pixels[offset+2]&255);assertEquals(255,pixels[offset+3]&255);
        }finally{source.recycle();file.delete();}
    }
    public void testNativeOriginalImageAppliesExifRotation() throws Exception {
        Context context=getInstrumentation().getTargetContext();
        File file=new File(context.getCacheDir(),"native-rotated-image.jpg");
        Bitmap source=Bitmap.createBitmap(320,180,Bitmap.Config.ARGB_8888);
        source.eraseColor(android.graphics.Color.rgb(30,80,160));
        try {
            try(OutputStream output=new FileOutputStream(file)){assertTrue(source.compress(Bitmap.CompressFormat.JPEG,95,output));}
            android.media.ExifInterface exif=new android.media.ExifInterface(file.getAbsolutePath());
            exif.setAttribute(android.media.ExifInterface.TAG_ORIENTATION,Integer.toString(android.media.ExifInterface.ORIENTATION_ROTATE_90));exif.saveAttributes();
            FlintActivity activity=startFlintActivity();
            org.json.JSONObject info=new org.json.JSONObject(activity.request("imageInfo",file.getAbsolutePath()));
            assertEquals(180,info.getInt("width"));assertEquals(320,info.getInt("height"));
            assertEquals(180*320*4,activity.frame(file.getAbsolutePath(),0,180,320).length);
        }finally{source.recycle();file.delete();}
    }

    public void testOriginalVideoKeepsFramesDuringVolumeChanges() throws Exception {
        Context context=getInstrumentation().getTargetContext();File movie=new File(context.getCacheDir(),"flint-device-smooth.mp4");
        try(InputStream in=getInstrumentation().getContext().getAssets().open("smooth.mp4");OutputStream out=new FileOutputStream(movie)){byte[] buffer=new byte[65536];int n;while((n=in.read(buffer))!=-1)out.write(buffer,0,n);}
        FlintActivity activity=startFlintActivity();
        try{
            activity.request("mediaOpen",new org.json.JSONObject().put("path",movie.getAbsolutePath()).put("nativeVideo",true).put("volume",0).toString());
            org.json.JSONObject before=null;long deadline=System.currentTimeMillis()+10000;
            while(System.currentTimeMillis()<deadline){before=new org.json.JSONObject(activity.request("mediaState",""));if(before.optInt("frames")>=10)break;Thread.sleep(25);}
            assertNotNull(before);assertTrue(before.toString(),before.optInt("frames")>=10);assertEquals(1920,before.getInt("width"));assertEquals(1080,before.getInt("height"));
            for(int i=0;i<12;i++){activity.request("mediaVolume",Integer.toString(i%3*40));Thread.sleep(100);}
            org.json.JSONObject after=new org.json.JSONObject(activity.request("mediaState",""));
            assertTrue(after.toString(),after.getInt("frames")-before.getInt("frames")>=40);assertTrue(after.getInt("position")>before.getInt("position")+800);assertTrue(after.getBoolean("playing"));
            android.util.Log.i("FlintDeviceCheck","hardware_video_frames="+(after.getInt("frames")-before.getInt("frames"))+" position_delta_ms="+(after.getInt("position")-before.getInt("position")));
        }finally{activity.request("mediaStop","");movie.delete();}
    }
    public void testScopedWindowsAndroidConnection() throws Exception {
        Context context=getInstrumentation().getTargetContext();FlintActivity activity=startFlintActivity();
        String config;try(InputStream in=getInstrumentation().getContext().getAssets().open("phone-grant.private.json")){ByteArrayOutputStream out=new ByteArrayOutputStream();byte[] b=new byte[4096];int n;while((n=in.read(b))!=-1)out.write(b,0,n);config=out.toString("UTF-8");}
        org.json.JSONObject grant=new org.json.JSONObject(config).put("id","flint-device-acceptance").put("microphone",true).put("bitrate",128000);
        try {
            assertEquals("OK",activity.request("rtcConnect",grant.toString()));long deadline=System.currentTimeMillis()+15000;org.json.JSONObject state=null;
            while(System.currentTimeMillis()<deadline){state=new org.json.JSONObject(activity.request("rtcState","flint-device-acceptance"));if(state.optBoolean("connected"))break;Thread.sleep(100);}
            assertNotNull(state);assertTrue("Physical Android must join the scoped room",state.optBoolean("connected"));
            long audioDeadline=System.currentTimeMillis()+8000;
            while(System.currentTimeMillis()<audioDeadline){state=new org.json.JSONObject(activity.request("rtcState","flint-device-acceptance"));if(state.optInt("remoteAudioTracks")>0)break;Thread.sleep(100);}
            assertTrue("Android must subscribe to Windows microphone publication",state.optInt("remoteAudioTracks")>0);
            android.util.Log.i("FlintDeviceCheck","physical_android_rtc_connected=true windows_audio_subscribed=true");Thread.sleep(9000);
        }finally{activity.request("rtcClose",new org.json.JSONObject().put("id","flint-device-acceptance").toString());}
    }
    public void testScopedMicrophonePublicationAndMute() throws Exception {
        Context context=getInstrumentation().getTargetContext();
        FlintActivity activity=startFlintActivity();
        String config;
        try(InputStream in=getInstrumentation().getContext().getAssets().open("phone-grant.private.json")){config=new String(in.readAllBytes(),StandardCharsets.UTF_8);}
        org.json.JSONObject grant=new org.json.JSONObject(config);
        org.json.JSONArray inputs=new org.json.JSONObject(activity.request("devices","")).getJSONArray("microphones");
        assertTrue("A physical input must exist",inputs.length()>0);
        String input=inputs.getJSONObject(0).getString("id");
        assertEquals("OK",activity.request("audioRoute",input));
        assertEquals("OK",activity.request("microphone","start"));
        double level=0;long deadline=System.currentTimeMillis()+2000;
        while(System.currentTimeMillis()<deadline){String value=activity.request("microphoneLevel","");assertFalse(value,value.startsWith("ERROR:"));level=Math.max(level,Double.parseDouble(value));if(level>0)break;Thread.sleep(50);}
        assertTrue("Physical microphone must produce nonzero samples",level>0);
        final String call="flint-pr179-microphone";
        try {
            assertEquals("OK",activity.request("rtcConnect",new org.json.JSONObject().put("id",call).put("url",grant.getString("url")).put("token",grant.getString("token")).put("microphone",false).put("device",input).toString()));
            deadline=System.currentTimeMillis()+10000;
            org.json.JSONObject state=null;
            while(System.currentTimeMillis()<deadline){state=new org.json.JSONObject(activity.request("rtcState",call));if(state.optBoolean("connected"))break;assertEquals("",state.optString("error"));Thread.sleep(50);}
            assertTrue(state!=null&&state.optBoolean("connected"));
            assertFalse("Receive-only join must not publish a microphone",state.optBoolean("microphoneEnabled"));
            assertTrue("The separate tester must stop before WebRTC starts",activity.request("microphoneLevel","").contains("stopped for the call"));
            assertTrue(activity.request("microphone","start").startsWith("ERROR:"));
            for(int request=1;request<=3;request++){
                boolean muted=request==2;
                assertEquals("OK",activity.request("rtcMute",new org.json.JSONObject().put("id",call).put("muted",muted).put("muteRequest",request).toString()));
                deadline=System.currentTimeMillis()+3000;
                while(System.currentTimeMillis()<deadline){state=new org.json.JSONObject(activity.request("rtcState",call));if(state.optBoolean("microphoneEnabled")==!muted)break;assertEquals("",state.optString("error"));Thread.sleep(50);}
                assertEquals(!muted,state.optBoolean("microphoneEnabled"));
                Thread.sleep(300);
            }
            assertTrue("Windows audio must reach Android",state.optInt("remoteAudioTracks")>0);
            Thread.sleep(3500);
            android.util.Log.i("FlintDeviceCheck","microphone_meter_nonzero=true receive_only_then_unmute=true mute_unmute=true windows_audio_subscribed=true");
        } finally {
            activity.request("microphone","stop");
            activity.request("rtcClose",new org.json.JSONObject().put("id",call).toString());
        }
    }
    private org.json.JSONObject audioGrant(String id) throws Exception {
        try(InputStream in=getInstrumentation().getContext().getAssets().open("phone-grant.private.json")) {
            return new org.json.JSONObject(new String(in.readAllBytes(),StandardCharsets.UTF_8)).put("id",id).put("microphone",false).put("bitrate",128000);
        }
    }
    private void waitConnected(FlintActivity activity,String id) throws Exception {
        long until=System.currentTimeMillis()+15000;
        while(System.currentTimeMillis()<until) { if(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("connected"))return;Thread.sleep(100); }
        fail("Fixture media must connect");
    }
    public void testPhoneApplicationAudioWithMutedMicrophone() throws Exception {
        FlintActivity activity=startFlintActivity();String id="flint-device-system-audio";
        android.media.AudioTrack tone=null;
        try {
            assertEquals("OK",activity.request("rtcConnect",audioGrant(id).toString()));waitConnected(activity,id);Thread.sleep(700);
            assertEquals("OK",activity.request("rtcCaptureRequest",new org.json.JSONObject().put("id",id).put("source","screen").put("generation",1).toString()));
            assertEquals("OK",activity.request("rtcVideo",new org.json.JSONObject().put("id",id).put("camera",false).put("device","").put("resolution","1280x720").put("fps",30).put("bitrate",3000000).put("codec","h264").put("generation",1).put("captureAudio",true).put("audioBitrate",128000).toString()));
            long until=System.currentTimeMillis()+60000;
            while(System.currentTimeMillis()<until) { if(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("screenAudioActive"))break;Thread.sleep(100); }
            org.json.JSONObject state=new org.json.JSONObject(activity.request("rtcState",id));
            assertTrue(state.toString(),state.optBoolean("screenAudioActive"));assertFalse("Starting screen audio must not unmute microphone",state.optBoolean("microphoneEnabled"));
            short[] pcm=new short[48000];for(int n=0;n<pcm.length;n++)pcm[n]=(short)(Math.sin(n*2*Math.PI*440/48000)*7000);
            tone=new android.media.AudioTrack.Builder().setAudioAttributes(new android.media.AudioAttributes.Builder()
                .setUsage(android.media.AudioAttributes.USAGE_MEDIA).setContentType(android.media.AudioAttributes.CONTENT_TYPE_MUSIC)
                .setAllowedCapturePolicy(android.media.AudioAttributes.ALLOW_CAPTURE_BY_ALL).build())
                .setAudioFormat(new android.media.AudioFormat.Builder().setEncoding(android.media.AudioFormat.ENCODING_PCM_16BIT).setSampleRate(48000).setChannelMask(android.media.AudioFormat.CHANNEL_OUT_MONO).build())
                .setTransferMode(android.media.AudioTrack.MODE_STATIC).setBufferSizeInBytes(pcm.length*2).build();
            assertEquals(pcm.length,tone.write(pcm,0,pcm.length));tone.setLoopPoints(0,pcm.length,-1);tone.play();Thread.sleep(6500);
            activity.request("rtcVideoStop",new org.json.JSONObject().put("id",id).put("source","screen").put("generation",1).toString());Thread.sleep(1000);
            state=new org.json.JSONObject(activity.request("rtcState",id));assertFalse(state.optBoolean("screenAudioActive"));assertFalse(state.optBoolean("microphoneEnabled"));
            android.util.Log.i("FlintDeviceCheck","screen_audio_with_muted_microphone=true stop_released=true");
        } finally { if(tone!=null){tone.stop();tone.release();}activity.request("rtcClose",id); }
    }
    public void testPreviewCadenceAcrossIdleFrames() throws Exception {
        FlintActivity activity=startFlintActivity();activity.request("rtcCodecs","");
        java.util.concurrent.atomic.AtomicInteger count=new java.util.concurrent.atomic.AtomicInteger();
        AndroidVideoEngine engine=new AndroidVideoEngine(pixels->kotlin.Unit.INSTANCE,pixels->{count.incrementAndGet();return kotlin.Unit.INSTANCE;});
        try {
            long until=android.os.SystemClock.elapsedRealtime()+1200;
            while(android.os.SystemClock.elapsedRealtime()<until) {
                livekit.org.webrtc.JavaI420Buffer buffer=livekit.org.webrtc.JavaI420Buffer.allocate(64,64);
                livekit.org.webrtc.VideoFrame frame=new livekit.org.webrtc.VideoFrame(buffer,0,System.nanoTime());
                engine.preview(frame);frame.release();Thread.sleep(10);
            }
            Thread.sleep(150);int frames=count.get();
            assertTrue("Actual GPU frames must arrive: "+frames,frames>=3);
            assertTrue("Sparse arrivals must not reset the 10fps preview cap: "+frames,frames<=16);
            android.util.Log.i("FlintDeviceCheck","paced_preview_frames="+frames);
        } finally {engine.close();}
    }
    public void testGalleryPlaybackWhileFlintBackground() throws Exception {
        FlintActivity activity=startFlintActivity();String id="flint-device-gallery-audio";android.net.Uri movie=null;
        try {
            android.content.ContentValues values=new android.content.ContentValues();
            values.put(android.provider.MediaStore.Video.Media.DISPLAY_NAME,"Flint-generated-stream-check.mp4");values.put(android.provider.MediaStore.Video.Media.MIME_TYPE,"video/mp4");
            values.put(android.provider.MediaStore.Video.Media.RELATIVE_PATH,"Movies/Flint-check");values.put(android.provider.MediaStore.Video.Media.IS_PENDING,1);
            movie=activity.getContentResolver().insert(android.provider.MediaStore.Video.Media.EXTERNAL_CONTENT_URI,values);assertNotNull(movie);
            try(InputStream in=getInstrumentation().getContext().getAssets().open("gallery-fixture.mp4");OutputStream out=activity.getContentResolver().openOutputStream(movie)){in.transferTo(out);}
            values.clear();values.put(android.provider.MediaStore.Video.Media.IS_PENDING,0);activity.getContentResolver().update(movie,values,null,null);
            assertEquals("OK",activity.request("rtcConnect",audioGrant(id).toString()));waitConnected(activity,id);Thread.sleep(700);
            java.lang.reflect.Field bridgeField=FlintActivity.class.getDeclaredField("rtc");bridgeField.setAccessible(true);
            java.lang.reflect.Field roomField=RealtimeBridge.class.getDeclaredField("room");roomField.setAccessible(true);
            io.livekit.android.room.Room liveRoom=(io.livekit.android.room.Room)roomField.get(bridgeField.get(activity));
            ((livekit.org.webrtc.audio.JavaAudioDeviceModule)liveRoom.getLkObjects().getAudioDeviceModule()).setMicrophoneMute(true);
            assertEquals("OK",activity.request("rtcMute",new org.json.JSONObject().put("id",id).put("muted",false).put("muteRequest",1).toString()));
            Thread.sleep(500);
            assertTrue(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("microphoneEnabled"));
            assertEquals("OK",activity.request("rtcCaptureRequest",new org.json.JSONObject().put("id",id).put("source","screen").put("generation",1).toString()));
            assertEquals("OK",activity.request("rtcVideo",new org.json.JSONObject().put("id",id).put("camera",false).put("device","").put("resolution","source").put("fps",60).put("bitrate",20000000).put("codec","h264").put("generation",1).put("captureAudio",true).put("audioBitrate",128000).toString()));
            long until=System.currentTimeMillis()+60000;
            while(System.currentTimeMillis()<until){if(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("screenAudioActive"))break;Thread.sleep(100);}
            assertTrue(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("screenAudioActive"));
            long previewStart=new org.json.JSONObject(activity.request("rtcState",id)).optLong("localVideoFrames");
            Thread.sleep(1200);
            long previewAdded=new org.json.JSONObject(activity.request("rtcState",id)).optLong("localVideoFrames")-previewStart;
            assertTrue("Foreground preview must respect the 10fps cap: "+previewAdded,previewAdded<=16);
            android.net.Uri play=movie;
            getInstrumentation().runOnMainSync(()->activity.startActivity(new android.content.Intent(android.content.Intent.ACTION_VIEW)
                .setDataAndType(play,"video/mp4").setClassName("com.sec.android.gallery3d","com.sec.android.gallery3d.app.GalleryActivity").addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION|android.content.Intent.FLAG_ACTIVITY_NEW_TASK)));
            Thread.sleep(1800);
            // Device fixture only: Samsung's observed gallery preview starts muted.
            // Enable its speaker control before asserting captured PCM.
            getInstrumentation().getUiAutomation().executeShellCommand("input tap 1320 2495").close();
            long backgroundStart=new org.json.JSONObject(activity.request("rtcState",id)).optLong("localVideoFrames");
            Thread.sleep(18000);
            org.json.JSONObject state=new org.json.JSONObject(activity.request("rtcState",id));
            assertTrue(state.optBoolean("microphoneEnabled"));assertTrue(state.toString(),state.optBoolean("screenAudioActive"));
            long backgroundAdded=state.optLong("localVideoFrames")-backgroundStart;
            assertTrue("Background preview must not keep GPU readback running: "+backgroundAdded,backgroundAdded<=2);
            assertEquals("Screen capture must stay active in the background","active",state.getJSONObject("screen").getString("phase"));
            assertEquals(60,state.optInt("screenTargetFps"));
            assertTrue("Gallery audio must reach the projection capture: "+state.toString(),state.optJSONObject("screenAudioCapture").optLong("nonzeroFrames")>=200);
            android.util.Log.i("FlintDeviceCheck","preview_foreground_added="+previewAdded+" preview_background_added="+backgroundAdded);
            android.util.Log.i("FlintDeviceCheck","gallery_background_stream_state="+state.toString());
        } finally {
            activity.request("rtcVideoStop",new org.json.JSONObject().put("id",id).put("source","screen").put("generation",1).toString());activity.request("rtcClose",id);
            if(movie!=null)activity.getContentResolver().delete(movie,null,null);
            getInstrumentation().getTargetContext().startActivity(new android.content.Intent(activity,FlintActivity.class).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK));
        }
    }
    public void testWindowsPlaybackAudioReachesPhone() throws Exception {
        FlintActivity activity=startFlintActivity();String id="flint-device-system-audio-receive";
        try {
            assertEquals("OK",activity.request("rtcConnect",audioGrant(id).toString()));waitConnected(activity,id);
            long until=System.currentTimeMillis()+20000;org.json.JSONObject state=new org.json.JSONObject();
            while(System.currentTimeMillis()<until) { state=new org.json.JSONObject(activity.request("rtcState",id));if(state.optLong("screenAudioNonzero")>=200)break;Thread.sleep(100); }
            assertTrue("Real Windows loopback PCM must reach Android: "+state.toString(),state.optLong("screenAudioNonzero")>=200);
            assertFalse(state.optBoolean("microphoneEnabled"));
            activity.request("rtcVolumes",new org.json.JSONObject().put("id",id).put("screen",0).put("voice",1).toString());Thread.sleep(150);
            assertEquals(0.0,new org.json.JSONObject(activity.request("rtcState",id)).optDouble("screenVolume"));
            activity.request("rtcVolumes",new org.json.JSONObject().put("id",id).put("screen",1).put("voice",0).toString());Thread.sleep(150);
            assertEquals(1.0,new org.json.JSONObject(activity.request("rtcState",id)).optDouble("screenVolume"));
            android.util.Log.i("FlintDeviceCheck","windows_loopback_receive_frames="+state.optLong("screenAudioFrames")+" nonzero="+state.optLong("screenAudioNonzero"));
        } finally { activity.request("rtcClose",id); }
    }
    public void testScopedPortraitScreenShare() throws Exception {
        FlintActivity activity=startFlintActivity();
        android.view.View fixture=new android.view.View(activity){
            @Override protected void onDraw(android.graphics.Canvas canvas){
                android.graphics.Paint paint=new android.graphics.Paint();
                for(int i=0;i<32;i++){int phase=(i+(int)(android.os.SystemClock.uptimeMillis()/100))%32;paint.setColor(android.graphics.Color.rgb(phase*8,255-phase*7,40+phase*5));canvas.drawRect(0,getHeight()*i/32f,getWidth(),getHeight()*(i+1)/32f,paint);}
                paint.setColor(android.graphics.Color.WHITE);paint.setTextSize(90);canvas.drawText("Flint screen test",50,300,paint);
                long clock=System.currentTimeMillis();
                for(int bit=0;bit<32;bit++){paint.setColor(((clock>>>bit)&1)!=0?android.graphics.Color.WHITE:android.graphics.Color.BLACK);canvas.drawRect(getWidth()*bit/32f,getHeight()/4f,getWidth()*(bit+1)/32f,getHeight()/3f,paint);}
                int[] bars={android.graphics.Color.rgb(240,20,20),android.graphics.Color.rgb(20,240,20),android.graphics.Color.rgb(20,20,240),android.graphics.Color.rgb(160,160,160)};
                for(int bar=0;bar<4;bar++){paint.setColor(bars[bar]);canvas.drawRect(getWidth()*bar/4f,getHeight()*.40f,getWidth()*(bar+1)/4f,getHeight()*.60f,paint);}
                postInvalidateDelayed(20);
            }
        };
        android.app.Dialog testDisplay=new android.app.Dialog(activity,android.R.style.Theme_Material_NoActionBar_Fullscreen);
        getInstrumentation().runOnMainSync(()->{testDisplay.setContentView(fixture);testDisplay.show();});
        String config;
        try(InputStream in=getInstrumentation().getContext().getAssets().open("phone-grant.private.json")){config=new String(in.readAllBytes(),StandardCharsets.UTF_8);}
        String id="flint-device-screen-check";
        try {
            org.json.JSONObject grant=new org.json.JSONObject(config).put("id",id).put("microphone",false).put("bitrate",128000);
            assertEquals("OK",activity.request("rtcConnect",grant.toString()));
            long deadline=System.currentTimeMillis()+15000;
            while(!new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("connected")&&System.currentTimeMillis()<deadline)Thread.sleep(100);
            assertTrue(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("connected"));
            Thread.sleep(1500);
            assertEquals("OK",activity.request("rtcCaptureRequest",new org.json.JSONObject().put("id",id).put("source","screen").put("generation",1).toString()));
            assertEquals("OK",activity.request("rtcVideo",new org.json.JSONObject().put("id",id).put("camera",false).put("device","").put("resolution","source").put("fps",60).put("bitrate",40000000).put("codec","h264").put("generation",1).toString()));
            deadline=System.currentTimeMillis()+60000;
            while(System.currentTimeMillis()<deadline){
                org.json.JSONObject state=new org.json.JSONObject(activity.request("rtcState",id));
                if(state.optLong("localVideoFrames")>=8)break;
                Thread.sleep(100);
            }
            org.json.JSONObject state=new org.json.JSONObject(activity.request("rtcState",id));
            assertEquals("",state.optString("error"));assertTrue("Actual local track frames must drive preview",state.optLong("localVideoFrames")>=8);
            byte[] preview=activity.frame("rtcLocal",0,480,270);assertNotNull(preview);assertEquals(480*270*4,preview.length);
            java.util.Set<Integer> colors=new java.util.HashSet<>();for(int i=0;i<preview.length;i+=68)colors.add(((preview[i]&255)/16)*256+((preview[i+1]&255)/16)*16+(preview[i+2]&255)/16);
            assertTrue("Local preview must not be flat gray",colors.size()>12);
            Thread.sleep(13000);
            android.util.Log.i("FlintDeviceCheck","portrait_screen_local_frames="+state.optLong("localVideoFrames")+" color_buckets="+colors.size());
        } finally {
            getInstrumentation().runOnMainSync(()->{testDisplay.dismiss();});
            activity.request("rtcVideoStop",new org.json.JSONObject().put("id",id).put("source","screen").put("generation",1).toString());
            activity.request("rtcClose",new org.json.JSONObject().put("id",id).toString());
        }
    }
    public void testDesktopVideoColorsAndJniMemory() throws Exception {
        FlintActivity activity=startFlintActivity();
        String config;try(InputStream in=getInstrumentation().getContext().getAssets().open("phone-grant.private.json")){config=new String(in.readAllBytes(),StandardCharsets.UTF_8);}
        String id="flint-device-video-inbound";
        try {
            assertEquals("OK",activity.request("rtcConnect",new org.json.JSONObject(config).put("id",id).put("microphone",false).put("bitrate",128000).toString()));
            long deadline=System.currentTimeMillis()+15000;
            while(System.currentTimeMillis()<deadline){if(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("remoteVideo"))break;Thread.sleep(100);}
            assertTrue(new org.json.JSONObject(activity.request("rtcState",id)).optBoolean("remoteVideo"));
            System.gc();Thread.sleep(150);
            Runtime vm=Runtime.getRuntime();long before=vm.totalMemory()-vm.freeMemory();
            org.json.JSONObject copy=new org.json.JSONObject(FlintActivity.nativeVideoReadbackCheck(1200));
            assertTrue("Continuous Rust JNI readbacks are required",copy.getInt("readback_frames")>=150);
            org.json.JSONArray rgb=copy.getJSONArray("rgb");
            assertTrue(rgb.toString(),rgb.getJSONArray(0).getInt(0)>200&&rgb.getJSONArray(0).getInt(1)<65&&rgb.getJSONArray(0).getInt(2)<65);
            assertTrue(rgb.toString(),rgb.getJSONArray(1).getInt(1)>200&&rgb.getJSONArray(1).getInt(0)<65&&rgb.getJSONArray(1).getInt(2)<65);
            assertTrue(rgb.toString(),rgb.getJSONArray(2).getInt(2)>200&&rgb.getJSONArray(2).getInt(0)<65&&rgb.getJSONArray(2).getInt(1)<65);
            org.json.JSONArray gray=rgb.getJSONArray(3);assertTrue(gray.toString(),Math.abs(gray.getInt(0)-gray.getInt(1))<10&&Math.abs(gray.getInt(1)-gray.getInt(2))<10);
            System.gc();Thread.sleep(300);long after=vm.totalMemory()-vm.freeMemory();
            assertTrue("JNI frames must not retain hundreds of MB",after-before<32L*1024*1024);
            activity.request("rtcState",id);Thread.sleep(1500);org.json.JSONObject state=new org.json.JSONObject(activity.request("rtcState",id));
            android.util.Log.i("FlintDeviceCheck","inbound_rgb="+rgb+" readbacks="+copy.getInt("readback_frames")+" heap_growth="+(after-before)+" receiver="+state.optJSONObject("receiver"));
        }finally{activity.request("rtcClose",new org.json.JSONObject().put("id",id).toString());}
    }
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
