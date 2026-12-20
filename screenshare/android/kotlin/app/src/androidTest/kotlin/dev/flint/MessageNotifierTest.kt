package dev.flint

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.os.Build
import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test

class MessageNotifierTest {
    @Test
    fun postsPrivateMessageAlertAndClearsItWhenOpened() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        if (Build.VERSION.SDK_INT >= 33) instrumentation.uiAutomation.grantRuntimePermission(
            context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val notifier = MessageNotifier(context)
        val manager = context.getSystemService(NotificationManager::class.java)
        val conversation = "test-dm"
        try {
            notifier.show(conversation, "Test sender", "current", "Private text")
            await { manager.activeNotifications.any { it.tag == conversation } }
            val posted = manager.activeNotifications.single { it.tag == conversation }.notification
            assertEquals(Notification.CATEGORY_MESSAGE, posted.category)
            assertEquals(Notification.VISIBILITY_PRIVATE, posted.visibility)
            assertEquals("Test sender", posted.extras.getCharSequence(Notification.EXTRA_TITLE))
            assertEquals("Flint", posted.publicVersion.extras.getCharSequence(Notification.EXTRA_TITLE))
            assertEquals("Private text", posted.extras.getCharSequence(Notification.EXTRA_TEXT))
            assertEquals("New message", posted.publicVersion.extras.getCharSequence(Notification.EXTRA_TEXT))
            assertNotNull(posted.contentIntent)
            notifier.removeDeleted(setOf("older"))
            assertTrue(manager.activeNotifications.any { it.tag == conversation })
            MessageNotifier(context).removeDeleted(setOf("current"))
            await { manager.activeNotifications.none { it.tag == conversation } }
            notifier.show(conversation, "Test sender", "current", "Private text")
            await { manager.activeNotifications.any { it.tag == conversation } }
            // A new instance has no in-memory record of the posted messages.
            MessageNotifier(context).clear()
            await { manager.activeNotifications.none { it.tag == conversation } }
        } finally {
            notifier.cancel(conversation)
        }
    }

    private fun await(condition: () -> Boolean) {
        val deadline = SystemClock.elapsedRealtime() + 8_000
        while (!condition() && SystemClock.elapsedRealtime() < deadline) SystemClock.sleep(50)
        assertTrue("Notification state did not update", condition())
    }
}
