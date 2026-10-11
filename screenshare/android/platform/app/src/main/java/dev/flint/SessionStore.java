package dev.flint;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;
import java.io.*;
import java.security.KeyStore;
import javax.crypto.*;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.SecretKey;
import java.nio.charset.StandardCharsets;

/** Only encrypted cookies reach disk; the non-exportable AES key stays in Keystore. */
final class SessionStore {
    private final AtomicFile file;
    private static final String ALIAS="flint.session.v1";
    SessionStore(Context context){file=new AtomicFile(new File(context.getNoBackupFilesDir(),"session.enc"));}
    private SecretKey key() throws Exception {
        KeyStore store=KeyStore.getInstance("AndroidKeyStore");store.load(null);
        if(store.containsAlias(ALIAS))return (SecretKey)store.getKey(ALIAS,null);
        KeyGenerator generator=KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore");
        generator.init(new KeyGenParameterSpec.Builder(ALIAS,KeyProperties.PURPOSE_ENCRYPT|KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build());
        return generator.generateKey();
    }
    synchronized String read() throws Exception {
        if(!file.getBaseFile().exists())return "";
        byte[] data=file.readFully();if(data.length<29||data.length>65536)throw new IOException("Invalid session envelope");
        Cipher cipher=Cipher.getInstance("AES/GCM/NoPadding");cipher.init(Cipher.DECRYPT_MODE,key(),new GCMParameterSpec(128,data,0,12));
        return new String(cipher.doFinal(data,12,data.length-12),StandardCharsets.UTF_8);
    }
    synchronized void write(String value) throws Exception {
        byte[] plain=value.getBytes(StandardCharsets.UTF_8);if(plain.length>60000)throw new IOException("Session too large");
        Cipher cipher=Cipher.getInstance("AES/GCM/NoPadding");cipher.init(Cipher.ENCRYPT_MODE,key());
        byte[] encrypted=cipher.doFinal(plain);FileOutputStream stream=null;
        try{stream=file.startWrite();stream.write(cipher.getIV());stream.write(encrypted);file.finishWrite(stream);}
        catch(Exception error){if(stream!=null)file.failWrite(stream);throw error;}
        finally{java.util.Arrays.fill(plain,(byte)0);}
    }
    synchronized void clear(){file.delete();}
}
