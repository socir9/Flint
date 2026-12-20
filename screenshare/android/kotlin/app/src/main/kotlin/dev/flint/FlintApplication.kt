package dev.flint

import android.app.Application

/** Creates the message channel before Firebase can display a background notification. */
class FlintApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        MessageNotifier(this)
    }
}
