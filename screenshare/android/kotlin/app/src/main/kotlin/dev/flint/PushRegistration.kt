package dev.flint

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

internal object PushRegistration {
    private const val PREFS = "push_registration"
    private const val TOKEN = "fcm_token"

    fun save(context: Context, token: String) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit()
            .putString(TOKEN, token).apply()
    }

    fun token(context: Context): String = context
        .getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(TOKEN, "").orEmpty()

    suspend fun register(context: Context, api: OrbitApi) {
        val token = token(context)
        if (token.isBlank()) return
        runCatching { withContext(Dispatchers.IO) { api.registerPushToken(token) } }
    }

    suspend fun unregister(context: Context, api: OrbitApi) {
        val token = token(context)
        if (token.isBlank()) return
        runCatching { withContext(Dispatchers.IO) { api.unregisterPushToken(token) } }
    }
}
