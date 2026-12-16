package dev.flint;

import android.Manifest;
import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.*;
import android.hardware.camera2.*;
import android.media.*;
import android.media.projection.MediaProjectionManager;
import android.net.Uri;
import android.os.*;
import android.provider.OpenableColumns;
import android.view.View;
import org.json.*;
import java.io.*;
import java.text.SimpleDateFormat;
import java.util.*;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicInteger;

/** Native services used by Rust; media and imports never need Linux programs. */
public class FlintActivity extends NativeActivity {
    private static native void nativeSetActivity(FlintActivity activity);
    private static native void nativeBack();
    static native String nativeVideoReadbackCheck(int samples);
    private static native void nativeClearActivity(FlintActivity activity);
    private final ConcurrentHashMap<String,String> results = new ConcurrentHashMap<>();
    private final LinkedHashMap<String,MediaMetadataRetriever> decoders = new LinkedHashMap<>(8,0.75f,true);
    private final Handler handler = new Handler(Looper.getMainLooper());
    private String pendingTicket, pendingSavePath;
    private volatile String lastError = "", micError = "", mediaError = "";
    private volatile boolean listening, mediaLoading, mediaPlaying;
    private volatile double micLevel;
    private volatile long callMeterUntil;
    private volatile int mediaPosition, mediaDuration;
    private MediaPlayer callSound, notificationSound, media;
    private OriginalVideoDialog originalVideo;
    private JSONObject mediaOptions;
    private boolean mediaCompatible;
    private volatile boolean mediaEnded;
    private int mediaOffset;
    private volatile float soundVolume = 1f;
    private volatile AudioRecord recorder;
    private volatile String preferredInput="";
    private RealtimeBridge rtc;
    private CallSession callSession;
    private volatile boolean rtcPreviewVisible;
    public boolean isRtcPreviewVisible() { return rtcPreviewVisible; }
    private SessionStore sessions;
    private static ImportStore imports;
    private static final java.util.concurrent.ExecutorService importCleanup = java.util.concurrent.Executors.newSingleThreadExecutor(r->new Thread(r,"flint-import-cleanup"));
    private volatile boolean pickerClosed;
    private ImportStore.Session pendingImportSession;
    private static volatile String importError="";
    private static void cleanImports() {
        if(imports==null)return;
        importCleanup.execute(()->{ try { imports.cleanup(); } catch(IOException error) { importError="Import cleanup failed: "+error.getMessage(); } });
    }
    private AndroidUpdater updater;
    private static final class RtcShareRequest {
        final String id; final long generation;
        RtcShareRequest(String id,long generation){this.id=id;this.generation=generation;}
    }
    private static final Map<Integer,RtcShareRequest> rtcShares = new ConcurrentHashMap<>();
    private static final AtomicInteger nextRtcShareCode = new AtomicInteger(1000);
    private final AtomicInteger micGeneration = new AtomicInteger();
    private volatile boolean drawerEdgeEnabled;

    @Override public void onCreate(Bundle state) {
        System.loadLibrary("flint_android");
        sessions=new SessionStore(this);
        synchronized(FlintActivity.class) {
            if(imports==null) {
                try { final File privateFiles=getFilesDir().getCanonicalFile(); imports=new ImportStore(privateFiles.toPath(),(a,b,c,d)->ImportOwners.owner(privateFiles,a,b,c,d)); cleanImports(); }
                catch(IOException error) { lastError="Private import storage unavailable: "+error.getMessage(); }
            }
        }
        updater=new AndroidUpdater(this);
        callSession=CallSession.get(this);
        callSession.attach(this);
        rtc=callSession.getBridge();
        nativeSetActivity(this);
        super.onCreate(state);
        getWindow().setStatusBarColor(0xff121417);
        getWindow().setNavigationBarColor(0xff121417);
        if(Build.VERSION.SDK_INT>=30)getWindow().setDecorFitsSystemWindows(true);
        getWindow().getDecorView().setSystemUiVisibility(0);
        if (Build.VERSION.SDK_INT >= 34) {
            android.view.WindowManager.LayoutParams attributes = getWindow().getAttributes();
            attributes.preferredRefreshRate = 120f;
            getWindow().setAttributes(attributes);
        }
        if (Build.VERSION.SDK_INT >= 29) {
            View decor = getWindow().getDecorView();
            decor.addOnLayoutChangeListener((view, left, top, right, bottom, oldLeft, oldTop,
                    oldRight, oldBottom) -> updateDrawerGestureRegion());
        }
        if(Build.VERSION.SDK_INT>=33)getOnBackInvokedDispatcher().registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT,FlintActivity::nativeBack);
    }
    private void updateDrawerGestureRegion() {
        if (Build.VERSION.SDK_INT < 29) return;
        View decor = getWindow().getDecorView();
        if (!drawerEdgeEnabled) {
            getWindow().setSystemGestureExclusionRects(java.util.Collections.emptyList());
            return;
        }
        android.view.WindowInsets insets = decor.getRootWindowInsets();
        if (insets == null) return;
        float density = getResources().getDisplayMetrics().density;
        int top = insets.getSystemWindowInsetTop() + Math.round(56 * density);
        int right = Math.min(decor.getWidth(), Math.round(64 * density));
        // Reserve a strip below the toolbar and leave the rest of the edge to Android Back.
        int bottom = Math.min(decor.getHeight(), top + Math.round(196 * density));
        if (right > 0 && bottom > top) {
            getWindow().setSystemGestureExclusionRects(java.util.Collections.singletonList(
                new android.graphics.Rect(0, top, right, bottom)));
        }
    }
    @Override public void onBackPressed() { nativeBack(); }
    @Override protected void onStart() { super.onStart(); callSession.visibility(this,true); }
    @Override protected void onStop() { callSession.visibility(this,false); super.onStop(); }
    @Override protected void onResume() { rtcPreviewVisible=true; nativeSetActivity(this); super.onResume(); }
    @Override protected void onPause() { rtcPreviewVisible=false; super.onPause(); stopMicrophone(); if(originalVideo!=null)originalVideo.pause(); if(media!=null && mediaPlaying) { media.pause(); mediaPlaying=false; } }
    @Override protected void onDestroy() {
        stopMicrophone(); stopSound(); stopMedia();
        if(notificationSound!=null) { notificationSound.release(); notificationSound=null; }
        pickerClosed=true;
        for(String value:results.values()) { try { imports.abandon(value); } catch(IOException error) { lastError=error.getMessage(); } }
        cleanImports();
        if(pendingTicket!=null) finishPicker(pendingTicket,"ERROR:File selection cancelled because the activity closed.");
        synchronized(decoders) { for(MediaMetadataRetriever decoder:decoders.values()) { try { decoder.release(); } catch(Exception ignored){} } decoders.clear(); }
        if(isFinishing())rtcShares.clear();
        stopService(new Intent(this,CaptureService.class));
        callSession.detach(this,isFinishing());
        nativeClearActivity(this);
        super.onDestroy();
    }
    private void ui(Runnable action) { runOnUiThread(() -> { try { action.run(); } catch(Exception error) { lastError=error.getMessage()==null?error.toString():error.getMessage(); } }); }
    private static float gain(double value) { return (float)Math.max(0,Math.min(1,value/100)); }

    public static String importRequest(String action,String payload) {
        try {
            if(imports==null) throw new IOException("Private import storage unavailable.");
            switch(action) {
                case "importRoot": return imports.rootPath();
                case "importAccount": imports.account(payload); cleanImports(); return "OK";
                case "importClaim": imports.claim(payload); return "OK";
                case "importRelease": importCleanup.execute(()->{try {imports.release(payload);imports.cleanup();}catch(IOException error){importError="Import cleanup failed: "+error.getMessage();}}); return "OK";
                case "importCleanup": cleanImports(); return "OK";
                case "importStats": { ImportStore.Stats stats=imports.cleanup(); return new JSONObject().put("files",stats.files).put("bytes",stats.bytes).put("orphan_files",stats.orphans).put("orphan_bytes",stats.orphanBytes).put("freed_bytes",stats.freedBytes).put("cleanup_ns",stats.cleanupNanos).toString(); }
                default: return "ERROR:Unknown import action.";
            }
        } catch(Exception error) { return "ERROR:"+error; }
    }
    public String request(String action,String payload) {
        try {
            if(action.startsWith("rtc"))return rtc.request(action,payload);
            switch(action) {
                case "package": return getPackageName();
                case "sessionRead": return sessions.read();
                case "sessionWrite": sessions.write(payload);return "OK";
                case "sessionClear": sessions.clear();return "OK";
                case "updateCheck": return updater.check();
                case "updateInstall": return updater.install();
                case "insets": {
                    boolean drawerEnabled = payload.equals("drawer");
                    if (drawerEnabled != drawerEdgeEnabled) {
                        ui(() -> {
                            drawerEdgeEnabled = drawerEnabled;
                            updateDrawerGestureRegion();
                        });
                    }
                    android.view.View content=findViewById(android.R.id.content);
                    if(content instanceof android.view.ViewGroup && ((android.view.ViewGroup)content).getChildCount()>0)
                        content=((android.view.ViewGroup)content).getChildAt(0);
                    if(content==null)content=getWindow().getDecorView();
                    int[] location=new int[2];content.getLocationOnScreen(location);
                    android.graphics.Rect safe=new android.graphics.Rect();
                    content.getWindowVisibleDisplayFrame(safe);
                    android.view.WindowInsets insets=getWindow().getDecorView().getRootWindowInsets();
                    if(Build.VERSION.SDK_INT>=30 && insets!=null){
                        android.graphics.Rect bounds=getWindowManager().getCurrentWindowMetrics().getBounds();
                        android.graphics.Insets bars=insets.getInsets(android.view.WindowInsets.Type.systemBars()|android.view.WindowInsets.Type.displayCutout());
                        android.graphics.Insets keyboard=insets.getInsets(android.view.WindowInsets.Type.ime());
                        safe.set(bounds.left+bars.left,bounds.top+bars.top,bounds.right-bars.right,bounds.bottom-Math.max(bars.bottom,keyboard.bottom));
                    }
                    // Report only occlusion inside the actual NativeActivity viewport.
                    // Consumed system bars or adjustResize must not be applied twice.
                    float density=getResources().getDisplayMetrics().density;
                    int left=Math.max(0,safe.left-location[0]);
                    int top=Math.max(0,safe.top-location[1]);
                    int right=Math.max(0,location[0]+content.getWidth()-safe.right);
                    int bottom=Math.max(0,location[1]+content.getHeight()-safe.bottom);
                    return new JSONObject().put("left",left/density).put("top",top/density).put("right",right/density).put("bottom",bottom/density).toString();
                }
                case "files": return getFilesDir().getCanonicalPath();
                case "clock": return new SimpleDateFormat("hh:mm a",Locale.ROOT).format(new Date());
                case "formatTime": return new SimpleDateFormat("hh:mm a",Locale.ROOT).format(new Date(Long.parseLong(payload)));
                case "result": { String value=results.get(payload); if(value==null||value.equals("PENDING"))return "PENDING"; results.remove(payload); return value; }
                case "pick": return picker(payload,null,null);
                case "save": { JSONObject data=new JSONObject(payload); return picker("application/octet-stream",data.getString("path"),data.getString("name")); }
                case "devices": return devices().toString();
                case "audioRoute": {String result=rtc.selectInputDevice(payload);if(result.equals("OK")||payload.isEmpty())preferredInput=payload;return result;}
                case "sound": { JSONObject data=new JSONObject(payload); ui(()->playSound(data)); return "OK"; }
                case "notification": { JSONObject data=new JSONObject(payload); ui(()->playNotification(data)); return "OK"; }
                case "soundVolume": soundVolume=gain(Double.parseDouble(payload)); ui(()->{if(callSound!=null)callSound.setVolume(soundVolume,soundVolume); if(notificationSound!=null)notificationSound.setVolume(soundVolume,soundVolume);}); return "OK";
                case "validateAudio": { MediaMetadataRetriever check=new MediaMetadataRetriever(); try { check.setDataSource(payload); if(!"yes".equals(check.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO)))throw new IOException("Choose a supported audio file."); }finally{check.release();} return "OK"; }
                case "microphone": if(payload.equals("stop")){stopMicrophone();return "OK";} return startMicrophone();
                case "microphoneLevel":
                    if (callMeterUntil != 0) {
                        if (SystemClock.elapsedRealtime() < callMeterUntil && rtc.usesCallMicrophone())
                            return String.valueOf(rtc.microphoneLevel());
                        stopMicrophone();
                        return "ERROR:Microphone test finished.";
                    }
                    return micError.isEmpty()?String.valueOf(micLevel):"ERROR:"+micError;
                case "share": { JSONObject options=new JSONObject(payload); CaptureService.state="pending"; ui(()->requestShare(options)); return "OK"; }
                case "shareStop": ui(()->stopService(new Intent(this,CaptureService.class))); CaptureService.state="stopped"; return "OK";
                case "shareState": return CaptureService.state;
                case "camera": if(checkSelfPermission(Manifest.permission.CAMERA)!=PackageManager.PERMISSION_GRANTED){ui(()->requestPermissions(new String[]{Manifest.permission.CAMERA},74)); return "ERROR:Allow camera access, then tap the camera button again.";} return "OK";
                case "mediaOpen": { JSONObject data=new JSONObject(payload); mediaLoading=true; mediaError=""; ui(()->openMedia(data)); return "OK"; }
                case "mediaPlay": ui(()->{ if(originalVideo!=null){originalVideo.toggle();return;} if(media==null&&mediaOptions!=null&&payload.equals("play")){try{mediaOptions.put("startMs",0);openMedia(mediaOptions);}catch(Exception ignored){}return;} if(media!=null&&!mediaLoading){if(payload.equals("play")){if(mediaPosition>=mediaDuration)media.seekTo(0);media.start();mediaPlaying=true;}else{media.pause();mediaPlaying=false;}}}); return "OK";
                case "mediaSeek": ui(()->{if(media!=null&&!mediaLoading){int target=(int)Long.parseLong(payload);if(mediaCompatible&&mediaOptions!=null){if(mediaDuration>0&&target>=mediaDuration){media.release();media=null;mediaPosition=mediaDuration;mediaPlaying=false;mediaEnded=true;}else{try{mediaOptions.put("startMs",target);openMedia(mediaOptions);}catch(Exception ignored){}}}else{media.seekTo(target);mediaPosition=target;}}}); return "OK";
                case "mediaVolume": {float volume=gain(Double.parseDouble(payload));ui(()->{if(originalVideo!=null)originalVideo.setVolume(volume);else if(media!=null)media.setVolume(volume,volume);});return "OK";}
                case "mediaStop": ui(this::stopMedia); return "OK";
                case "imageInfo": return imageInfo(payload).toString();
                case "mediaInfo": { MediaMetadataRetriever r=new MediaMetadataRetriever(); try { r.setDataSource(payload); int w=Integer.parseInt(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)); int h=Integer.parseInt(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)); String rotation=r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION); if("90".equals(rotation)||"270".equals(rotation)){int swap=w;w=h;h=swap;} return new JSONObject().put("width",w).put("height",h).toString(); }finally{r.release();} }
                case "mediaState": if(originalVideo!=null)return originalVideo.state().toString(); return new JSONObject().put("ended",mediaEnded).put("loading",mediaLoading).put("playing",mediaPlaying).put("position",mediaPosition).put("duration",mediaDuration).put("error",mediaError).toString();
                case "fullscreen": ui(()->getWindow().getDecorView().setSystemUiVisibility(payload.equals("on")?View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY|View.SYSTEM_UI_FLAG_FULLSCREEN|View.SYSTEM_UI_FLAG_HIDE_NAVIGATION:0)); return "OK";
                case "lastError": {String value=lastError.isEmpty()?importError:lastError;lastError="";importError="";return value;}
                case "background": ui(()->moveTaskToBack(true)); return "OK";
                case "shutdown": ui(()->{stopMicrophone();stopSound();stopMedia();stopService(new Intent(this,CaptureService.class));}); return "OK";
                default: return "ERROR:Unknown native request: "+action;
            }
        } catch(Exception error) { return "ERROR:"+error.toString(); }
    }

    @Override public void onRequestPermissionsResult(int requestCode,String[] permissions,int[] grantResults){
        super.onRequestPermissionsResult(requestCode,permissions,grantResults);
        if(requestCode==75)rtc.microphonePermissionResult();
    }
    public void stopMicrophoneForCall(){
        stopMicrophone();
        micError="Microphone test stopped for the call.";
    }

    public boolean requestRtcShare(String id,long generation){
        // Each OS result retains its original owner. Never overwrite one shared ticket.
        if(rtcShares.size()>=8)return false;
        int code=nextRtcShareCode.getAndUpdate(value -> value>=65534 ? 1000 : value+1);
        while(rtcShares.containsKey(code))code=nextRtcShareCode.getAndUpdate(value -> value>=65534 ? 1000 : value+1);
        rtcShares.put(code,new RtcShareRequest(id,generation));
        try {
            MediaProjectionManager manager=(MediaProjectionManager)getSystemService(MEDIA_PROJECTION_SERVICE);
            startActivityForResult(manager.createScreenCaptureIntent(),code);
            return true;
        } catch(Exception failure){rtcShares.remove(code);return false;}
    }
    private synchronized String picker(String mime,String source,String name) {
        if(imports==null)return "ERROR:Private import storage unavailable. Check free space and restart Flint.";
        if(pendingTicket!=null)return "ERROR:A file picker is already open.";
        String ticket=UUID.randomUUID().toString(); pendingTicket=ticket; pendingSavePath=source;pendingImportSession=imports.session();pickerClosed=false; results.put(ticket,"PENDING");
        ui(()->{
            try { Intent intent;
                if(source==null && "image/video".equals(mime)) {
                    if(Build.VERSION.SDK_INT>=33) intent=new Intent(android.provider.MediaStore.ACTION_PICK_IMAGES);
                    else { intent=new Intent(Intent.ACTION_GET_CONTENT); intent.setType("*/*"); intent.putExtra(Intent.EXTRA_MIME_TYPES,new String[]{"image/*","video/*"}); intent.addCategory(Intent.CATEGORY_OPENABLE); }
                } else { intent=new Intent(source==null?Intent.ACTION_OPEN_DOCUMENT:Intent.ACTION_CREATE_DOCUMENT); intent.setType(mime); intent.addCategory(Intent.CATEGORY_OPENABLE); }
                if(name!=null)intent.putExtra(Intent.EXTRA_TITLE,name); startActivityForResult(intent,source==null?70:71);
            } catch(Exception error){finishPicker(ticket,"ERROR:"+error);}
        });
        return ticket;
    }
    private synchronized void finishPicker(String ticket,String result){
        if(ticket.equals(pendingTicket)){results.put(ticket,result);pendingTicket=null;pendingSavePath=null;pendingImportSession=null;}
        else { try { imports.abandon(result); } catch(IOException error) { lastError=error.getMessage(); } cleanImports(); }
    }
    @Override protected void onActivityResult(int code,int result,Intent data) {
        super.onActivityResult(code,result,data);
        RtcShareRequest share=rtcShares.remove(code);
        if(share!=null){rtc.screenResult(share.id,share.generation,result,data);return;}
        if(code==72){
            if(!CaptureService.state.equals("pending"))return;
            if(result!=RESULT_OK||data==null){CaptureService.state="denied";return;}
            Intent service=new Intent(this,CaptureService.class).putExtra("resultCode",result).putExtra("projection",data).putExtra("options",shareOptions);
            startForegroundService(service); return;
        }
        if(code!=70&&code!=71)return;
        final String ticket=pendingTicket, source=pendingSavePath;
        final ImportStore.Session importSession=pendingImportSession;
        if(ticket==null)return;
        if(result!=RESULT_OK||data==null||data.getData()==null){finishPicker(ticket,"");return;}
        Uri uri=data.getData();
        new Thread(()->{
            try{
                if(code==71){try(InputStream input=new FileInputStream(source);OutputStream output=getContentResolver().openOutputStream(uri,"wt")){if(output==null)throw new IOException("Destination unavailable.");copy(input,output);}finishPicker(ticket,uri.toString());}
                else{
                    String name="attachment";
                    try(Cursor cursor=getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)){if(cursor!=null&&cursor.moveToFirst())name=cursor.getString(0);}
                    java.nio.file.Path file=imports.copy(importSession,name,()->getContentResolver().openInputStream(uri),()->pickerClosed);
                    finishPicker(ticket,file.toString());
                }
            }catch(Exception error){finishPicker(ticket,"ERROR:"+(error instanceof SecurityException
                ?"Cannot read the selected file. Allow file access and choose it again."
                :error.getMessage()==null?"Could not copy the selected file; check access permissions and free storage.":error.getMessage()));}
        },"flint-import").start();
    }
    private static void copy(InputStream input,OutputStream output)throws IOException{byte[] buffer=new byte[65536];int count;while((count=input.read(buffer))!=-1)output.write(buffer,0,count);}

    public AudioDeviceInfo inputDevice(String id){
        if(id.isEmpty())return null;
        AudioManager audio=(AudioManager)getSystemService(AUDIO_SERVICE);
        for(AudioDeviceInfo device:audio.getDevices(AudioManager.GET_DEVICES_INPUTS))
            if(Integer.toString(device.getId()).equals(id))return device;
        return null;
    }

    private JSONObject devices()throws Exception{
        JSONArray microphones=new JSONArray(),cameras=new JSONArray();AudioManager audio=(AudioManager)getSystemService(AUDIO_SERVICE);
        for(AudioDeviceInfo device:audio.getDevices(AudioManager.GET_DEVICES_INPUTS))microphones.put(new JSONObject().put("id",String.valueOf(device.getId())).put("name",device.getProductName().toString()));
        CameraManager manager=(CameraManager)getSystemService(CAMERA_SERVICE);
        for(String id:manager.getCameraIdList()){Integer facing=manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING);cameras.put(new JSONObject().put("id",id).put("name",facing!=null&&facing==CameraCharacteristics.LENS_FACING_FRONT?"Front camera":"Rear camera"));}
        return new JSONObject().put("microphones",microphones).put("cameras",cameras);
    }
    private void stopSound(){if(callSound!=null){callSound.release();callSound=null;}}
    private MediaPlayer soundPlayer(JSONObject data,String resource)throws Exception{
        MediaPlayer player=new MediaPlayer();String path=data.optString("path","");
        if(path.isEmpty()||path.equals("null")){int id=getResources().getIdentifier(resource,"raw",getPackageName());player.setDataSource(this,Uri.parse("android.resource://"+getPackageName()+"/"+id));}else player.setDataSource(path);
        player.setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).build());
        float volume=gain(data.optDouble("volume",100));player.setVolume(volume,volume);return player;
    }
    private void playSound(JSONObject data){
        stopSound();int id=data.optInt("id",0);if(id==0||(id!=1&&data.optDouble("volume",100)<=0))return;
        try{callSound=soundPlayer(data,id==1?"ring":id==2?"callend":"busy");callSound.setLooping(id==1);callSound.setOnPreparedListener(MediaPlayer::start);callSound.setOnErrorListener((p,what,extra)->{lastError="Could not play call sound.";p.release();if(callSound==p)callSound=null;return true;});if(id!=1)callSound.setOnCompletionListener(p->{p.release();if(callSound==p)callSound=null;});callSound.prepareAsync();}catch(Exception error){lastError=error.toString();stopSound();}
    }
    private void playNotification(JSONObject data){
        if(data.optDouble("volume",100)<=0)return;
        if(notificationSound!=null){notificationSound.release();notificationSound=null;}
        try{notificationSound=soundPlayer(data,"notification");notificationSound.setOnPreparedListener(MediaPlayer::start);notificationSound.setOnCompletionListener(p->{p.release();if(notificationSound==p)notificationSound=null;});notificationSound.prepareAsync();}catch(Exception error){lastError=error.toString();}
    }
    private String startMicrophone(){
        if(checkSelfPermission(Manifest.permission.RECORD_AUDIO)!=PackageManager.PERMISSION_GRANTED){ui(()->requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO},73));return "ERROR:Allow microphone access, then tap Check microphone again.";}
        stopMicrophone();
        micError = "";
        if (rtc.usesCallMicrophone()) {
            callMeterUntil = SystemClock.elapsedRealtime() + 15000;
            return "OK";
        }
        final int generation=micGeneration.incrementAndGet();listening=true;
        new Thread(()->{
            AudioRecord record=null;
            try{
                int buffer=Math.max(960,AudioRecord.getMinBufferSize(48000,AudioFormat.CHANNEL_IN_MONO,AudioFormat.ENCODING_PCM_16BIT));
                record=new AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION,48000,AudioFormat.CHANNEL_IN_MONO,AudioFormat.ENCODING_PCM_16BIT,buffer);recorder=record;
                AudioDeviceInfo selected=inputDevice(preferredInput);
                if(selected!=null&&!record.setPreferredDevice(selected))throw new IOException("Selected microphone is unavailable.");
                if(micGeneration.get()!=generation)return;
                record.startRecording();short[] samples=new short[480];long deadline=SystemClock.elapsedRealtime()+15000;
                while(listening&&micGeneration.get()==generation&&SystemClock.elapsedRealtime()<deadline){int count=record.read(samples,0,samples.length);if(count<=0)throw new IOException("Microphone could not be read.");double sum=0;for(int i=0;i<count;i++){double value=samples[i]/32768.0;sum+=value*value;}double rms=Math.sqrt(sum/count);micLevel=rms<=0.000001?0:Math.max(0,Math.min(100,(20*Math.log10(rms)+60)/60*100));}
                if(listening&&micGeneration.get()==generation)micError="Microphone test finished.";
            }catch(Exception error){if(micGeneration.get()==generation)micError=error.toString();}finally{if(micGeneration.get()==generation){listening=false;micLevel=0;}if(record!=null){try{record.stop();}catch(Exception ignored){}record.release();}if(recorder==record)recorder=null;}
        },"flint-microphone").start();
        return "OK";
    }
    private void stopMicrophone(){
        callMeterUntil = 0;
        micGeneration.incrementAndGet();listening=false;micLevel=0;
        AudioRecord current=recorder;
        if(current!=null){try{current.stop();}catch(IllegalStateException ignored){}}
    }
    private String shareOptions="{}";
    private void requestShare(JSONObject options){if(CaptureService.state.equals("active"))return;shareOptions=options.toString();CaptureService.state="pending";MediaProjectionManager manager=(MediaProjectionManager)getSystemService(MEDIA_PROJECTION_SERVICE);startActivityForResult(manager.createScreenCaptureIntent(),72);}
    private void stopMedia(){if(originalVideo!=null){originalVideo.dismiss();originalVideo=null;}if(media!=null){media.release();media=null;}mediaLoading=false;mediaPlaying=false;mediaPosition=0;mediaDuration=0;mediaEnded=false;mediaOptions=null;mediaOffset=0;}
    private void openMedia(JSONObject data){
        stopMedia();mediaLoading=true;mediaError="";
        if(data.optBoolean("nativeVideo",false)){originalVideo=new OriginalVideoDialog(this,data.optString("path"),gain(data.optDouble("volume",80)),data.optBoolean("compatible",false),(int)Math.min(Integer.MAX_VALUE,data.optLong("durationMs",0)));originalVideo.show();return;}
        try{mediaOptions=new JSONObject(data.toString());mediaCompatible=data.optBoolean("compatible",false);mediaOffset=data.optInt("startMs",0);mediaDuration=(int)Math.min(Integer.MAX_VALUE,data.optLong("durationMs",0));
            media=new MediaPlayer();media.setDataSource(data.getString("path")+(mediaCompatible?"?start="+(mediaOffset/1000.0):""));float volume=gain(data.optDouble("volume",80));media.setVolume(volume,volume);
            media.setOnPreparedListener(p->{if(media!=p)return;if(!mediaCompatible||mediaDuration<=0)mediaDuration=p.getDuration();mediaLoading=false;mediaPlaying=true;p.start();pollMedia(p);});
            media.setOnCompletionListener(p->{mediaPlaying=false;mediaEnded=true;mediaPosition=mediaDuration;if(media==p){media=null;p.release();}});
            media.setOnErrorListener((p,what,extra)->{mediaError="This media format could not be played on this phone.";mediaLoading=false;mediaPlaying=false;return true;});media.prepareAsync();
        }catch(Exception error){mediaError=error.toString();mediaLoading=false;mediaPlaying=false;}
    }
    private void pollMedia(MediaPlayer player){if(media!=player)return;try{if(!mediaLoading)mediaPosition=mediaOffset+player.getCurrentPosition();}catch(Exception ignored){}handler.postDelayed(()->pollMedia(player),100);}
    private static void checkImageDimensions(int width,int height){
        if(width<=0||height<=0||width>16384||height>16384||(long)width*height>64L*1024*1024)
            throw new IllegalArgumentException("Image dimensions exceed the supported decoding budget.");
    }
    private static JSONObject imageInfo(String path)throws Exception{
        int[] size=new int[2];
        Bitmap probe=ImageDecoder.decodeBitmap(ImageDecoder.createSource(new File(path)),(decoder,info,source)->{
            size[0]=info.getSize().getWidth();size[1]=info.getSize().getHeight();
            checkImageDimensions(size[0],size[1]);
            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            decoder.setTargetSize(1,1);
        });
        probe.recycle();
        return new JSONObject().put("width",size[0]).put("height",size[1]);
    }
    private static Bitmap decodeImage(String path,int width,int height)throws IOException{
        checkImageDimensions(width,height);
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(new File(path)),(decoder,info,source)->{
            int originalWidth=info.getSize().getWidth(),originalHeight=info.getSize().getHeight();
            checkImageDimensions(originalWidth,originalHeight);
            float scale=Math.min(1f,Math.min((float)width/originalWidth,(float)height/originalHeight));
            int targetWidth=Math.max(1,Math.round(originalWidth*scale)),targetHeight=Math.max(1,Math.round(originalHeight*scale));
            Runtime runtime=Runtime.getRuntime();
            long available=runtime.maxMemory()-runtime.totalMemory()+runtime.freeMemory();
            long required=8L*targetWidth*targetHeight+4L*targetWidth+4L*1024*1024;
            if(required>available)throw new IllegalArgumentException("Not enough memory to decode this image at the requested resolution.");
            decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB));
            decoder.setTargetSize(targetWidth,targetHeight);
        });
    }

    // Thumbnail-only decoders never enter the playback retriever cache.
    public byte[] thumbnailImage(String path,long position,int width,int height){
        Bitmap source=null;
        try{source=decodeImage(path,width,height);return rgba(source,width,height);}
        catch(Exception error){return null;}finally{if(source!=null)source.recycle();}
    }
    public byte[] thumbnailVideo(String path,long position,int width,int height){
        Bitmap source=null;MediaMetadataRetriever decoder=new MediaMetadataRetriever();
        try{decoder.setDataSource(path);source=decoder.getScaledFrameAtTime(position*1000,MediaMetadataRetriever.OPTION_CLOSEST,width,height);return source==null?null:rgba(source,width,height);}
        catch(Exception error){return null;}finally{if(source!=null)source.recycle();try{decoder.release();}catch(Exception ignored){}}
    }

    public byte[] frame(String path,long position,int width,int height){
        if(path.equals("rtc"))return rtc.frame();
        if(path.equals("rtcLocal"))return rtc.localFrame();
        Bitmap source=null;
        try{
            if(path.equals("screen"))return CaptureService.frame(width,height);
            BitmapFactory.Options bounds=new BitmapFactory.Options();bounds.inJustDecodeBounds=true;BitmapFactory.decodeFile(path,bounds);
            if(bounds.outWidth>0&&bounds.outHeight>0){source=decodeImage(path,width,height);}
            else synchronized(decoders){MediaMetadataRetriever decoder=decoders.get(path);if(decoder==null){decoder=new MediaMetadataRetriever();decoder.setDataSource(path);decoders.put(path,decoder);if(decoders.size()>8){String oldest=decoders.keySet().iterator().next();decoders.remove(oldest).release();}}source=Build.VERSION.SDK_INT>=27?decoder.getScaledFrameAtTime(position*1000,MediaMetadataRetriever.OPTION_CLOSEST,width,height):decoder.getFrameAtTime(position*1000,MediaMetadataRetriever.OPTION_CLOSEST);}
            if(source==null)return null;return rgba(source,width,height);
        }catch(Exception error){return null;}finally{if(source!=null)source.recycle();}
    }
    static byte[] rgba(Bitmap source,int width,int height){
        checkImageDimensions(width,height);
        Bitmap target=source;
        if(source.getWidth()!=width||source.getHeight()!=height){
            target=Bitmap.createBitmap(width,height,Bitmap.Config.ARGB_8888);
            Canvas canvas=new Canvas(target);canvas.drawColor(Color.BLACK);
            float scale=Math.min((float)width/source.getWidth(),(float)height/source.getHeight());
            float w=source.getWidth()*scale,h=source.getHeight()*scale;
            canvas.drawBitmap(source,null,new RectF((width-w)/2,(height-h)/2,(width+w)/2,(height+h)/2),new Paint(Paint.FILTER_BITMAP_FLAG));
        }
        try{
            int[] row=new int[width];
            byte[] bytes=new byte[width*height*4];
            for(int y=0;y<height;y++){
                target.getPixels(row,0,width,0,y,width,1);
                for(int x=0;x<width;x++){
                    int color=row[x],offset=(y*width+x)*4;
                    bytes[offset]=(byte)(color>>16);bytes[offset+1]=(byte)(color>>8);
                    bytes[offset+2]=(byte)color;bytes[offset+3]=(byte)(color>>>24);
                }
            }
            return bytes;
        }finally{if(target!=source)target.recycle();}
    }

}
