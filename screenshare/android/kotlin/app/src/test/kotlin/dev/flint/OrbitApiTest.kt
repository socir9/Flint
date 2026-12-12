package dev.flint

import java.io.File
import java.security.MessageDigest
import kotlinx.coroutines.runBlocking
import okhttp3.HttpUrl.Companion.toHttpUrl
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeout
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class OrbitApiTest {
    private class MemorySessions : SessionPersistence {
        var value = ""
        override fun read() = value
        override fun write(value: String) { this.value = value }
        override fun clear() { value = "" }
    }

    private fun MockWebServer.json(value: String, status: Int = 200, cookie: String? = null) {
        enqueue(MockResponse().setResponseCode(status).setHeader("Content-Type", "application/json").setBody(value)
            .apply { cookie?.let { addHeader("Set-Cookie", "orbitchat_refresh=$it; Path=/api/v1/auth; HttpOnly") } })
    }

    @Test
    fun restoresProtectedSessionAndRotatesExpiredAccess() = runBlocking {
        MockWebServer().use { server ->
            val saved = MemorySessions()
            server.json(grant("one"), cookie = "first")
            server.json(user)
            val client = OrbitApi(saved, server.url("/api/v1/"))
            assertEquals("sam", client.signIn(" sam ", "sample-password", true, false).username)
            val login = server.takeRequest()
            assertEquals("/api/v1/auth/login", login.path)
            assertEquals("orbitchat://app", login.getHeader("Origin"))
            assertEquals("sam", JSONObject(login.body.readUtf8()).getString("username"))
            assertEquals("Bearer one", server.takeRequest().getHeader("Authorization"))
            assertTrue(saved.value.contains("first"))
            assertFalse(saved.value.contains("sample-password"))

            server.json(grant("two"), cookie = "rotated")
            server.json(user)
            val restarted = OrbitApi(saved, server.url("/api/v1/"))
            assertEquals("sam", restarted.restore()?.username)
            assertEquals("orbitchat_refresh=first", server.takeRequest().getHeader("Cookie"))
            assertEquals("Bearer two", server.takeRequest().getHeader("Authorization"))
            assertTrue(saved.value.contains("rotated"))

            server.json("{}", status = 401)
            server.json(grant("three"), cookie = "latest")
            server.json("""{"items":[]}""")
            assertTrue(restarted.conversations(Person.from(JSONObject(user))).isEmpty())
            assertEquals("Bearer two", server.takeRequest().getHeader("Authorization"))
            assertEquals("orbitchat_refresh=rotated", server.takeRequest().getHeader("Cookie"))
            assertEquals("Bearer three", server.takeRequest().getHeader("Authorization"))
        }
        Unit
    }

    @Test
    fun rotatesSlintSessionInAFormatBothClientsCanRead() = runBlocking {
        MockWebServer().use { server ->
            val saved = MemorySessions()
            saved.value = """{"cookies":{"orbitchat_refresh":"orbitchat_refresh=slint; Path=/api/v1/auth; HttpOnly"},"expires":"2099-01-01T00:00:00Z"}"""
            server.json(grant("upgraded"), cookie = "rotated")
            server.json(user)
            assertEquals("sam", OrbitApi(saved, server.url("/api/v1/")).restore()?.username)
            assertEquals("orbitchat_refresh=slint", server.takeRequest().getHeader("Cookie"))
            assertEquals("Bearer upgraded", server.takeRequest().getHeader("Authorization"))

            val updated = JSONObject(saved.value)
            assertTrue(updated.getJSONObject("cookies").getString("orbitchat_refresh").startsWith("orbitchat_refresh=rotated;"))
            assertEquals("2099-01-01T00:00:00Z", updated.getString("expires"))
            server.json(grant("restarted"), cookie = "rotated-again")
            server.json(user)
            assertEquals("sam", OrbitApi(saved, server.url("/api/v1/")).restore()?.username)
            assertEquals("orbitchat_refresh=rotated", server.takeRequest().getHeader("Cookie"))
        }
        Unit
    }

    @Test
    fun unrelatedReadFailureKeepsTheOriginalEncryptedSession() = runBlocking {
        val saved = object : SessionPersistence {
            override fun read(): String = throw java.io.IOException("storage temporarily unavailable")
            override fun write(value: String) = error("Unexpected session write")
            override fun clear() = error("The original session must survive")
        }
        val client = OrbitApi(saved, "http://127.0.0.1:1/api/v1/".toHttpUrl())
        assertThrows(java.io.IOException::class.java) { runBlocking { client.restore() } }
        Unit
    }

    @Test
    fun sendsReplyAndParsesAttachment() = runBlocking {
        MockWebServer().use { server ->
            val saved = MemorySessions()
            server.json(grant("access"), cookie = "secret")
            server.json(user)
            val client = OrbitApi(saved, server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            server.takeRequest()
            server.takeRequest()
            assertEquals("", saved.value)
            server.json("""
                {"id":"message","author_id":"me","content":"hello","created_at":"2026-01-01T10:00:00Z",
                 "reply_to_id":"parent","reply":{"excerpt":"earlier"},"reactions":[],
                 "attachments":[{"upload_id":"image","filename":"image.png","content_type":"image/png",
                   "checksum_sha256":"abcd","size":123}]}
            """.trimIndent())
            val result = client.send("chat", " hello ", "parent", listOf("image"), "nonce")
            val request = server.takeRequest()
            val payload = JSONObject(request.body.readUtf8())
            assertEquals("/api/v1/direct-conversations/chat/messages", request.path)
            assertEquals("nonce", request.getHeader("Idempotency-Key"))
            assertEquals("parent", payload.getString("reply_to_id"))
            assertEquals("image", payload.getJSONArray("attachment_ids").getString(0))
            assertEquals("hello", result.body)
            assertEquals("earlier", result.quote)
            assertTrue(result.attachments.single().image)
        }
        Unit
    }

    @Test
    fun preparesRecordingsAsScopedVoiceUploadsAndRecognizesOldRecordings() = runBlocking {
        MockWebServer().use { server ->
            server.json(grant("access"))
            server.json(user)
            val client = OrbitApi(MemorySessions(), server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            server.takeRequest()
            server.takeRequest()
            val file = File.createTempFile("recorded-voice", ".wav")
            try {
                server.json("{}", status = 422)
                try {
                    client.upload("chat", StagedFile(file, VOICE_MESSAGE_NAME, VOICE_MIME, "a".repeat(64), recordedVoice = true))
                    fail("The fixture rejects the upload after recording the prepare request")
                } catch (failure: HttpFailure) {
                    assertEquals(422, failure.status)
                }
                val request = server.takeRequest()
                assertEquals("/api/v1/uploads/prepare", request.path)
                val payload = JSONObject(request.body.readUtf8())
                assertEquals("voice_message", payload.getString("purpose"))
                assertEquals("chat", payload.getString("conversation_id"))
                assertEquals("audio/wav", payload.getString("content_type"))
            } finally { file.delete() }
        }
        val sent = Attachment.from(JSONObject("""
            {"upload_id":"voice","filename":"Recording.wav","content_type":"audio/wav","size":55,
             "voice":{"duration_ms":900}}
        """.trimIndent()))
        assertTrue(sent.voiceMessage)
        assertEquals(900, sent.voiceDurationMs)
        val legacy = Attachment("old", LEGACY_VOICE_MESSAGE_NAME, "application/octet-stream", 55, "")
        assertTrue(legacy.audio)
        assertFalse(legacy.copy(name = "Other data.m4a").audio)
        Unit
    }

    @Test
    fun addsAndRemovesAMessageReaction() = runBlocking {
        MockWebServer().use { server ->
            server.json(grant("access"))
            server.json(user)
            val client = OrbitApi(MemorySessions(), server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            server.takeRequest()
            server.takeRequest()
            server.json("{}")
            client.setMessageReaction("message", "👎", remove = false)
            val added = server.takeRequest()
            assertEquals("POST", added.method)
            assertEquals("/api/v1/messages/message/reactions", added.path)
            assertEquals("👎", JSONObject(added.body.readUtf8()).getString("emoji"))
            server.json("", status = 204)
            client.setMessageReaction("message", "👎", remove = true)
            val removed = server.takeRequest()
            assertEquals("DELETE", removed.method)
            assertEquals(listOf("messages", "message", "reactions", "👎"), removed.requestUrl?.pathSegments?.takeLast(4))
        }
        Unit
    }

    @Test
    fun downloadChecksIntegrityBeforeReplacingFile() = runBlocking {
        MockWebServer().use { server ->
            server.json(grant("access"))
            server.json(user)
            val client = OrbitApi(MemorySessions(), server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            val bytes = "flint"
            val checksum = MessageDigest.getInstance("SHA-256").digest(bytes.toByteArray()).hex()
            val attachment = Attachment("id", "sample", "text/plain", bytes.length.toLong(), checksum)
            val destination = File.createTempFile("verified", ".bin")
            try {
                server.enqueue(MockResponse().setBody(bytes))
                client.download(attachment, destination)
                assertEquals(bytes, destination.readText())
                server.enqueue(MockResponse().setBody("wrong"))
                assertThrows(java.io.IOException::class.java) {
                    runBlocking { client.download(attachment, destination) }
                }
                assertEquals(bytes, destination.readText())
            } finally { destination.delete() }
        }
        Unit
    }

    @Test
    fun corruptStoredJsonIsDiscardedToo() = runBlocking {
        val saved = MemorySessions()
        saved.value = "not-json"
        val client = OrbitApi(saved, "http://127.0.0.1:1/api/v1/".toHttpUrl())
        assertNull(client.restore())
        assertEquals("", saved.value)
        Unit
    }

    @Test
    fun aFailedSessionWriteDoesNotFailTheLogin() = runBlocking {
        MockWebServer().use { server ->
            val saved = object : SessionPersistence {
                var value = ""
                override fun read() = value
                override fun write(value: String) { throw IllegalStateException("keystore unavailable") }
                override fun clear() { value = "" }
            }
            server.json(grant("access"), cookie = "secret")
            server.json(user)
            val client = OrbitApi(saved, server.url("/api/v1/"))
            assertEquals("sam", client.signIn("sam", "sample-password", true, false).username)
        }
        Unit
    }

    @Test
    fun typingUsesOnlyTheConnectedSessionAndNeverSendsTheDraft() = runBlocking {
        MockWebServer().use { server ->
            server.json(grant("access"))
            server.json(user)
            val client = OrbitApi(MemorySessions(), server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            assertFalse(client.typing("chat", true))
            server.enqueue(MockResponse().withWebSocketUpgrade(object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) {
                    webSocket.send("""{"type":"connection.ready"}""")
                }
                override fun onMessage(webSocket: WebSocket, text: String) {
                    val command = JSONObject(text)
                    val op = command.getString("op")
                    if (command.length() == 2 && command.getString("conversation_id") == "chat") {
                        val type = if (op == "typing.start") "typing.started" else "typing.stopped"
                        webSocket.send("""{"type":"$type","data":{"conversation_id":"chat","user_id":"peer"}}""")
                    }
                }
            }))
            var started = false
            withTimeout(10_000) {
                client.events().first { event ->
                    if (event.type == "connected") assertTrue(client.typing("chat", true))
                    if (event.type == "typing.started") {
                        started = true
                        assertTrue(client.typing("chat", false))
                    }
                    event.type == "typing.stopped"
                }
            }
            assertTrue(started)
            assertFalse(client.typing("chat", true))
        }
        Unit
    }

    @Test
    fun realtimeEventsCarryTheMessageIdFromThePayload() = runBlocking {
        MockWebServer().use { server ->
            server.json(grant("access"))
            server.json(user)
            val client = OrbitApi(MemorySessions(), server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            server.enqueue(MockResponse().withWebSocketUpgrade(object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) {
                    webSocket.send("""{"type":"message.updated","sequence":7,"data":{"message_id":"m-1","content":"x"}}""")
                }
            }))
            val event = withTimeout(10_000) { client.events().first { it.type == "message.updated" } }
            assertEquals("m-1", event.messageId)
        }
        Unit
    }

    @Test
    fun aCorruptStoredSessionIsDiscardedInsteadOfFailingEveryLaunch() = runBlocking {
        val saved = object : SessionPersistence {
            var value = "unreadable"
            override fun read(): String = throw InvalidProtectedSession()
            override fun write(value: String) { this.value = value }
            override fun clear() { value = "" }
        }
        val client = OrbitApi(saved, "http://127.0.0.1:1/api/v1/".toHttpUrl())
        assertNull(client.restore())
        assertEquals("", saved.value)
        Unit
    }

    @Test
    fun videoPreviewsReadOnlyTheRequestedRange() = runBlocking {
        MockWebServer().use { server ->
            server.json(grant("access"))
            server.json(user)
            val client = OrbitApi(MemorySessions(), server.url("/api/v1/"))
            client.signIn("sam", "sample-password", false, false)
            server.takeRequest()
            server.takeRequest()
            val clip = Attachment("id", "sample.mp4", "video/mp4", 40, "a".repeat(64))

            server.enqueue(MockResponse().setResponseCode(206).setHeader("Content-Range", "bytes 5-7/40").setBody("abc"))
            assertArrayEquals("abc".toByteArray(), client.readVideoPreview(clip) { read -> read(5, 3) })
            val request = server.takeRequest()
            assertEquals("bytes=5-7", request.getHeader("Range"))
            assertEquals("\"sha256:${clip.sha}\"", request.getHeader("If-Range"))
            assertEquals("Bearer access", request.getHeader("Authorization"))

            server.enqueue(MockResponse().setBody("whole file"))
            assertThrows(java.io.IOException::class.java) {
                runBlocking { client.readVideoPreview(clip) { read -> read(5, 3) } }
            }
            server.takeRequest()
            server.enqueue(MockResponse().setResponseCode(206).setHeader("Content-Range", "bytes 5-7/40")
                .setHeader("ETag", "\"sha256:${"b".repeat(64)}\"").setBody("abc"))
            assertThrows(java.io.IOException::class.java) {
                runBlocking { client.readVideoPreview(clip) { read -> read(5, 3) } }
            }
        }
        Unit
    }

    private companion object {
        const val user = """{"id":"me","username":"sam","display_name":"Sam"}"""
        fun grant(token: String) = """{"access_token":"$token","expires_in":900,"session":{"expires_at":"2099-01-01T00:00:00Z"}}"""
    }
}
