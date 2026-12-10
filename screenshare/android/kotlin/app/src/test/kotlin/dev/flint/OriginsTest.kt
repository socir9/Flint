package dev.flint

import okhttp3.HttpUrl.Companion.toHttpUrl
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OriginsTest {
    @Test
    fun mediaOriginMustMatchExactly() {
        val expected = "wss://ghostdrive.zapto.org:9447"
        assertTrue(isTrustedMediaOrigin("wss://ghostdrive.zapto.org:9447", expected))
        assertFalse(isTrustedMediaOrigin("ws://ghostdrive.zapto.org:9447", expected))
        assertFalse(isTrustedMediaOrigin("wss://evil.example:9447", expected))
        assertFalse(isTrustedMediaOrigin("wss://ghostdrive.zapto.org:9448", expected))
        assertFalse(isTrustedMediaOrigin("wss://user@ghostdrive.zapto.org:9447", expected))
        assertFalse(isTrustedMediaOrigin("wss://ghostdrive.zapto.org:9447?x=1", expected))
        assertFalse(isTrustedMediaOrigin("not a url", expected))
        assertFalse(isTrustedMediaOrigin("wss://ghostdrive.zapto.org:9447", "not a url"))
    }

    @Test
    fun localStackMediaOriginIsAlsoStrict() {
        val expected = "ws://10.0.2.2:7880"
        assertTrue(isTrustedMediaOrigin("ws://10.0.2.2:7880", expected))
        assertFalse(isTrustedMediaOrigin("ws://10.0.2.2:7881", expected))
        assertFalse(isTrustedMediaOrigin("ws://10.0.2.3:7880", expected))
    }

    @Test
    fun storageOriginMustMatchExactly() {
        val expected = "https://ghostdrive.zapto.org:9443"
        assertTrue(isTrustedStorageOrigin("https://ghostdrive.zapto.org:9443/bucket/key?X-Amz-Signature=1".toHttpUrl(), expected))
        assertFalse(isTrustedStorageOrigin("http://ghostdrive.zapto.org:9443/x".toHttpUrl(), expected))
        assertFalse(isTrustedStorageOrigin("https://ghostdrive.zapto.org:9000/x".toHttpUrl(), expected))
        assertFalse(isTrustedStorageOrigin("https://evil.example:9443/x".toHttpUrl(), expected))
        assertFalse(isTrustedStorageOrigin("https://user:pass@ghostdrive.zapto.org:9443/x".toHttpUrl(), expected))
    }
}
