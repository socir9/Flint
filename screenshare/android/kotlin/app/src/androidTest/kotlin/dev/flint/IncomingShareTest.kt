package dev.flint

import android.app.Application
import android.content.ClipData
import android.content.ContentValues
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.provider.MediaStore
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.test.core.app.ApplicationProvider
import androidx.test.filters.SdkSuppress
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test

class IncomingShareTest {
    @get:Rule val compose = createComposeRule()
    private val app get() = ApplicationProvider.getApplicationContext<Application>()
    private val peer = Person("a", "mila", "Mila Novak", "online", "")
    private val chat = Conversation("one", peer)
    private fun show(share: IncomingShare, draft: Draft = Draft(), theme: ThemeMode = ThemeMode.Dark): FlintModel {
        val people = listOf(peer, Person("b","leo","Leo","away",""), Person("c","ania","Ania","online",""),
            Person("d","max","Max","offline",""))
        val state = FlintState(user = Person("me","alex","Alex","",""), restoring = false, online = true,
            active = chat, conversations = listOf(chat), contacts = people, draft = draft, share = share, theme = theme)
        val model = FlintModel(app, state)
        compose.setContent { FlintApp(model) {} }
        compose.onNodeWithText("Share to Flint").assertIsDisplayed()
        return model
    }

    private fun read(intent: Intent) = readShare(intent, app.packageName)
    private fun text(value: String) = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, value)

    @Test fun oneClickRequestsTheLatestUpdateWithoutOpeningARealInstaller() {
        val requests = java.util.concurrent.atomic.AtomicInteger()
        compose.setContent {
            UpdatesScreen {
                requests.incrementAndGet()
                AndroidUpdater.Result(false, "Fixture update verified", null)
            }
        }
        compose.onNodeWithText("Update now").performScrollTo().performClick()
        compose.waitUntil(5000) { compose.onAllNodesWithText("Fixture update verified").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(1, requests.get())
        compose.onNodeWithText("Install update").assertDoesNotExist()
    }

    @Test fun resolvesSystemSharesAndValidatesStreams() {
        for (action in listOf(Intent.ACTION_SEND, Intent.ACTION_SEND_MULTIPLE)) {
            for (type in listOf("text/plain", "image/jpeg", "video/mp4", "audio/mpeg", "application/pdf", "*/*")) {
                val intent = Intent(action).setType(type).setPackage(app.packageName)
                assertEquals(FlintActivity::class.java.name, intent.resolveActivity(app.packageManager)?.className)
            }
        }
        val uri = Uri.parse("content://gallery/1")
        val clip = ClipData.newRawUri("image", uri)
        assertEquals(listOf(uri), read(Intent(Intent.ACTION_SEND).apply { clipData = clip })?.files)
        assertEquals(listOf(uri), read(text("caption").putExtra(Intent.EXTRA_STREAM, uri).apply { clipData = clip })?.files)
        assertNull(read(text("")))
        assertNull(read(text("a".repeat(4001))))
        assertNull(read(text("caption").putExtra(Intent.EXTRA_STREAM, Uri.parse("file:///private"))))
        assertNull(read(text("caption").putExtra(Intent.EXTRA_STREAM, Uri.parse("content://${app.packageName}.updates/x"))))
        assertNull(read(Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM,
            ArrayList((1..11).map { Uri.parse("content://gallery/$it") }))))
    }

    @Test @SdkSuppress(minSdkVersion = 29)
    @OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)
    fun clipboardImagesKeepTextAndWaitForSend() {
        val resolver = app.contentResolver
        val uri = checkNotNull(resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "Pasted.png")
            put(MediaStore.Images.Media.MIME_TYPE, "image/png")
        }))
        val model = FlintModel(app, FlintState(user = Person("me","alex","Alex","",""),
            restoring = false, page = Page.Chats, active = chat, conversations = listOf(chat)))
        try {
            val image = Bitmap.createBitmap(80, 60, Bitmap.Config.ARGB_8888)
            resolver.openOutputStream(uri)!!.use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
            val clipboard = object : Clipboard {
                override suspend fun getClipEntry() = ClipEntry(ClipData.newUri(resolver, "photo", uri))
                override suspend fun setClipEntry(clipEntry: ClipEntry?) = error("Unexpected clipboard write")
                override val nativeClipboard: android.content.ClipboardManager get() = error("No host clipboard")
            }
            compose.setContent {
                CompositionLocalProvider(LocalClipboard provides clipboard) { FlintApp(model) {} }
            }
            compose.onNodeWithContentDescription("Attach files").performClick()
            compose.onNodeWithText("Photo or video").assertIsDisplayed()
            compose.onNodeWithText("Paste image").assertDoesNotExist()
            androidx.test.platform.app.InstrumentationRegistry.getInstrumentation()
                .sendKeyDownUpSync(android.view.KeyEvent.KEYCODE_BACK)
            compose.onNodeWithText("Photo or video").assertDoesNotExist()
            compose.onNode(hasSetTextAction()).performTextInput("caption")
            compose.waitUntil(5000) { model.state.value.draft.text == "caption" }
            compose.runOnIdle {
                model.pasteImages(ClipData.newRawUri("unsafe", Uri.parse("file:///private.jpg")))
                assertTrue(model.state.value.draft.files.isEmpty())
            }
            compose.onNode(hasSetTextAction()).performClick().performKeyInput {
                keyDown(Key.CtrlLeft)
                pressKey(Key.V)
                keyUp(Key.CtrlLeft)
            }
            compose.waitUntil(5000) { model.state.value.draft.files.size == 1 }
            val state = model.state.value
            assertEquals("caption", state.draft.text)
            assertTrue(state.messages.isEmpty() && state.sending.isEmpty())
            assertTrue(resolver.openInputStream(uri)!!.use { it.readBytes() }
                .contentEquals(state.draft.files.single().file.readBytes()))
        } finally {
            model.state.value.draft.files.forEach { it.file.delete() }
            resolver.delete(uri, null, null)
        }
    }

    @Test fun searchAndAppendLinkWithoutSending() {
        val share = checkNotNull(read(text("https://example.org/hiking")))
        val model = show(share, Draft(text = "Saturday?"))
        compose.onNodeWithText("Search friends").performTextInput("@mila")
        compose.onNodeWithText("Leo").assertDoesNotExist()
        compose.onNodeWithText(peer.name).performClick()
        compose.waitForIdle()
        val state = model.state.value
        assertNull(state.share)
        assertEquals(Page.Chats, state.page)
        assertEquals("Saturday?\nhttps://example.org/hiking", state.draft.text)
        assertTrue(state.sending.isEmpty() && state.messages.isEmpty())
    }

    @Test fun cancelKeepsDraftAndBusyEditIsNotOverwritten() {
        val original = Draft(text = "Editing", editing = "msg")
        val model = show(checkNotNull(read(text("New text"))), original)
        compose.onNodeWithText(peer.name).performClick()
        compose.onNodeWithText("Finish your edit or voice message in this chat first.").assertIsDisplayed()
        compose.onNodeWithContentDescription("Cancel share").performClick()
        compose.waitForIdle()
        assertEquals(original, model.state.value.draft)
        assertNull(model.state.value.share)
    }

    @Test fun unreadableAttachmentLeavesDraftUntouched() {
        val original = Draft(text = "Saturday?")
        val share = checkNotNull(read(text("Caption").putExtra(Intent.EXTRA_STREAM,
            Uri.parse("content://dev.flint.missing/file.pdf"))))
        val model = show(share, original)
        compose.onNodeWithText(peer.name).performClick()
        compose.waitUntil(5000) { model.state.value.shareError.isNotEmpty() }
        assertEquals(original, model.state.value.draft)
        assertSame(share, model.state.value.share)
        assertNull(model.state.value.shareRecipient)
    }

    @Test @SdkSuppress(minSdkVersion = 29)
    fun multipleImagesKeepOrderAndCaption() {
        val resolver = app.contentResolver
        val uris = arrayListOf<Uri>()
        var model: FlintModel? = null
        try {
            for (i in 1..2) {
                val uri = checkNotNull(resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, "Flint Test $i.png")
                    put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                }))
                uris.add(uri)
                val image = Bitmap.createBitmap(80, 120, Bitmap.Config.ARGB_8888)
                image.eraseColor(if (i == 1) 0xff36879c.toInt() else 0xffec9853.toInt())
                resolver.openOutputStream(uri)!!.use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
            }
            val share = checkNotNull(read(Intent(Intent.ACTION_SEND_MULTIPLE).setType("image/*")
                .putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris).putExtra(Intent.EXTRA_TEXT, "Two photos")))
            val owner = show(share, theme = ThemeMode.Light)
            model = owner
            compose.waitUntil(5000) { compose.onAllNodesWithContentDescription("Attachment preview").fetchSemanticsNodes().isNotEmpty() }
            compose.onNodeWithText(peer.name).performClick()
            compose.waitUntil(5000) { owner.state.value.share == null }
            val draft = owner.state.value.draft
            assertEquals("Two photos", draft.text)
            assertEquals(2, draft.files.size)
            draft.files.forEachIndexed { index, file ->
                assertTrue(resolver.openInputStream(uris[index])!!.use { it.readBytes() }.contentEquals(file.file.readBytes()))
            }
        } finally {
            model?.state?.value?.draft?.files?.forEach { it.file.delete() }
            uris.forEach { resolver.delete(it, null, null) }
        }
    }
}
