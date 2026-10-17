package dev.flint;
import java.io.*;
import java.util.UUID;
import org.json.*;
/** Durable owners, read from existing bounded local journals and settings. */
final class ImportOwners {
    static String owner(File privateFiles,String account,String name,long bytes,String sha) throws IOException {
        // Legacy settings can still own a sound imported before v1 metadata.
        java.nio.file.Path soundConfig=privateFiles.toPath().resolve("flint/sounds.json");
        if(java.nio.file.Files.isRegularFile(soundConfig,java.nio.file.LinkOption.NOFOLLOW_LINKS)&&java.nio.file.Files.size(soundConfig)<=65536) {
            try {
                JSONObject config=new JSONObject(new String(java.nio.file.Files.readAllBytes(soundConfig),java.nio.charset.StandardCharsets.UTF_8));
                for(String key:new String[]{"notification","ringtone","busy"}) {
                    String value=config.optString(key,""); if(value.isEmpty())continue;
                    try {
                        java.nio.file.Path path=java.nio.file.Paths.get(value).toRealPath();
                        java.nio.file.Path root=privateFiles.toPath().resolve("imports");
                        if(path.startsWith(root)&&path.getFileName().toString().equals(name)
                            &&java.nio.file.Files.size(path)==bytes&&ImportStore.hash(path).equals(sha))
                            return account.isEmpty()?"00000000-0000-0000-0000-000000000000":account;
                    } catch(java.nio.file.NoSuchFileException | java.nio.file.InvalidPathException ignored) {
                        // A stale sound setting cannot own an unrelated import.
                    }
                }
            } catch(JSONException ignored) { /* Invalid settings are not an owner. */ }
        }
        java.nio.file.Path transfers=privateFiles.toPath().resolve("screenshare/transfers");
        if(!java.nio.file.Files.exists(transfers,java.nio.file.LinkOption.NOFOLLOW_LINKS))return "";
        if(!transfers.toRealPath().equals(transfers))throw new IOException("Unsafe transfer storage.");
        try(java.nio.file.DirectoryStream<java.nio.file.Path> accounts=java.nio.file.Files.newDirectoryStream(transfers)) {
            for(java.nio.file.Path directory:accounts) {
                String owner=directory.getFileName().toString();
                try { UUID.fromString(owner); } catch(IllegalArgumentException ignored) { continue; }
                if(!account.isEmpty()&&!account.equals(owner))continue;
                if(java.nio.file.Files.isSymbolicLink(directory)||!java.nio.file.Files.isDirectory(directory))continue;
                try(java.nio.file.DirectoryStream<java.nio.file.Path> journals=java.nio.file.Files.newDirectoryStream(directory,"*.json")) {
                    for(java.nio.file.Path journal:journals) {
                        if(java.nio.file.Files.isSymbolicLink(journal)||!java.nio.file.Files.isRegularFile(journal)||java.nio.file.Files.size(journal)>65536)continue;
                        try {
                            JSONObject saved=new JSONObject(new String(java.nio.file.Files.readAllBytes(journal),java.nio.charset.StandardCharsets.UTF_8));
                            JSONObject selection=saved.getJSONObject("selection");
                            if(saved.optInt("version")==2&&saved.optString("owner").equals(owner)
                                &&selection.optString("filename").equals(name)&&selection.optLong("size",-1)==bytes
                                &&selection.optString("checksum_sha256").equals(sha))return owner;
                        } catch(JSONException ignored) { /* A torn unrelated journal cannot own this import. */ }
                    }
                }
            }
        }
        return "";
    }

}
