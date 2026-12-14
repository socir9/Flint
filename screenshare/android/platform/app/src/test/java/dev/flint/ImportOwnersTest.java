package dev.flint;
import java.nio.file.*;
import java.util.*;
import org.json.*;
public final class ImportOwnersTest {
    static void check(boolean value){if(!value)throw new AssertionError("incorrect durable owner");}
    @org.junit.Test public void regression() throws Exception { main(new String[0]); }
    public static void main(String[] args)throws Exception {
        Path files=Files.createTempDirectory("flint-owner-journal-test");String owner=UUID.randomUUID().toString();String other=UUID.randomUUID().toString();
        Path directory=files.resolve("screenshare/transfers").resolve(owner);Files.createDirectories(directory);
        Path journal=directory.resolve("owned.json");JSONObject selection=new JSONObject().put("filename","resume.bin").put("size",3).put("checksum_sha256","a".repeat(64));
        JSONObject value=new JSONObject().put("version",2).put("owner",owner).put("selection",selection).put("api","https://owned.invalid/api/v1/");
        Files.write(journal,value.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        check(ImportOwners.owner(files.toFile(),owner,"resume.bin",3,"a".repeat(64)).equals(owner));
        check(ImportOwners.owner(files.toFile(),"","resume.bin",3,"a".repeat(64)).equals(owner));
        check(ImportOwners.owner(files.toFile(),other,"resume.bin",3,"a".repeat(64)).isEmpty());
        check(ImportOwners.owner(files.toFile(),owner,"resume.bin",4,"a".repeat(64)).isEmpty());
        check(ImportOwners.owner(files.toFile(),owner,"resume.bin",3,"b".repeat(64)).isEmpty());
        check(ImportOwners.owner(files.toFile(),owner,"different.bin",3,"a".repeat(64)).isEmpty());
        Files.delete(journal);Path outside=Files.createTempFile("flint-owned-journal",".json");Files.write(outside,value.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));Files.createSymbolicLink(journal,outside);
        check(ImportOwners.owner(files.toFile(),owner,"resume.bin",3,"a".repeat(64)).isEmpty());
        Files.delete(journal);Files.write(journal,"torn json".getBytes(java.nio.charset.StandardCharsets.UTF_8));check(ImportOwners.owner(files.toFile(),owner,"resume.bin",3,"a".repeat(64)).isEmpty());
        Path sound=files.resolve("imports").resolve(UUID.randomUUID().toString()).resolve("tone.wav");Files.createDirectories(sound.getParent());Files.write(sound,new byte[]{1,2,3});
        Path config=files.resolve("flint/sounds.json");Files.createDirectories(config.getParent());Files.write(config,new JSONObject().put("notification",sound.toString()).toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        check(!ImportOwners.owner(files.toFile(),"", "tone.wav",3,ImportStore.hash(sound)).isEmpty());
        Files.write(config,new JSONObject().put("notification",files.resolve("missing.wav").toString()).toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        check(ImportOwners.owner(files.toFile(),"","tone.wav",3,ImportStore.hash(sound)).isEmpty());
        Files.delete(config);check(ImportOwners.owner(files.toFile(),"","tone.wav",3,ImportStore.hash(sound)).isEmpty());
        System.out.println("IMPORT_OWNERS 11 assertions PASS (real JSON journals/settings; no SAF/device)");
    }
}
