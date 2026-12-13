package dev.flint;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;
import androidx.core.content.FileProvider;
import org.json.JSONObject;

import javax.net.ssl.HttpsURLConnection;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Locale;

/** Bounded HTTPS update transport shared by the Android clients. */
final class AndroidUpdater {
    private static final String BASE = "https://ghostdrive.zapto.org/native/android/";
    private static final String PACKAGE = "dev.flint";
    private static final String ABI = "arm64-v8a";
    private static final long MAX_APK_BYTES = 128L * 1024 * 1024;
    private static final int MAX_MANIFEST_BYTES = 16384;
    private static final int SIGNING_FLAGS = PackageManager.GET_SIGNING_CERTIFICATES;
    private final Activity activity;
    private JSONObject available;

    AndroidUpdater(Activity activity) {
        this.activity = activity;
    }

    static final class Result {
        final boolean available;
        final String status;
        final Intent action;

        Result(boolean available, String status, Intent action) {
            this.available = available;
            this.status = status;
            this.action = action;
        }

        String toJson() throws Exception {
            return new JSONObject().put("available", available).put("status", status).toString();
        }
    }

    // Keep the JNI bridge contract while Compose consumes the same result directly.
    String check() throws Exception {
        return checkForUpdate().toJson();
    }

    String install() throws Exception {
        Result result = prepareInstall();
        if (result.action != null) {
            activity.runOnUiThread(() -> {
                if (!activity.isFinishing() && !activity.isDestroyed()) {
                    activity.startActivity(result.action);
                }
            });
        }
        return result.toJson();
    }

    synchronized Result checkForUpdate() throws Exception {
        available = null;
        if (!PACKAGE.equals(activity.getPackageName()) || !Arrays.asList(Build.SUPPORTED_ABIS).contains(ABI)) {
            return new Result(false, "This update channel is available for ARM64 Flint installations.", null);
        }
        JSONObject manifest = readManifest();
        PackageInfo installed = installedPackage();
        if (manifest.getLong("version_code") <= installed.getLongVersionCode()) {
            return upToDate(installed);
        }
        requireSigner(manifest, installed);
        available = manifest;
        return new Result(true, "Version " + manifest.getString("version")
            + " is available. Android will ask before installing.", null);
    }

    synchronized Result updateNow() throws Exception {
        Result latest = checkForUpdate();
        return latest.available ? prepareInstall() : latest;
    }

    synchronized Result prepareInstall() throws Exception {
        if (available == null) {
            return new Result(false, "Check for updates first.", null);
        }
        if (!activity.getPackageManager().canRequestPackageInstalls()) {
            Intent settings = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.fromParts("package", activity.getPackageName(), null));
            return new Result(true, "Allow Flint to install updates to continue.", settings);
        }

        JSONObject checked = available;
        available = null;
        JSONObject manifest = readManifest();
        PackageInfo installed = installedPackage();
        long code = manifest.getLong("version_code");
        if (code <= installed.getLongVersionCode()) {
            return upToDate(installed);
        }
        requireSigner(manifest, installed);
        if (code != checked.getLong("version_code") || manifest.getLong("bytes") != checked.getLong("bytes")
                || !manifest.getString("url").equals(checked.getString("url"))
                || !manifest.getString("sha256").equals(checked.getString("sha256"))) {
            return new Result(false, "The available update changed. Check for updates again.", null);
        }

        File directory = new File(activity.getFilesDir(), "updates");
        if (!directory.isDirectory() && !directory.mkdirs() && !directory.isDirectory()) {
            throw new IOException("Update directory unavailable");
        }
        File temporary = File.createTempFile("download-", ".apk", directory);
        File apk = new File(directory, "update.apk");
        try {
            download(manifest, temporary);
            verifyPackage(manifest, temporary);
            Files.move(temporary.toPath(), apk.toPath(), StandardCopyOption.ATOMIC_MOVE,
                StandardCopyOption.REPLACE_EXISTING);
        } finally {
            if (temporary.exists()) temporary.delete();
        }
        Uri uri = FileProvider.getUriForFile(activity, activity.getPackageName() + ".updates", apk);
        Intent installer = new Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        return new Result(false, "The verified update is ready. Confirm installation in Android.", installer);
    }

    private static Result upToDate(PackageInfo installed) {
        return new Result(false, "You're up to date. Version " + installed.versionName + " is installed.", null);
    }

    private PackageInfo installedPackage() throws PackageManager.NameNotFoundException {
        return activity.getPackageManager().getPackageInfo(activity.getPackageName(), SIGNING_FLAGS);
    }

    private static HttpsURLConnection open(String url) throws IOException {
        if (!url.startsWith(BASE)) throw new IOException("Unexpected update origin");
        HttpsURLConnection connection = (HttpsURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(15000);
        connection.setReadTimeout(30000);
        connection.setInstanceFollowRedirects(false);
        try {
            if (connection.getResponseCode() == 200) return connection;
            throw new IOException("Update unavailable");
        } catch (IOException error) {
            connection.disconnect();
            throw error;
        }
    }

    private static JSONObject readManifest() throws Exception {
        HttpsURLConnection connection = open(BASE + "mobile-update-manifest.json");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (InputStream input = connection.getInputStream()) {
            byte[] buffer = new byte[4096];
            for (int count; (count = input.read(buffer)) != -1;) {
                if (bytes.size() + count > MAX_MANIFEST_BYTES) throw new IOException("Manifest too large");
                bytes.write(buffer, 0, count);
            }
        } finally {
            connection.disconnect();
        }
        JSONObject manifest = new JSONObject(new String(bytes.toByteArray(), StandardCharsets.UTF_8));
        String version = manifest.getString("version");
        if (!version.matches("(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)\\.(0|[1-9][0-9]*)")
                || !manifest.getString("url").equals(BASE + "releases/" + version + "/Flint-" + version + "-arm64.apk")) {
            throw new IOException("Invalid update version or path");
        }
        long size = manifest.getLong("bytes");
        long code = manifest.getLong("version_code");
        if (manifest.getInt("schema") != 1 || !PACKAGE.equals(manifest.getString("package"))
                || !ABI.equals(manifest.getString("abi")) || manifest.getInt("min_sdk") < 28
                || manifest.getInt("min_sdk") > Build.VERSION.SDK_INT || code <= 0 || code > 2100000000L
                || size <= 0 || size > MAX_APK_BYTES || !manifest.getString("sha256").matches("[0-9a-f]{64}")) {
            throw new IOException("Invalid update metadata");
        }
        return manifest;
    }

    private static void download(JSONObject manifest, File target) throws Exception {
        long size = manifest.getLong("bytes");
        long written = 0;
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        HttpsURLConnection connection = open(manifest.getString("url"));
        try (InputStream input = connection.getInputStream(); FileOutputStream output = new FileOutputStream(target)) {
            byte[] buffer = new byte[65536];
            for (int count; (count = input.read(buffer)) != -1;) {
                written += count;
                if (written > size) throw new IOException("APK exceeds declared size");
                hash.update(buffer, 0, count);
                output.write(buffer, 0, count);
            }
        } finally {
            connection.disconnect();
        }
        if (written != size || !hex(hash.digest()).equals(manifest.getString("sha256"))) {
            throw new IOException("APK integrity mismatch");
        }
    }

    private void verifyPackage(JSONObject manifest, File apk) throws Exception {
        PackageInfo candidate = activity.getPackageManager().getPackageArchiveInfo(apk.getAbsolutePath(), SIGNING_FLAGS);
        PackageInfo installed = installedPackage();
        long code = manifest.getLong("version_code");
        if (candidate == null || !installed.packageName.equals(candidate.packageName)
                || code != candidate.getLongVersionCode() || code <= installed.getLongVersionCode()
                || !manifest.getString("version").equals(candidate.versionName)
                || candidate.applicationInfo == null || candidate.applicationInfo.minSdkVersion != manifest.getInt("min_sdk")
                || !requireSigner(manifest, installed).equals(requireSigner(manifest, candidate))) {
            throw new IOException("APK identity mismatch");
        }
    }

    private static Signature requireSigner(JSONObject manifest, PackageInfo info) throws Exception {
        Signature[] signers = info.signingInfo == null ? null : info.signingInfo.getApkContentsSigners();
        if (signers == null || signers.length != 1 || info.signingInfo.hasMultipleSigners()
                || !hex(MessageDigest.getInstance("SHA-256").digest(signers[0].toByteArray()))
                    .equals(manifest.getString("apk_signer_sha256"))) {
            throw new IOException("APK signer mismatch");
        }
        return signers[0];
    }

    private static String hex(byte[] bytes) {
        StringBuilder text = new StringBuilder(bytes.length * 2);
        for (byte value : bytes) text.append(String.format(Locale.ROOT, "%02x", value & 0xff));
        return text.toString();
    }
}
