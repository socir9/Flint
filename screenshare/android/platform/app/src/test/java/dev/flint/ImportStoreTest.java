package dev.flint;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;

/** Plain JVM tests of the exact store used by the SAF adapter; no mocked filesystem. */
public final class ImportStoreTest {
    static final String ACCOUNT=UUID.randomUUID().toString(), OTHER=UUID.randomUUID().toString();
    static int cases;
    static void check(boolean value,String detail) { if(!value)throw new AssertionError(detail); }
    interface Test {void run()throws Exception;}
    static void test(String name,Test test)throws Exception {test.run();cases++;System.out.println("PASS "+name);}
    static final class Fixture {
        final Path files=Files.createTempDirectory("flint-owned-import-test");
        final AtomicBoolean journal=new AtomicBoolean();
        final ImportStore.ResumeLookup lookup=(account,name,bytes,sha)->journal.get()&&(account.isEmpty()||account.equals(ACCOUNT))?ACCOUNT:"";
        ImportStore store=new ImportStore(files,lookup);
        Fixture()throws Exception {store.account(ACCOUNT);}
        Path copy(String name)throws Exception{return store.copy(store.session(),name,()->new ByteArrayInputStream(new byte[]{1,2,3}),()->false);}
        long entries()throws IOException {try(java.util.stream.Stream<Path> entries=Files.list(files.resolve("imports"))){return entries.count();}}
        void empty()throws Exception {ImportStore.Stats stats=store.cleanup();check(stats.orphans==0&&stats.orphanBytes==0&&stats.bytes==0&&entries()==0,"orphan data remains");}
    }
    static void failure(ImportStore.Source source,ImportStore.Sink sink)throws Exception {
        Fixture f=new Fixture();boolean failed=false;
        try{f.store.copy(f.store.session(),"failure.bin",source,()->false,sink);}catch(IOException expected){failed=true;}
        check(failed,"expected import failure");f.empty();
    }
    @org.junit.Test public void regression() throws Exception { main(new String[0]); }
    public static void main(String[] args)throws Exception {
        test("small import + ready metadata + draft release",()->{Fixture f=new Fixture();check(f.store.rootPath().equals(f.files.resolve("imports").toString()),"wrong private root");Path p=f.copy("small.bin");check(Arrays.equals(Files.readAllBytes(p),new byte[]{1,2,3}),"wrong contents");check(Files.exists(p.getParent().resolve(".ownership")),"missing ownership");f.store.claim(p.toString());f.store.cleanup();check(Files.exists(p),"active draft deleted");f.store.release(p.toString());f.empty();});
        test("streaming 128 MiB with 32 MiB heap",()->{
            Fixture f=new Fixture();final long total=128L*1024*1024;long start=System.nanoTime();
            Path p=f.store.copy(f.store.session(),"large.bin",()->new InputStream(){long remaining=total;public int read(){if(remaining==0)return -1;remaining--;return 71;}public int read(byte[] b,int off,int n){if(remaining==0)return -1;n=(int)Math.min(n,remaining);Arrays.fill(b,off,off+n,(byte)71);remaining-=n;return n;}},()->false);
            check(Files.size(p)==total,"truncated large import");long imported=System.nanoTime()-start;f.store.claim(p.toString());f.store.release(p.toString());ImportStore.Stats stats=f.store.cleanup();f.empty();
            String peak=Files.exists(Paths.get("/proc/self/status"))?Files.readAllLines(Paths.get("/proc/self/status")).stream().filter(line->line.startsWith("VmHWM:")).findFirst().orElse("unavailable"):"unavailable (no procfs)";
            System.out.println("IMPORT_HARNESS bytes="+total+" import_ns="+imported+" cleanup_ns="+stats.cleanupNanos+" freed_bytes="+stats.freedBytes+" peak_process="+peak+" heap_max="+Runtime.getRuntime().maxMemory());
        });
        test("partial read failure",()->failure(()->new InputStream(){int n;public int read()throws IOException{if(n++<70000)return 1;throw new IOException("fixture partial failure");}},p->Files.newOutputStream(p,StandardOpenOption.CREATE_NEW)));
        test("SAF permission denied",()->failure(()->{throw new java.nio.file.AccessDeniedException("owned SAF fixture");},p->Files.newOutputStream(p,StandardOpenOption.CREATE_NEW)));
        test("disk full after partial write",()->failure(()->new ByteArrayInputStream(new byte[131072]),p->new FilterOutputStream(Files.newOutputStream(p,StandardOpenOption.CREATE_NEW)){int written;public void write(byte[] b,int off,int n)throws IOException{out.write(b,off,Math.min(n,32));written+=n;throw new IOException("No space left on device (injected sink)");}}));
        test("cancelled import",()->{Fixture f=new Fixture();try{f.store.copy(f.store.session(),"cancel.bin",()->new ByteArrayInputStream(new byte[4]),()->true);throw new AssertionError("accepted cancelled copy");}catch(InterruptedIOException expected){}f.empty();});
        test("cancelled picker has no filesystem effect",()->{Fixture f=new Fixture();f.empty();});
        test("failed upload retains draft; discard releases",()->{Fixture f=new Fixture();Path p=f.copy("retry.bin");f.store.claim(p.toString());check(f.store.cleanup().files==1,"failed upload source lost");f.store.release(p.toString());f.empty();});
        test("success removes journal and source",()->{Fixture f=new Fixture();Path p=f.copy("success.bin");f.store.claim(p.toString());f.journal.set(true);check(Files.exists(p),"upload lost source");f.journal.set(false);f.store.release(p.toString());f.empty();});
        test("cancellation retains resume owner until explicit discard",()->{Fixture f=new Fixture();Path p=f.copy("resume.bin");f.store.claim(p.toString());f.journal.set(true);f.store.release(p.toString());f.store.cleanup();check(Files.exists(p),"resume owner lost");f.journal.set(false);f.empty();});
        test("restart interrupted staging",()->{Fixture f=new Fixture();Path dir=f.files.resolve("imports").resolve(UUID.randomUUID().toString());Files.createDirectory(dir);Files.write(dir.resolve(".staging"),new byte[2048]);f.store=new ImportStore(f.files,f.lookup);f.empty();});
        test("restart draft without durable owner",()->{Fixture f=new Fixture();f.copy("draft.bin");f.store=new ImportStore(f.files,f.lookup);f.empty();});
        test("restart active transfer + reselection + success",()->{Fixture f=new Fixture();Path old=f.copy("resume.bin");f.journal.set(true);f.store=new ImportStore(f.files,f.lookup);f.store.account(ACCOUNT);f.store.cleanup();check(Files.exists(old),"durable source removed");Path selected=f.copy("resume.bin");f.store.claim(selected.toString());f.journal.set(false);f.store.release(selected.toString());f.empty();});
        test("logout/change account isolate claim but preserve active transfer",()->{Fixture f=new Fixture();Path p=f.copy("active.bin");f.store.claim(p.toString());f.store.account("");f.store.cleanup();check(Files.exists(p),"logout deleted active source");f.store.account(OTHER);try{f.store.claim(p.toString());throw new AssertionError("cross-account claim");}catch(IOException expected){}f.store.release(p.toString());f.empty();});
        test("account change while copying cancels commit",()->{Fixture f=new Fixture();AtomicBoolean first=new AtomicBoolean(true);try{f.store.copy(f.store.session(),"switch.bin",()->new ByteArrayInputStream(new byte[16]){public synchronized int read(byte[] b,int off,int n){if(first.getAndSet(false)){f.store.account(OTHER);}return super.read(b,off,n);}},()->false);throw new AssertionError("stale import committed");}catch(InterruptedIOException expected){}f.empty();});
        test("invalid paths and unsafe filenames",()->{Fixture f=new Fixture();Path original=f.files.resolve("user-original.bin");Files.write(original,new byte[]{9});try{f.store.claim(original.toString());throw new AssertionError("accepted unmanaged path");}catch(IOException expected){}Path p=f.copy("../../escape\\bad\n.bin");check(p.getParent().getParent().equals(f.files.resolve("imports")),"traversal");f.store.claim(p.toString());f.store.release(p.toString());f.empty();check(Files.readAllBytes(original)[0]==9,"original changed");});
        test("symlink directory and nested symlink never delete original",()->{Fixture f=new Fixture();Path outside=Files.createTempDirectory("flint-owned-original");Path original=outside.resolve("precious");Files.write(original,new byte[]{9});Path link=f.files.resolve("imports").resolve(UUID.randomUUID().toString());Files.createSymbolicLink(link,outside);f.store.cleanup();check(Files.exists(original),"symlink escape");Path p=f.copy("safe.bin");Files.createSymbolicLink(p.getParent().resolve("evil"),original);f.store.claim(p.toString());f.store.release(p.toString());f.empty();check(Files.exists(original),"nested escape");});
        test("root symlink is rejected",()->{Path base=Files.createTempDirectory("flint-owned-root");Path outside=Files.createTempDirectory("flint-owned-outside");Files.createSymbolicLink(base.resolve("imports"),outside);try{new ImportStore(base,(a,b,c,d)->"");throw new AssertionError("root link accepted");}catch(IOException expected){}});
        test("stale cleanup during active streaming + idempotence",()->{Fixture f=new Fixture();CountDownLatch entered=new CountDownLatch(1),release=new CountDownLatch(1);ExecutorService worker=Executors.newSingleThreadExecutor();Future<Path> future=worker.submit(()->f.store.copy(f.store.session(),"active.bin",()->new ByteArrayInputStream(new byte[16]){public synchronized int read(byte[] b,int off,int n){entered.countDown();try{release.await();}catch(InterruptedException e){throw new AssertionError(e);}return super.read(b,off,n);}},()->false));check(entered.await(5,TimeUnit.SECONDS),"copy not started");f.store.cleanup();release.countDown();Path p=future.get(5,TimeUnit.SECONDS);worker.shutdown();f.store.cleanup();check(Files.exists(p),"handoff deleted");f.store.claim(p.toString());f.store.release(p.toString());f.empty();f.empty();});
        System.out.println("IMPORT_STORE_TESTS "+cases+" PASS");
    }
}
