package dev.flint

import android.content.SharedPreferences
import java.io.File
import java.io.IOException
import org.json.JSONException
import org.json.JSONObject

internal val screenShareFrameRates = listOf(15, 24, 30, 60, 120)

/** Import only fields Compose can use. Slint retains ownership of its original files. */
@Synchronized
internal fun migrateLegacyPreferences(filesDir: File, preferences: SharedPreferences) {
    val migrated = "slintPreferencesImported"
    if (preferences.getBoolean(migrated, false)) return

    val values = try {
        listOf("flint/theme.json", "flint/capture.json", "screenshare/login.json").map { path ->
            val file = File(filesDir, path)
            if (!file.isFile || file.length() !in 1..16_384) return@map JSONObject()
            try { JSONObject(file.readText()) } catch (_: JSONException) { JSONObject() }
        }
    } catch (_: IOException) {
        // A later launch can retry without discarding the original files.
        return
    }

    val (theme, capture, login) = values
    val edit = preferences.edit()
    if (!preferences.contains("theme") && !preferences.contains("light") && theme.opt("version") == 1) {
        when (theme.opt("mode")) {
            "dark" -> edit.putString("theme", ThemeMode.Dark.name)
            "light" -> edit.putString("theme", ThemeMode.Light.name)
            "matugen" -> edit.putString("theme", ThemeMode.System.name)
            "custom" -> if (!preferences.contains("swatches")) {
                val encoded = theme.optJSONArray("colors")?.toString()
                if (legacyPalette(encoded) != null) edit.putString("legacyPalette", encoded)
            }
        }
    }
    if (!preferences.contains("captureAudio")) {
        (capture.opt("capture_audio") as? Boolean)?.let { edit.putBoolean("captureAudio", it) }
    }
    if (!preferences.contains("captureFps")) {
        (capture.opt("frame_rate") as? Int)?.takeIf(screenShareFrameRates::contains)
            ?.let { edit.putInt("captureFps", it) }
    }
    for ((old, key) in listOf("input_volume" to "inputVolume", "output_volume" to "volume")) {
        if (!preferences.contains(key)) {
            (capture.opt(old) as? Number)?.toFloat()?.takeIf(Float::isFinite)
                ?.let { edit.putFloat(key, it.coerceIn(0f, 100f)) }
        }
    }
    if (!preferences.contains("rememberSession")) {
        (login.opt("remember") as? Boolean)?.let { remember ->
            edit.putBoolean("rememberSession", remember)
            if (remember && !preferences.contains("loginIdentifier")) {
                (login.opt("identifier") as? String)?.takeIf { it.length <= 256 }
                    ?.let { edit.putString("loginIdentifier", it) }
            }
        }
    }
    // Apply preferences and the completion marker in the same AtomicFile write.
    edit.putBoolean(migrated, true).commit()
}

internal fun legacyPalette(value: String?): List<Long>? {
    if (value == null || value.length > 128) return null
    val colors = try { org.json.JSONArray(value) } catch (_: JSONException) { return null }
    if (colors.length() != 5) return null
    return List(colors.length()) { index ->
        val color = colors.opt(index) as? String ?: return null
        if (!color.matches(Regex("#[0-9a-fA-F]{6}"))) return null
        0xff000000L or color.substring(1).toLong(16)
    }
}
