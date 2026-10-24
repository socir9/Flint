package dev.flint;

import android.app.Dialog;
import android.content.Context;
import android.graphics.Matrix;
import android.graphics.SurfaceTexture;
import android.media.MediaPlayer;
import android.os.Handler;
import android.os.Looper;
import android.view.*;
import android.widget.*;
import org.json.JSONObject;

/** Continuous hardware decoding of the private original, never thumbnail seeking. */
final class OriginalVideoDialog extends Dialog implements TextureView.SurfaceTextureListener {
    private final String path;
    private final boolean compatible;
    private int offsetMs;
    private final Handler handler=new Handler(Looper.getMainLooper());
    private final TextureView texture;
    private final SeekBar seek;
    private MediaPlayer player;
    private Surface surface;
    private int videoWidth,videoHeight;
    private float volume;
    private boolean seeking;
    volatile boolean loading=true,playing=false,closed=false,ended=false;
    volatile int position=0,duration=0,frames=0;
    volatile String error="";
    OriginalVideoDialog(Context context,String path,float volume) {this(context,path,volume,false,0);}
    OriginalVideoDialog(Context context,String path,float volume,boolean compatible,int durationMs) {
        super(context,android.R.style.Theme_Material_NoActionBar_Fullscreen);
        this.path=path;this.volume=volume;this.compatible=compatible;this.duration=durationMs;
        FrameLayout root=new FrameLayout(context);root.setBackgroundColor(0xff121417);
        texture=new TextureView(context);texture.setSurfaceTextureListener(this);
        FrameLayout.LayoutParams video=new FrameLayout.LayoutParams(-1,-1);video.bottomMargin=dp(136);root.addView(texture,video);
        LinearLayout controls=new LinearLayout(context);controls.setOrientation(LinearLayout.VERTICAL);controls.setPadding(dp(12),dp(4),dp(12),dp(4));controls.setBackgroundColor(0xff191b1f);
        FrameLayout.LayoutParams bottom=new FrameLayout.LayoutParams(-1,dp(136),Gravity.BOTTOM);root.addView(controls,bottom);
        seek=new SeekBar(context);controls.addView(seek,new LinearLayout.LayoutParams(-1,dp(36)));
        seek.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){public void onStartTrackingTouch(SeekBar b){seeking=true;}public void onStopTrackingTouch(SeekBar b){seeking=false;if(!loading)seek(b.getProgress());}public void onProgressChanged(SeekBar b,int value,boolean user){}});
        LinearLayout row=new LinearLayout(context);controls.addView(row,new LinearLayout.LayoutParams(-1,dp(48)));
        Button play=new Button(context);play.setText("Play / pause");row.addView(play,new LinearLayout.LayoutParams(0,-1,1));play.setOnClickListener(v->toggle());
        Button close=new Button(context);close.setText("Close");row.addView(close,new LinearLayout.LayoutParams(0,-1,1));close.setOnClickListener(v->dismiss());
        LinearLayout volumeRow=new LinearLayout(context);controls.addView(volumeRow,new LinearLayout.LayoutParams(-1,dp(36)));
        TextView label=new TextView(context);label.setText("Volume");label.setTextColor(0xffd8deea);volumeRow.addView(label,new LinearLayout.LayoutParams(dp(72),-1));
        SeekBar gain=new SeekBar(context);gain.setMax(100);gain.setProgress(Math.round(volume*100));volumeRow.addView(gain,new LinearLayout.LayoutParams(0,-1,1));
        gain.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){public void onStartTrackingTouch(SeekBar b){}public void onStopTrackingTouch(SeekBar b){}public void onProgressChanged(SeekBar b,int value,boolean user){if(user)setVolume(value/100f);}});
        setContentView(root);setOnDismissListener(d->{closed=true;playing=false;handler.removeCallbacksAndMessages(null);if(player!=null){player.release();player=null;}if(surface!=null){surface.release();surface=null;}});
    }
    private int dp(int value){return Math.round(value*getContext().getResources().getDisplayMetrics().density);}
    @Override public void onSurfaceTextureAvailable(SurfaceTexture source,int width,int height){
        surface=new Surface(source);preparePlayer();
    }
    private void preparePlayer(){
        handler.removeCallbacksAndMessages(null);
        loading=true;playing=false;ended=false;error="";
        try{player=new MediaPlayer();player.setDataSource(compatible?path+"?start="+(offsetMs/1000.0):path);player.setSurface(surface);player.setVolume(volume,volume);
            player.setOnVideoSizeChangedListener((p,w,h)->{videoWidth=w;videoHeight=h;fit();});
            player.setOnPreparedListener(p->{if(closed||player!=p)return;if(!compatible||duration<=0)duration=p.getDuration();seek.setMax(duration);loading=false;playing=true;p.start();tick();});
            player.setOnCompletionListener(p->{playing=false;ended=true;position=duration;if(player==p){player=null;p.release();}});
            player.setOnErrorListener((p,w,e)->{error="This video could not be played. Try again.";loading=false;playing=false;if(player==p){player=null;p.release();}return true;});player.prepareAsync();
        }catch(Exception failure){error="This original video could not be opened.";loading=false;}
    }
    private void fit(){int w=texture.getWidth(),h=texture.getHeight();if(w==0||h==0||videoWidth==0||videoHeight==0)return;float ratio=(float)videoWidth/videoHeight,viewport=(float)w/h;Matrix matrix=new Matrix();matrix.setScale(ratio>viewport?1:ratio/viewport,ratio>viewport?viewport/ratio:1,w/2f,h/2f);texture.setTransform(matrix);}
    private void tick(){if(closed||player==null)return;try{if(!loading){position=offsetMs+player.getCurrentPosition();if(!seeking)seek.setProgress(position);}}catch(Exception ignored){}handler.postDelayed(this::tick,50);}
    void pause(){if(player!=null&&!loading&&playing){player.pause();playing=false;}}
    void toggle(){if(player==null){if(surface!=null&&!closed){if(position>=duration)offsetMs=0;preparePlayer();}return;}if(loading)return;if(playing){player.pause();playing=false;}else{if(position>=duration)player.seekTo(0);player.start();playing=true;}}
    void seek(int position){if(loading)return;int target=Math.max(0,Math.min(duration,position));
        if(compatible){if(player!=null){player.release();player=null;}offsetMs=target;this.position=target;
            if(duration>0&&target>=duration){playing=false;loading=false;ended=true;return;}preparePlayer();}
        else if(player!=null)player.seekTo(target);
    }
    void setVolume(float value){volume=Math.max(0,Math.min(1,value));if(player!=null)player.setVolume(volume,volume);}
    JSONObject state() throws Exception{return new JSONObject().put("nativeVideo",true).put("ended",ended).put("closed",closed).put("loading",loading).put("playing",playing).put("position",position).put("duration",duration).put("frames",frames).put("width",videoWidth).put("height",videoHeight).put("error",error);}
    public void onSurfaceTextureSizeChanged(SurfaceTexture s,int w,int h){fit();}
    public boolean onSurfaceTextureDestroyed(SurfaceTexture s){return true;}
    public void onSurfaceTextureUpdated(SurfaceTexture s){frames++;}
}
