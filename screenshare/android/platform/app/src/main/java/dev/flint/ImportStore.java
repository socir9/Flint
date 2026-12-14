package dev.flint;

import java.io.*;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.security.*;
import java.util.*;
import java.util.function.BooleanSupplier;

/** Private SAF copies. In-process leases and validated transfer journals are the
 * only owners. All deletion is confined to UUID children, without following links.
 * The process singleton survives Activity recreation; process death drops leases.
 */
final class ImportStore {
    interface Source { InputStream open() throws IOException; }
    interface Sink { OutputStream open(Path path) throws IOException; }
    interface ResumeLookup {
        // Returns the journal's account, or empty. Never trusts a path from metadata.
        String owner(String account, String name, long bytes, String sha) throws IOException;
    }
    static final class Session {
        final String owner; final long generation;
        Session(String owner, long generation) { this.owner=owner; this.generation=generation; }
    }
    static final class Stats {
        long files, bytes, orphans, orphanBytes, freedBytes, cleanupNanos;
    }
    private final Path root;
    private final ResumeLookup resume;
    private final Map<Path,Integer> leases=new HashMap<>();
    private final Set<Path> active=new HashSet<>();
    private final Map<Path,Session> handoffs=new HashMap<>();
    private volatile Session current=new Session("",0);

    ImportStore(Path privateFiles, ResumeLookup resume) throws IOException {
        Path base=privateFiles.toAbsolutePath().normalize();
        if (!base.equals(base.toRealPath())) throw new IOException("Unsafe private storage.");
        root=base.resolve("imports"); this.resume=resume;
        if (!Files.exists(root, LinkOption.NOFOLLOW_LINKS)) Files.createDirectory(root);
        checkRoot();
    }
    String rootPath() { return root.toString(); }
    Session session() { return current; }
    // Account invalidation never waits for a filesystem scan on the UI thread.
    void account(String value) {
        if (!value.isEmpty()) UUID.fromString(value);
        Session previous=current;
        if (!previous.owner.equals(value)) current=new Session(value,previous.generation+1);
    }
    private boolean valid(Session session) {
        Session live=current;
        return session!=null && !session.owner.isEmpty() && live.owner.equals(session.owner) && live.generation==session.generation;
    }
    Path copy(Session session, String filename, Source source, BooleanSupplier cancelled) throws IOException {
        return copy(session,filename,source,cancelled,path->Files.newOutputStream(path,StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE));
    }
    Path copy(Session session, String filename, Source source, BooleanSupplier cancelled, Sink sink) throws IOException {
        Path directory;
        synchronized(this) {
            checkRoot();
            if (!valid(session)) throw new IOException("File selection belongs to a closed session.");
            directory=root.resolve(UUID.randomUUID().toString());
            Files.createDirectory(directory); active.add(directory);
        }
        boolean committed=false;
        try {
            String name=safeName(filename);
            Path staging=directory.resolve(".staging");
            MessageDigest digest=sha256(); long bytes=0;
            try (InputStream input=source.open(); OutputStream output=sink.open(staging)) {
                if (input==null) throw new IOException("Source unavailable; check file access permission.");
                byte[] buffer=new byte[65536]; int count;
                while ((count=input.read(buffer))!=-1) {
                    if (cancelled.getAsBoolean() || !valid(session)) throw new InterruptedIOException("File import cancelled.");
                    output.write(buffer,0,count); digest.update(buffer,0,count); bytes+=count;
                }
            }
            // Ready bytes and ownership become visible together to synchronized users.
            synchronized(this) {
                if (cancelled.getAsBoolean() || !valid(session)) throw new InterruptedIOException("File import cancelled.");
                checked(directory);
                if (!directory.equals(directory.toRealPath())) throw new IOException("Unsafe import directory.");
                Path file=directory.resolve(name);
                Files.move(staging,file,StandardCopyOption.ATOMIC_MOVE);
                Properties metadata=new Properties();
                metadata.setProperty("version","1"); metadata.setProperty("owner",session.owner);
                metadata.setProperty("name",name); metadata.setProperty("bytes",Long.toString(bytes));
                metadata.setProperty("sha256",hex(digest.digest()));
                save(directory,metadata);
                handoffs.put(file,session); committed=true; return file;
            }
        } finally {
            synchronized(this) {
                active.remove(directory);
                if (!committed) erase(directory);
            }
        }
    }
    /** Convert one picker handoff into an Arc-owned Rust lease. */
    synchronized void claim(String value) throws IOException {
        Path file=checkedFile(value);
        Properties metadata=metadata(file.getParent());
        Session handoff=handoffs.get(file);
        if (!current.owner.equals(metadata.getProperty("owner")) || !valid(handoff))
            throw new IOException("Import belongs to another or closed session.");
        handoffs.remove(file);
        leases.merge(file,1,Integer::sum);
    }
    synchronized void abandon(String value) throws IOException {
        if(value.startsWith(root.toString()+File.separator)) handoffs.remove(checkedFile(value));
    }
    synchronized void release(String value) throws IOException {
        Path file=checkedFile(value);
        Integer count=leases.get(file);
        if (count==null) throw new IOException("Import lease is not active.");
        if (count==1) leases.remove(file); else leases.put(file,count-1);
    }
    synchronized Stats cleanup() throws IOException {
        long start=System.nanoTime(); Stats stats=new Stats(); checkRoot();
        handoffs.entrySet().removeIf(entry->!valid(entry.getValue()));
        try (DirectoryStream<Path> dirs=Files.newDirectoryStream(root)) {
            for (Path directory:dirs) {
                if (!uuid(directory.getFileName().toString())) continue;
                checked(directory);
                if (Files.isSymbolicLink(directory)) { Files.delete(directory); continue; }
                if (!Files.isDirectory(directory,LinkOption.NOFOLLOW_LINKS)) continue;
                boolean live=active.contains(directory) || leases.keySet().stream().anyMatch(p->p.getParent().equals(directory))
                    || handoffs.keySet().stream().anyMatch(p->p.getParent().equals(directory));
                if (live) { stats.bytes+=size(directory); stats.files++; continue; }
                Properties m=metadata(directory);
                String name=m.getProperty("name","");
                Path file=directory.resolve(name);
                boolean ready=!name.isEmpty() && safeName(name).equals(name) && Files.isRegularFile(file,LinkOption.NOFOLLOW_LINKS)
                    && !Files.isSymbolicLink(file);
                // Existing imports from before metadata: infer ownership only from a
                // matching durable journal (filename + size + streaming SHA256).
                if (!ready && m.isEmpty()) {
                    try (DirectoryStream<Path> files=Files.newDirectoryStream(directory)) {
                        for(Path candidate:files) {
                            if (Files.isRegularFile(candidate,LinkOption.NOFOLLOW_LINKS) && !candidate.getFileName().toString().startsWith(".")) {
                                file=candidate; name=file.getFileName().toString(); ready=true; break;
                            }
                        }
                    }
                }
                boolean resumable=false;
                if (ready) {
                    long bytes=Files.size(file);
                    String sha=m.getProperty("sha256");
                    if (sha==null) sha=hash(file);
                    String account=resume.owner(m.getProperty("owner",""),name,bytes,sha);
                    resumable=!account.isEmpty();
                    if(resumable && m.isEmpty()) {
                        m.setProperty("version","1"); m.setProperty("name",name); m.setProperty("owner",account);
                        m.setProperty("bytes",Long.toString(bytes));m.setProperty("sha256",sha);save(directory,m);
                    }
                }
                long bytes=size(directory);
                if (resumable) {stats.files++;stats.bytes+=bytes;}
                else {erase(directory);stats.freedBytes+=bytes;}
            }
        }
        // Any failed removal throws, rather than reporting zero orphans as success.
        stats.cleanupNanos=System.nanoTime()-start; return stats;
    }
    private void checkRoot() throws IOException {
        if (Files.isSymbolicLink(root) || !root.equals(root.toRealPath())) throw new IOException("Unsafe import root.");
    }
    private Path checked(Path directory) throws IOException {
        checkRoot(); Path normalized=directory.toAbsolutePath().normalize();
        if (!normalized.getParent().equals(root) || !uuid(normalized.getFileName().toString())) throw new IOException("Invalid import path.");
        return normalized;
    }
    private Path checkedFile(String value) throws IOException {
        Path file=Paths.get(value).toAbsolutePath().normalize(); checked(file.getParent());
        if (Files.isSymbolicLink(file.getParent()) || Files.isSymbolicLink(file) || !Files.isRegularFile(file,LinkOption.NOFOLLOW_LINKS))
            throw new IOException("Unsafe imported file.");
        return file;
    }
    private Properties metadata(Path directory) throws IOException {
        Properties value=new Properties(); Path path=directory.resolve(".ownership");
        if (!Files.exists(path,LinkOption.NOFOLLOW_LINKS)) return value;
        if (Files.isSymbolicLink(path) || !Files.isRegularFile(path,LinkOption.NOFOLLOW_LINKS) || Files.size(path)>8192)
            throw new IOException("Invalid import ownership metadata.");
        try(InputStream input=Files.newInputStream(path,LinkOption.NOFOLLOW_LINKS)){value.load(input);}
        catch(IllegalArgumentException error){throw new IOException("Invalid import ownership metadata.",error);}
        return value;
    }
    private void save(Path directory,Properties value) throws IOException {
        Path temporary=directory.resolve(".ownership.tmp");
        ByteArrayOutputStream bytes=new ByteArrayOutputStream(); value.store(bytes,"Flint private import v1");
        try(java.nio.channels.FileChannel output=java.nio.channels.FileChannel.open(temporary,StandardOpenOption.CREATE_NEW,StandardOpenOption.WRITE,LinkOption.NOFOLLOW_LINKS)) {
            java.nio.ByteBuffer buffer=java.nio.ByteBuffer.wrap(bytes.toByteArray());
            while(buffer.hasRemaining()) output.write(buffer);
            output.force(true);
        }
        Files.move(temporary,directory.resolve(".ownership"),StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING);
    }
    private void erase(Path directory) throws IOException {
        checked(directory);
        // No FOLLOW_LINKS. A malicious child link itself is removed, never its target.
        Files.walkFileTree(directory,new SimpleFileVisitor<Path>() {
            @Override public FileVisitResult visitFile(Path file,BasicFileAttributes attrs)throws IOException {Files.delete(file);return FileVisitResult.CONTINUE;}
            @Override public FileVisitResult postVisitDirectory(Path dir,IOException error)throws IOException {if(error!=null)throw error;Files.delete(dir);return FileVisitResult.CONTINUE;}
        });
    }
    private long size(Path directory) throws IOException {
        final long[] bytes={0};
        Files.walkFileTree(directory,new SimpleFileVisitor<Path>() {
            @Override public FileVisitResult visitFile(Path file,BasicFileAttributes attrs){if(attrs.isRegularFile())bytes[0]+=attrs.size();return FileVisitResult.CONTINUE;}
        }); return bytes[0];
    }
    static String safeName(String name) {
        if(name==null) name="attachment";
        name=name.replaceAll("[\\p{Cntrl}/\\\\]","_");
        if(name.startsWith(".") || name.isEmpty()) name="attachment";
        return name.substring(0,Math.min(120,name.length()));
    }
    private static boolean uuid(String value) { try{return UUID.fromString(value).toString().equals(value);}catch(IllegalArgumentException error){return false;} }
    private static MessageDigest sha256() {try{return MessageDigest.getInstance("SHA-256");}catch(NoSuchAlgorithmException e){throw new AssertionError(e);} }
    private static String hex(byte[] bytes) {StringBuilder value=new StringBuilder();for(byte b:bytes)value.append(String.format(Locale.ROOT,"%02x",b));return value.toString();}
    static String hash(Path path)throws IOException {MessageDigest digest=sha256();try(InputStream input=Files.newInputStream(path,LinkOption.NOFOLLOW_LINKS)){byte[] buffer=new byte[65536];int n;while((n=input.read(buffer))!=-1)digest.update(buffer,0,n);}return hex(digest.digest());}
}
