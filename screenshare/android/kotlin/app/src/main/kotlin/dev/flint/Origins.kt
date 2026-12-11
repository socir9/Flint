package dev.flint

import java.net.URI
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull

/**
 * Trusted-origin checks. A URL is accepted only when it matches the configured
 * origin exactly (scheme, host, port) and carries no credentials, query or fragment.
 * The expected origins are BuildConfig values: production for release builds and the
 * local stack only for `-PflintLocalStack=true` debug builds.
 */
internal fun isTrustedMediaOrigin(value: String, expectedOrigin: String): Boolean {
    val url = runCatching { URI(value) }.getOrNull() ?: return false
    val expected = runCatching { URI(expectedOrigin) }.getOrNull() ?: return false
    if (url.scheme == null || url.host == null || expected.scheme == null || expected.host == null) return false
    return url.scheme.equals(expected.scheme, ignoreCase = true) &&
        url.host.equals(expected.host, ignoreCase = true) && url.port == expected.port &&
        url.userInfo == null && url.query == null && url.fragment == null
}

internal fun isTrustedStorageOrigin(url: HttpUrl, expectedOrigin: String): Boolean {
    val expected = expectedOrigin.toHttpUrlOrNull() ?: return false
    return url.scheme == expected.scheme && url.host == expected.host && url.port == expected.port &&
        url.username.isEmpty() && url.password.isEmpty()
}
