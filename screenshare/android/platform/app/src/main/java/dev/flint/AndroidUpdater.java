package dev.flint;
import android.content.Intent;
import android.content.pm.*;
import android.net.Uri;
import android.provider.Settings;
import androidx.core.content.FileProvider;
import org.json.JSONObject;
import java.io.*;
import java.net.*;
import java.security.MessageDigest;
import java.util.Arrays;

/** Bounded streaming download, then installed-package and signer verification. */
final class AndroidUpdater {
    private final FlintActivity activity;
    private JSONObject available;
    private static final String ORIGIN="https://ghostdrive.zapto.org";
    AndroidUpdater(FlintActivity activity){this.activity=activity;}
    private HttpURLConnection open(String url) throws Exception {
        if(!url.startsWith(ORIGIN+"/native/android/"))throw new IOException("Unexpected update origin");
        HttpURLConnection c=(HttpURLConnection)new URL(url).openConnection();
        c.setConnectTimeout(15000);c.setReadTimeout(30000);c.setInstanceFollowRedirects(false);
        if(c.getResponseCode()!=200){c.disconnect();throw new IOException("Update unavailable");}return c;
    }
    private String status(boolean newer,String text)throws Exception{return new JSONObject().put("available",newer).put("status",text).toString();}
    synchronized String check() throws Exception {
        available=null;HttpURLConnection c=open(ORIGIN+"/native/android/mobile-update-manifest.json");
        ByteArrayOutputStream bytes=new ByteArrayOutputStream();
        try(InputStream input=c.getInputStream()){byte[] buffer=new byte[4096];int n;while((n=input.read(buffer))!=-1){if(bytes.size()+n>16384)throw new IOException("Manifest too large");bytes.write(buffer,0,n);}}finally{c.disconnect();}
        JSONObject manifest=new JSONObject(bytes.toString("UTF-8"));
        String version=manifest.getString("version");
        if(!version.matches("[0-9]+\\.[0-9]+\\.[0-9]+"))throw new IOException("Invalid update version");
        if(!manifest.getString("url").equals(ORIGIN+"/native/android/releases/"+version+"/Flint-"+version+"-arm64.apk"))throw new IOException("Invalid APK path");
        long size=manifest.getLong("bytes");if(size<=0||size>128L*1024*1024)throw new IOException("Invalid APK size");
        if(!manifest.getString("sha256").matches("[0-9a-f]{64}"))throw new IOException("Invalid APK digest");
        PackageInfo installed=activity.getPackageManager().getPackageInfo(activity.getPackageName(),0);
        if(manifest.getLong("version_code")<=installed.getLongVersionCode())return status(false,"You're up to date. Version "+installed.versionName+" is installed.");
        available=manifest;return status(true,"Version "+version+" is available. Android will ask before installing.");
    }
    synchronized String install() throws Exception {
        if(available==null)throw new IOException("Check for updates first");
        if(!activity.getPackageManager().canRequestPackageInstalls()){
            activity.runOnUiThread(()->activity.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+activity.getPackageName()))));
            return status(true,"Allow Flint to install updates, then tap Install update again.");
        }
        File directory=new File(activity.getFilesDir(),"updates");if(!directory.isDirectory()&&!directory.mkdirs())throw new IOException("Update directory unavailable");
        File temporary=new File(directory,"update.tmp"),apk=new File(directory,"update.apk");
        HttpURLConnection c=open(available.getString("url"));long count=0,expected=available.getLong("bytes");MessageDigest hash=MessageDigest.getInstance("SHA-256");
        try(InputStream input=c.getInputStream();OutputStream output=new FileOutputStream(temporary)){
            byte[] buffer=new byte[65536];int n;while((n=input.read(buffer))!=-1){count+=n;if(count>expected)throw new IOException("APK exceeds declared size");hash.update(buffer,0,n);output.write(buffer,0,n);}
        }catch(Exception error){temporary.delete();throw error;}finally{c.disconnect();}
        StringBuilder digest=new StringBuilder();for(byte b:hash.digest())digest.append(String.format(java.util.Locale.ROOT,"%02x",b&255));
        if(count!=expected||!digest.toString().equals(available.getString("sha256"))){temporary.delete();throw new IOException("APK integrity mismatch");}
        int flags=PackageManager.GET_SIGNING_CERTIFICATES;
        PackageInfo candidate=activity.getPackageManager().getPackageArchiveInfo(temporary.getAbsolutePath(),flags);
        PackageInfo installed=activity.getPackageManager().getPackageInfo(activity.getPackageName(),flags);
        if(candidate==null||!candidate.packageName.equals(activity.getPackageName())||candidate.getLongVersionCode()!=available.getLong("version_code")||candidate.signingInfo==null||candidate.signingInfo.hasMultipleSigners()||installed.signingInfo.hasMultipleSigners()||!Arrays.equals(candidate.signingInfo.getApkContentsSigners(),installed.signingInfo.getApkContentsSigners())){
            temporary.delete();throw new IOException("APK identity mismatch");
        }
        if(apk.exists()&&!apk.delete()){temporary.delete();throw new IOException("Previous update unavailable");}
        if(!temporary.renameTo(apk))throw new IOException("Could not stage update");
        Uri uri=FileProvider.getUriForFile(activity,activity.getPackageName()+".updates",apk);
        activity.runOnUiThread(()->activity.startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(uri,"application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)));
        return status(false,"The verified update is ready. Confirm installation in Android.");
    }
}
