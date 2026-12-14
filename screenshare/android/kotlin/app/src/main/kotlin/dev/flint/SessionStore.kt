package dev.flint

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.AEADBadTagException
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

internal interface SessionPersistence {
    fun read(): String
    fun write(value: String)
    fun clear()
}

internal class InvalidProtectedSession : IOException("Invalid protected session")

internal class SessionStore(context: Context) : SessionPersistence {
    private val file = AtomicFile(File(context.noBackupFilesDir, "session.enc"))

    private fun existingKey(): SecretKey? = KeyStore.getInstance("AndroidKeyStore").run {
        load(null)
        getKey(ALIAS, null) as? SecretKey
    }

    private fun newKey(): SecretKey =
        KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").run {
            init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build())
            generateKey()
        }

    @Synchronized override fun read(): String {
        val data = try { file.readFully() } catch (failure: FileNotFoundException) {
            if (file.baseFile.exists()) throw failure
            return ""
        }
        if (data.size !in 29..65536) throw InvalidProtectedSession()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, existingKey() ?: throw InvalidProtectedSession(),
            GCMParameterSpec(128, data, 0, 12))
        val plain = try { cipher.doFinal(data, 12, data.size - 12) }
        catch (_: AEADBadTagException) { throw InvalidProtectedSession() }
        return try { plain.decodeToString() } finally { plain.fill(0) }
    }

    @Synchronized override fun write(value: String) {
        val plain = value.encodeToByteArray()
        try {
            require(plain.size in 1..60000)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, existingKey() ?: newKey())
            val encrypted = cipher.doFinal(plain)
            val output = file.startWrite()
            try {
                output.write(cipher.iv)
                output.write(encrypted)
                file.finishWrite(output)
            } catch (failure: Exception) {
                file.failWrite(output)
                throw failure
            }
        } finally { plain.fill(0) }
    }

    @Synchronized override fun clear() { file.delete() }

    private companion object { const val ALIAS = "flint.session.v1" }
}
