package dev.flint

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch

class PushMessagingService : FirebaseMessagingService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onNewToken(token: String) {
        PushRegistration.save(this, token)
        scope.launch { PushRegistration.register(this@PushMessagingService, OrbitApi(SessionStore(this@PushMessagingService))) }
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val conversation = message.data["conversation_id"].orEmpty()
        if (conversation.isBlank()) return
        val body = message.data["body"] ?: message.notification?.body ?: "New message"
        MessageNotifier(this).show(
            conversation,
            message.notification?.title,
            message.data["message_id"].orEmpty(),
            body,
        )
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }
}
