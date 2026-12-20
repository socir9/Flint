package dev.flint

import android.app.Application
import android.graphics.Bitmap
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import java.io.File
import android.view.KeyEvent
import androidx.test.platform.app.InstrumentationRegistry
import androidx.compose.ui.geometry.Offset
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class FlintUiTest {
    @get:Rule val compose = createComposeRule()

    @Test
    fun credentialsReplaceTheirPlaceholders() {
        show(FlintState(restoring = false))
        val fields = compose.onAllNodes(hasSetTextAction(), useUnmergedTree = false)
        val username = fields[0]
        val password = fields[1]
        username.performTextInput("Sample")
        username.assertTextEquals("Sample")
        compose.onNodeWithText("Username").assertDoesNotExist()
        password.performTextInput("password-test")
        compose.onNodeWithContentDescription("Show password").performClick()
        password.assertTextEquals("password-test")
        compose.onNodeWithText("Password").assertDoesNotExist()
        compose.onNodeWithText("Sign up").performScrollTo().performClick()
        compose.onNodeWithText("Create an account").performScrollTo().assertIsDisplayed()
    }

    @Test
    fun longPressMediaOffersSharedDeleteWithoutOpeningViewer() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val photo = Attachment("p", "cat.webp", "application/octet-stream", 10, "")
        val video = Attachment("v", "clip.mp4", "video/mp4", 10, "")
        val messages = listOf(message("a", other.id, "").copy(attachments = listOf(photo)),
            message("b", other.id, "Caption").copy(attachments = listOf(video)))
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = messages))
        for (description in listOf("Photo attachment", "Play clip.mp4")) {
            compose.onNodeWithContentDescription(description).performTouchInput { longClick() }
            compose.onNodeWithText("Reply").assertIsDisplayed()
            compose.onNodeWithText("Edit").assertDoesNotExist()
            compose.onNodeWithText("Delete").assertIsDisplayed().performClick()
            compose.onNodeWithText("Delete for everyone?").assertIsDisplayed()
            compose.onNodeWithText("Cancel").performClick()
            compose.waitForIdle()
            assertEquals(null, model.state.value.media)
            assertEquals(messages, model.state.value.messages)
        }
    }

    @Test
    fun decodesWebpPreviewAndFullImageFromExtensionlessDownloads() {
        val file = File.createTempFile("photo", ".part", ApplicationProvider.getApplicationContext<Application>().cacheDir)
        try {
            val bitmap = Bitmap.createBitmap(64, 32, Bitmap.Config.ARGB_8888)
            @Suppress("DEPRECATION")
            file.outputStream().use { check(bitmap.compress(Bitmap.CompressFormat.WEBP, 90, it)) }
            assertEquals(16, decodePhoto(file, 32, requireWebp = true).height)
            assertEquals(64, decodePhoto(file, 512, requireWebp = true).width)
            file.outputStream().use { check(bitmap.compress(Bitmap.CompressFormat.PNG, 100, it)) }
            check(runCatching { decodePhoto(file, 32, requireWebp = true) }.exceptionOrNull() is java.io.IOException)
        } finally { file.delete() }
    }

    @Test
    fun swipesReplyToReceivedAndSentMessages() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val received = message("a", other.id, "Received message")
        val sent = message("b", me.id, "Sent message")
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = listOf(received, sent)))
        compose.onNodeWithContentDescription("Open navigation").assertIsDisplayed()
        compose.onNodeWithText("Lee").assertIsDisplayed()
        compose.onNodeWithContentDescription("Attach files").performClick()
        compose.onNodeWithText("Photo or video").assertIsDisplayed()
        compose.onNodeWithText("Other file").assertIsDisplayed()
        listOf("Conversations", "Search messages", "Shared media", "Pinned messages", "Open navigation").forEach {
            compose.onNodeWithText(it).assertIsNotDisplayed()
        }
        InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        compose.onNodeWithText("Photo or video").assertDoesNotExist()
        val root = compose.onRoot()
        root.performTouchInput {
            val start = Offset(135.dp.toPx(), 136.dp.toPx())
            down(start)
            moveTo(start + Offset(54.dp.toPx(), 0f), delayMillis = 120)
        }
        val drawer = compose.onNodeWithTag("navigation-drawer")
        val partialWidth = with(compose.density) { drawer.fetchSemanticsNode().boundsInRoot.width.toDp() }
        check(partialWidth in 40.dp..70.dp) { "Drawer should follow the held swipe, but exposed $partialWidth" }
        root.performTouchInput {
            moveBy(Offset(76.dp.toPx(), 0f), delayMillis = 120)
            up()
        }
        compose.onNodeWithText("Pinned messages").assertDoesNotExist()
        compose.onNodeWithText("Conversations").assertDoesNotExist()
        compose.onNodeWithText("Lee").performClick()
        compose.onNodeWithTag("navigation-drawer").assertDoesNotExist()
        compose.onNodeWithText(received.body).performTouchInput { longClick() }
        compose.onNodeWithText("Reply").assertIsDisplayed()
        compose.onNodeWithText("React").assertIsDisplayed()
        compose.onNodeWithText("Pin").assertIsDisplayed()
        compose.onNodeWithText("Edit").assertDoesNotExist()
        compose.onNodeWithText("Delete").assertIsDisplayed()
        compose.onNodeWithText("Reply").performClick()
        assertEquals(received.id, model.state.value.draft.quote?.id)
        compose.onNodeWithContentDescription("Cancel reply or edit").performClick()
        compose.onNodeWithText(sent.body).performTouchInput { longClick() }
        compose.onNodeWithText("Edit").assertIsDisplayed()
        compose.onNodeWithText("Delete").assertIsDisplayed()
        InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        compose.onNodeWithText("Delete").assertDoesNotExist()
        val receivedRow = compose.onNodeWithText(received.body)
        val before = receivedRow.fetchSemanticsNode().boundsInRoot.left
        receivedRow.performTouchInput {
            val start = center
            down(start)
            moveTo(start + Offset(115.dp.toPx(), 0f), delayMillis = 200)
        }
        val displacement = with(compose.density) { (receivedRow.fetchSemanticsNode().boundsInRoot.left - before).toDp() }
        check(displacement > 90.dp) { "Reply did not follow the full swipe: $displacement" }
        drawer.assertDoesNotExist()
        receivedRow.performTouchInput { up() }
        compose.waitForIdle()
        assertEquals(received.id, model.state.value.draft.quote?.id)
        compose.onNodeWithContentDescription("Cancel reply or edit").performClick()
        compose.onNodeWithText(sent.body).performTouchInput {
            val start = center
            swipe(start, start + Offset(-80.dp.toPx(), 0f), durationMillis = 200)
        }
        compose.waitForIdle()
        assertEquals(sent.id, model.state.value.draft.quote?.id)
    }

    @Test
    fun drawerOpensWithButtonAndSwipesOutsideChat() {
        val me = Person("me", "sam", "Sam", "", "")
        show(FlintState(restoring = false, user = me))
        compose.onNodeWithText("Share your screen").assertIsDisplayed()
        compose.onNodeWithText("Open chats").assertDoesNotExist()
        compose.onNodeWithText("Chats").assertIsNotDisplayed()
        compose.onNodeWithContentDescription("Open navigation").performClick()
        compose.onNodeWithText("Chats").assertIsDisplayed()
        compose.onNodeWithContentDescription("Close navigation").performClick()
        fun openDrawerFromPage() {
            compose.onRoot().performTouchInput {
                val start = Offset(128.dp.toPx(), 136.dp.toPx())
                swipe(start, start + Offset(112.dp.toPx(), 0f), durationMillis = 240)
            }
            compose.onNodeWithContentDescription("Close navigation").assertIsDisplayed()
            compose.onNodeWithText("Sam").assertIsDisplayed()
        }
        openDrawerFromPage()
        compose.onNodeWithText("Settings").performClick()
        compose.onNodeWithText("Appearance").assertIsDisplayed()
        openDrawerFromPage()
        compose.onNodeWithText("Updates").performClick()
        compose.onNodeWithText("Keep your app up to date.").assertIsDisplayed()
        openDrawerFromPage()
    }

    @Test
    fun mediaPreviewSizingAndVideoFrameAreDecoded() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val path = File.createTempFile("photo-preview", ".png", instrumentation.targetContext.cacheDir)
        try {
            val original = Bitmap.createBitmap(840, 620, Bitmap.Config.ARGB_8888)
            path.outputStream().use { original.compress(Bitmap.CompressFormat.PNG, 100, it) }
            original.recycle()
            val image = decodePhoto(path, 640)
            val avatar = decodePhoto(path, 192, square = true)
            assertEquals(640, image.width)
            assertEquals(192, avatar.width)
            assertEquals(192, avatar.height)
            image.recycle()
            avatar.recycle()
        } finally { path.delete() }

        val video = instrumentation.context.assets.open("preview-test.mp4").use { it.readBytes() }
        val thumbnail = checkNotNull(decodeVideoPreview(video.size.toLong(), 96) { start, count ->
            video.copyOfRange(start.toInt(), start.toInt() + count)
        })
        assertEquals(96, thumbnail.width)
        assertEquals(54, thumbnail.height)
        thumbnail.recycle()
    }

    @Test
    fun nativeVideoPlayerStartsFromTheRangeSource() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val bytes = instrumentation.context.assets.open("preview-test.mp4").use { it.readBytes() }
        val requests = java.util.concurrent.atomic.AtomicInteger()
        compose.setContent {
            VideoSurface(Modifier.fillMaxSize(), local = null, sourceFactory = {
                VideoRangeSource(bytes.size.toLong(), blockSize = 1024) { start, length ->
                    requests.incrementAndGet()
                    bytes.copyOfRange(start.toInt(), start.toInt() + length)
                }
            }, downloading = false, downloadError = false, onDownload = null)
        }
        compose.waitUntil(10000) {
            compose.onAllNodesWithTag("video-ready").fetchSemanticsNodes().isNotEmpty()
        }
        check(requests.get() > 0)
        compose.onNodeWithText("This video couldn’t stream.").assertDoesNotExist()
    }

    @Test
    fun chatShowsVideoAndSeparateFileDownloadControls() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val video = Attachment("video-test", "Sample clip.mp4", "video/mp4", 1, "")
        val file = Attachment("file-test", "Sample document.pdf", "application/pdf", 1, "")
        val mp3 = Attachment("mp3-test", "Test sound.mp3", "audio/mpeg", 1, "")
        val voice = Attachment("voice-test", LEGACY_VOICE_MESSAGE_NAME, "application/octet-stream", 1, "")
        show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = listOf(
                message("video", other.id, "").copy(attachments = listOf(video)),
                message("file", other.id, "").copy(attachments = listOf(file)),
                message("audio", other.id, "").copy(attachments = listOf(mp3, voice))
            )))
        compose.onNodeWithContentDescription("Play Sample clip.mp4").assertIsDisplayed()
        compose.onNodeWithContentDescription("Download Sample document.pdf").assertIsDisplayed()
        compose.onNodeWithContentDescription("Play Test sound.mp3").assertIsDisplayed()
        compose.onNodeWithContentDescription("Play Voice message").assertIsDisplayed()
        compose.onNodeWithContentDescription("Attach files").performClick()
        val menuItem = compose.onNodeWithText("Photo or video")
        menuItem.assertIsDisplayed()
        val width = with(compose.density) { menuItem.fetchSemanticsNode().boundsInRoot.width.toDp() }
        check(width >= 190.dp) { "Attachment option touch target is only $width wide" }
    }

    @Test
    fun draftPhotoShowsLocalThumbnailInsteadOfFilename() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val path = File.createTempFile("draft-photo", ".png", app.cacheDir)
        try {
            val bitmap = Bitmap.createBitmap(256, 200, Bitmap.Config.ARGB_8888)
            path.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
            val me = Person("me", "sam", "Sam", "", "")
            val other = Person("peer", "lee", "Lee", "", "")
            val thread = Conversation("thread", other)
            val photo = StagedFile(path, "example-photo.png", "image/png", "")
            show(FlintState(restoring = false, user = me, page = Page.Chats,
                conversations = listOf(thread), active = thread, draft = Draft(files = listOf(photo))))
            compose.waitUntil(4000) { compose.onAllNodesWithContentDescription("Photo preview").fetchSemanticsNodes().isNotEmpty() }
            compose.onNodeWithContentDescription("Photo preview").assertIsDisplayed()
            compose.onNodeWithText(photo.name).assertDoesNotExist()
            compose.onNodeWithContentDescription("Remove photo").performClick()
            compose.onNodeWithContentDescription("Photo preview").assertDoesNotExist()
        } finally { path.delete() }
    }

    @Test
    fun friendListAndChatToolsOpenFullPages() {
        val me = Person("me", "sam", "Sam", "", "")
        val lee = Person("lee", "lee", "Lee", "", "")
        val noa = Person("noa", "noa", "Noa", "", "")
        val thread = Conversation("thread", lee)
        val messages = (0..39).map { message("msg-$it", me.id, "History item $it") }
        val model = show(FlintState(restoring = false, user = me, conversations = listOf(thread),
            active = thread, contacts = listOf(lee, noa), messages = messages))
        compose.onNodeWithContentDescription("Open navigation").performClick()
        val drawer = compose.onNodeWithTag("navigation-drawer")
        drawer.assertIsDisplayed()
        compose.onNodeWithText("Lee").assertIsDisplayed()
        val secondFriend = compose.onNodeWithText("Noa").assertIsDisplayed()
        val addFriend = compose.onNodeWithText("Add friend").assertIsDisplayed()
        check(addFriend.fetchSemanticsNode().boundsInRoot.top > secondFriend.fetchSemanticsNode().boundsInRoot.bottom)
        compose.onNodeWithText("Conversations").assertDoesNotExist()
        compose.onNodeWithText("Search messages").assertDoesNotExist()
        compose.onNodeWithText("Shared media").assertDoesNotExist()
        addFriend.performClick()
        assertEquals(Page.AddFriend, model.state.value.page)
        compose.onNodeWithText("Search by username").assertIsDisplayed()
        compose.onNode(isDialog()).assertDoesNotExist()

        compose.onNodeWithContentDescription("Back to chats").performClick()
        assertEquals(Page.Chats, model.state.value.page)
        compose.onNodeWithTag("chat-message-list").performScrollToIndex(30)
        compose.onNodeWithText("History item 9").assertIsDisplayed()
        compose.onNodeWithContentDescription("Search messages").performClick()
        assertEquals(Page.SearchMessages, model.state.value.page)
        compose.onNodeWithText("Search in this chat").assertIsDisplayed()
        compose.onNode(isDialog()).assertDoesNotExist()

        InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        compose.onNodeWithContentDescription("Shared media").performClick()
        assertEquals(Page.SharedMedia, model.state.value.page)
        compose.onNodeWithText("Lee").assertIsDisplayed()
        compose.onNode(isDialog()).assertDoesNotExist()
        compose.onNodeWithContentDescription("Back to chats").performClick()
        assertEquals(thread.id, model.state.value.active?.id)
        compose.onNodeWithText("History item 9").assertIsDisplayed()
    }

    @Test
    fun jumpingFromSearchHighlightsAnOlderMessageTemporarily() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val history = (0..39).map { message("msg-$it", other.id, "History item $it") }
        val target = history[5]
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = history))
        compose.onNodeWithText(target.body).assertIsNotDisplayed()
        compose.onNodeWithContentDescription("Search messages").performClick()
        compose.onNodeWithText("Search in this chat").assertIsDisplayed()

        compose.runOnIdle {
            model.page(Page.Chats)
            model.jump(target.id)
        }
        val highlighted = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, "Highlighted message")
        val targetBubble = compose.onNode(hasText(target.body) and highlighted)
        targetBubble.assertIsDisplayed()
        compose.onAllNodes(highlighted).assertCountEquals(1)
        compose.mainClock.autoAdvance = false
        compose.mainClock.advanceTimeBy(3800)
        targetBubble.assertIsDisplayed()
        compose.mainClock.advanceTimeBy(1600)
        compose.onAllNodes(highlighted).assertCountEquals(0)
        compose.onNodeWithText(target.body).assertIsDisplayed()
        compose.mainClock.autoAdvance = true
        compose.runOnIdle { model.jump(target.id) }
        targetBubble.assertIsDisplayed().performTouchInput { click() }
        compose.onAllNodes(highlighted).assertCountEquals(0)
    }

    @Test
    fun reactionChipsGroupCountsAndOpenTheChooser() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val received = message("a", other.id, "React to this").copy(reactions = listOf(
            MessageReaction("👎", me.id), MessageReaction("👎", other.id), MessageReaction("🔥", other.id)
        ))
        show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = listOf(received)))
        val bubble = compose.onNodeWithText(received.body)
        val own = compose.onNodeWithContentDescription("👎, 2 reactions").assertIsDisplayed().assertIsSelected()
        compose.onNodeWithContentDescription("🔥, 1 reaction").assertIsDisplayed().assertIsNotSelected()
        check(own.fetchSemanticsNode().boundsInRoot.top >= bubble.fetchSemanticsNode().boundsInRoot.bottom)
        compose.onNodeWithContentDescription("Add reaction").performClick()
        compose.onNodeWithContentDescription("React 👎").assertIsDisplayed()
        InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        bubble.performTouchInput { longClick() }
        compose.onNodeWithText("React").performClick()
        compose.onNodeWithContentDescription("React ❤️").assertIsDisplayed()
    }

    @Test
    fun photoAndVideoRepliesShowCompactPreviewsInDraftsAndHistory() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        assertEquals("Flint", context.applicationInfo.loadLabel(context.packageManager).toString())
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val photo = message("photo", other.id, "").copy(
            attachments = listOf(Attachment("photo-file", "Photo.jpg", "image/jpeg", 0, "")))
        val video = message("video", other.id, "").copy(
            attachments = listOf(Attachment("video-file", "Video.mp4", "video/mp4", 0, "")))
        val photoReply = message("photo-reply", me.id, "Photo caption reply").copy(replyId = photo.id)
        val videoReply = message("video-reply", me.id, "Video caption reply").copy(replyId = video.id)
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = listOf(photo, video, photoReply, videoReply)))

        fun preview(kind: String) = compose.onAllNodesWithContentDescription("$kind reply preview", useUnmergedTree = true)
        val photoQuote = preview("Photo").filter(hasAnyAncestor(hasClickAction()))
        photoQuote.assertCountEquals(1)
        photoQuote[0].assertIsDisplayed().assertWidthIsEqualTo(32.dp)
        preview("Video").assertCountEquals(1)
        preview("Video")[0].assertIsDisplayed().assertWidthIsEqualTo(32.dp)

        compose.runOnIdle { model.reply(photo) }
        compose.onNodeWithText("Replying to Lee").assertIsDisplayed()
        preview("Photo").assertCountEquals(2)
        compose.runOnIdle { model.reply(video) }
        preview("Photo").assertCountEquals(1)
        preview("Video").assertCountEquals(2)
        compose.onNodeWithContentDescription("Cancel reply or edit").performClick()
        preview("Video").assertCountEquals(1)
    }

    @Test
    fun recordsAPlayableVoiceDraftAndDiscardsItWithoutSending() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread))
        compose.onNodeWithContentDescription("Choose an emoji").assertDoesNotExist()
        val microphone = compose.onNodeWithContentDescription("Record voice message")
        microphone.performClick()
        compose.waitUntil(8000) {
            compose.onAllNodesWithText("Recording", substring = true).fetchSemanticsNodes().isNotEmpty()
        }
        compose.waitUntil(5000) {
            compose.onAllNodesWithText("Recording 0:01").fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithContentDescription("Stop recording").performClick()
        compose.waitUntil(8000) { model.state.value.draft.files.isNotEmpty() }
        val voice = model.state.value.draft.files.single()
        assertEquals(VOICE_MESSAGE_NAME, voice.name)
        assertEquals("audio/wav", voice.type)
        check(voice.recordedVoice)
        val extractor = MediaExtractor()
        try {
            extractor.setDataSource(voice.file.path)
            assertEquals("audio/raw", extractor.getTrackFormat(0).getString(MediaFormat.KEY_MIME))
            check(extractor.getTrackFormat(0).getLong(MediaFormat.KEY_DURATION) > 0)
        } finally { extractor.release() }
        compose.onNodeWithText("Voice message").assertIsDisplayed()
        compose.onNodeWithContentDescription("Send message").assertIsDisplayed()
        compose.onNodeWithContentDescription("Remove voice message").performClick()
        microphone.assertIsDisplayed()
        check(!voice.file.exists())
        microphone.performClick()
        compose.onNodeWithContentDescription("Discard recording").performClick()
        compose.waitUntil(8000) {
            compose.onAllNodesWithContentDescription("Record voice message").fetchSemanticsNodes().isNotEmpty()
        }
        microphone.assertIsDisplayed()
        check(model.state.value.draft.files.isEmpty())
    }

    @Test
    fun composerStaysEditableWhileSendingWrapsAndLosesFocusOnlyWhenOpeningDrawer() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val removed = message("a", other.id, "Deleted body").copy(deleted = true)
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            active = thread, messages = listOf(removed), sending = setOf(thread.id)))
        compose.onNodeWithText("Message deleted").assertIsDisplayed()
        compose.onNodeWithText("Deleted body").assertDoesNotExist()
        val composer = compose.onNode(hasSetTextAction()).performClick().assertIsFocused()
        val initialHeight = composer.fetchSemanticsNode().boundsInRoot.height
        val text = "A longer message that wraps onto several lines on a phone. ".repeat(5)
        composer.performTextInput(text)
        composer.assertIsFocused()
        check(composer.fetchSemanticsNode().boundsInRoot.height > initialHeight)
        assertEquals(text, model.state.value.draft.text)
        compose.onRoot().performTouchInput {
            val start = Offset(24.dp.toPx(), 99.dp.toPx())
            swipe(start, start + Offset(155.dp.toPx(), 0f), durationMillis = 200)
        }
        compose.onNodeWithContentDescription("Close navigation").assertIsDisplayed()
        composer.assertIsNotFocused()
        compose.onNodeWithContentDescription("Close navigation").performClick()
        composer.assertTextContains(text)
    }

    @Test
    fun settingsOfferSystemLightAndDarkWithoutChatLayoutOptions() {
        val me = Person("me", "sam", "Sam", "", "")
        val model = show(FlintState(restoring = false, user = me, page = Page.Settings))
        compose.onNodeWithText("System").assertIsDisplayed().assertIsSelected()
        compose.onNodeWithText("Light").performClick().assertIsSelected()
        assertEquals(ThemeMode.Light, model.state.value.theme)
        compose.onNodeWithText("Dark").performClick().assertIsSelected()
        compose.onNodeWithText("System").performClick().assertIsSelected()
        assertEquals(ThemeMode.System, model.state.value.theme)
        compose.onNodeWithText("Message alignment").assertDoesNotExist()
        compose.onNodeWithText("Borderless messages").assertDoesNotExist()
    }

    @Test
    fun sharedMediaHasOneSquarePerAttachmentAndNewestDayFirst() {
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val old = SearchHit("old", "", "2026-01-08T12:00:00Z", listOf("old.jpg"))
        val newest = SearchHit("new", "", "2026-01-09T12:00:00Z", listOf("new.jpg"), attachmentCount = 2)
        val state = FlintState(restoring = false, page = Page.SharedMedia, active = thread, search = listOf(old, newest),
            messages = listOf(
                message(old.id, other.id, "").copy(attachments = listOf(Attachment("o", "old.jpg", "image/jpeg", 0, ""))),
                message(newest.id, other.id, "").copy(attachments = listOf(
                    Attachment("n", "new.jpg", "image/jpeg", 0, ""), Attachment("v", "new.mp4", "video/mp4", 0, "")))
            ))
        val model = FlintModel(ApplicationProvider.getApplicationContext<Application>(), state)
        compose.setContent { CompositionLocalProvider(LocalFlintModel provides model) { SharedMediaGrid(state, model) } }
        val tiles = compose.onAllNodesWithTag("shared-media-tile").assertCountEquals(3)
        tiles.fetchSemanticsNodes().forEach { tile ->
            val bounds = tile.boundsInRoot
            check(kotlin.math.abs(bounds.width - bounds.height) <= 1f)
        }
        val newPhoto = compose.onNodeWithText("new.jpg").fetchSemanticsNode().boundsInRoot
        val oldPhoto = compose.onNodeWithText("old.jpg").fetchSemanticsNode().boundsInRoot
        check(newPhoto.top < oldPhoto.top)
        compose.onNodeWithText("new.mp4").assertIsDisplayed()
    }

    @Test
    fun audioCardPlaysPausesAndSeeksWithoutLeavingChat() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context = instrumentation.targetContext
        val source = File.createTempFile("player-test", ".mp3", context.cacheDir)
        instrumentation.context.assets.open("audio-player-test.mp3").use { input ->
            source.outputStream().use { input.copyTo(it) }
        }
        try {
            val file = Attachment("audio", "Clip.mp3", "audio/mpeg", source.length(), "")
            compose.setContent {
                val scope = rememberCoroutineScope()
                val player = remember { ChatAudioPlayer(context, scope) { source } }
                DisposableEffect(player) { onDispose(player::close) }
                MaterialTheme {
                    InlineAudio(file, player, chatPalette(), Modifier.width(250.dp), onInteract = {}) {}
                }
            }
            val play = compose.onNodeWithContentDescription("Play Clip.mp3").performClick()
            compose.waitUntil(8000) {
                compose.onAllNodesWithContentDescription("Pause Clip.mp3").fetchSemanticsNodes().isNotEmpty()
            }
            compose.onNodeWithContentDescription("Pause Clip.mp3").performClick()
            play.assertIsDisplayed()
            compose.onNodeWithContentDescription("Playback position").performSemanticsAction(SemanticsActions.SetProgress) {
                check(it(0.7f))
            }
            compose.onNodeWithText("0:03").assertIsDisplayed()
            compose.onNode(isDialog()).assertDoesNotExist()
        } finally { source.delete() }
    }

    @Test
    fun pullDownLoadsHistoryOnlyAtTheOldestEdge() {
        var loads = 0
        val refreshing = mutableStateOf(false)
        compose.setContent {
            HistoryPullBox(enabled = true, refreshing = refreshing.value,
                loadEarlier = { loads++; refreshing.value = true }, modifier = Modifier.fillMaxSize()) {
                LazyColumn(Modifier.fillMaxSize().testTag("pull-history-list"), reverseLayout = true) {
                    items(40) { Text("History message $it", Modifier.height(48.dp)) }
                }
            }
        }
        val list = compose.onNodeWithTag("pull-history-list")
        list.performTouchInput { swipeDown(startY = 120.dp.toPx(), endY = 410.dp.toPx()) }
        compose.runOnIdle { assertEquals(0, loads) }
        list.performScrollToIndex(39)
        list.performTouchInput { swipeDown(startY = 120.dp.toPx(), endY = 410.dp.toPx()) }
        compose.runOnIdle { assertEquals(1, loads) }
        list.performTouchInput { swipeDown(startY = 120.dp.toPx(), endY = 410.dp.toPx()) }
        compose.runOnIdle { assertEquals(1, loads) }
    }


    @Test
    fun signingOutClearsAnInFlightComposerState() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread, messages = listOf(message("a", other.id, "Hello")),
            sending = setOf(thread.id), importing = setOf(thread.id), draft = Draft(text = "half typed")))
        compose.runOnIdle { model.signOut() }
        compose.waitForIdle()
        check(model.state.value.sending.isEmpty()) { "sending survived sign out" }
        check(model.state.value.importing.isEmpty()) { "importing survived sign out" }
        check(model.state.value.user == null) { "user survived sign out" }
    }

    @Test
    fun failedHistoryShowsAnErrorWithRetryInsteadOfTheGreeting() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        show(FlintState(restoring = false, user = me, page = Page.Chats, conversations = listOf(thread),
            active = thread, messages = emptyList(), historyError = true))
        compose.onNodeWithText("Could not load messages.").assertIsDisplayed()
        compose.onNodeWithText("Retry").assertIsDisplayed()
        compose.onNodeWithText("Say hello to Lee").assertDoesNotExist()
    }

    @Test
    fun presenceIsExposedToAccessibility() {
        val me = Person("me", "sam", "Sam", "", "")
        val friend = Person("peer", "lee", "Lee", "online", "")
        show(FlintState(restoring = false, user = me, contacts = listOf(friend)))
        compose.onNodeWithContentDescription("Open navigation").performClick()
        compose.onAllNodesWithContentDescription("Online").assertCountEquals(1)
    }

    @Test
    fun sendingInAnotherConversationKeepsThisComposerUsable() {
        val me = Person("me", "sam", "Sam", "", "")
        val first = Conversation("first", Person("ann", "ann", "Ann", "", ""))
        val second = Conversation("second", Person("bob", "bob", "Bob", "", ""))
        val model = show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(first, second), active = second, sending = setOf(first.id)))
        compose.onNode(hasSetTextAction()).performTextInput("hello")
        check(model.state.value.draft.text == "hello") { "composer rejected text while another chat was sending" }
    }

    @Test
    fun importingInAnotherConversationKeepsThisComposerUsable() {
        val me = Person("me", "sam", "Sam", "", "")
        val first = Conversation("first", Person("ann", "ann", "Ann", "", ""))
        val second = Conversation("second", Person("bob", "bob", "Bob", "", ""))
        show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(first, second), active = second, importing = setOf(first.id)))
        compose.onNodeWithContentDescription("Attach files").assertIsEnabled()
    }

    @Test
    fun returningToAConversationKeepsItsOwnImportLocked() {
        val application = ApplicationProvider.getApplicationContext<Application>()
        val first = Conversation("first", Person("ann", "ann", "Ann", "", ""))
        val second = Conversation("second", Person("bob", "bob", "Bob", "", ""))
        val model = show(FlintState(restoring = false, page = Page.Chats,
            conversations = listOf(first, second), active = first))
        val input = File.createTempFile("import-fixture-", ".txt", application.cacheDir)
        input.writeText("Attachment fixture")
        val uri = Uri.fromFile(input)
        try {
            compose.runOnIdle {
                // Each copy runs on the IO dispatcher. Its continuation cannot finish
                // while this callback is still switching chats on the main thread.
                model.stage(listOf(uri))
                check(model.state.value.importingHere) { "A did not start importing" }
                model.select(second)
                check(!model.state.value.importingHere) { "A blocked B from importing" }
                model.stage(listOf(uri))
                check(model.state.value.importingHere) { "B did not start importing" }
                model.select(first)
                check(model.state.value.importingHere) { "B released A's active import lock" }
                model.stage(List(10) { uri })
            }
            compose.waitUntil(5_000) { model.state.value.importing.isEmpty() }
            assertEquals(1, model.state.value.draft.files.size)
        } finally {
            compose.waitUntil(5_000) { model.state.value.importing.isEmpty() }
            model.state.value.draft.files.forEach { it.file.delete() }
            input.delete()
        }
    }

    @Test
    fun aRingingCallInTheBackgroundPostsAndClearsItsNotification() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val invite = CallInvite("call-1", thread.id, other.id, "ringing")
        val model = show(FlintState(restoring = false, user = me, conversations = listOf(thread), incoming = invite))
        val manager = ApplicationProvider.getApplicationContext<Application>()
            .getSystemService(android.app.NotificationManager::class.java)
        compose.runOnIdle { model.setForeground(false) }
        compose.waitForIdle()
        check(manager.activeNotifications.any { it.id == IncomingCallNotifier.ID }) { "no incoming-call notification" }
        compose.runOnIdle { model.setForeground(true) }
        compose.waitForIdle()
        check(manager.activeNotifications.none { it.id == IncomingCallNotifier.ID }) { "notification survived foreground" }
    }

    @Test
    fun composerControlsStayCenteredWithAccessibleTouchTargets() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        show(FlintState(restoring = false, user = me, page = Page.Chats,
            conversations = listOf(thread), active = thread))
        val attach = compose.onNodeWithContentDescription("Attach files")
            .assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        val microphone = compose.onNodeWithContentDescription("Record voice message")
            .assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        val input = compose.onNode(hasSetTextAction())
        val tolerance = with(compose.density) { 1.dp.toPx() }
        fun centerY(node: SemanticsNodeInteraction) = node.fetchSemanticsNode().boundsInRoot.center.y

        assertEquals(centerY(input), centerY(attach), tolerance)
        assertEquals(centerY(input), centerY(microphone), tolerance)

        input.performTextReplacement("One\nTwo\nThree")
        val send = compose.onNodeWithContentDescription("Send message")
        assertEquals(centerY(input), centerY(attach), tolerance)
        assertEquals(centerY(input), centerY(send), tolerance)
    }

    @Test
    fun screenSharingDisplaysOnly60Fps() {
        val me = Person("me", "sam", "Sam", "", "")
        show(FlintState(restoring = false, user = me, page = Page.Settings))

        compose.onNodeWithText("60 FPS").performScrollTo().assertIsDisplayed()
        for (rate in listOf(15, 24, 30, 120)) {
            compose.onNodeWithText("$rate FPS").assertDoesNotExist()
        }
    }

    @Test
    fun orphanedImportFilesAreClearedOnStart() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val directory = File(app.cacheDir, "imports").apply { mkdirs() }
        val orphan = File(directory, "orphan.bin").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        show(FlintState(restoring = false))
        check(!orphan.exists()) { "orphan import survived model start" }
    }

    @Test
    fun backKeepsAConnectedCallInsteadOfFinishingTheActivity() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        show(FlintState(restoring = false, user = me, call = CallInvite("call", thread.id, other.id, "accepted"),
            connected = true, callStatus = "Connected", conversations = listOf(thread)))
        compose.onNodeWithText("Connected").assertIsDisplayed()
        InstrumentationRegistry.getInstrumentation().sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        compose.waitForIdle()
        compose.onNodeWithText("Connected").assertIsDisplayed()
    }

    @Test
    fun fullscreenHidesTheToolbarUntilItIsLeft() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        show(FlintState(restoring = false, user = me, call = CallInvite("call", thread.id, other.id, "accepted"),
            connected = true, callStatus = "Connected", conversations = listOf(thread)))
        compose.onNodeWithContentDescription("Open navigation").assertIsDisplayed()
        compose.onNodeWithContentDescription("Fullscreen").performClick()
        compose.onNodeWithContentDescription("Open navigation").assertDoesNotExist()
        compose.onNodeWithContentDescription("Exit fullscreen").performClick()
        compose.onNodeWithContentDescription("Open navigation").assertIsDisplayed()
    }

    @Test
    fun anExpiredInvitationClosesItsDialog() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        val expires = java.time.Instant.now().plusSeconds(5).toString()
        val model = show(FlintState(restoring = false, user = me, conversations = listOf(thread),
            incoming = CallInvite("call", thread.id, other.id, "ringing", expires)))
        compose.onNodeWithText("Voice or video call").assertIsDisplayed()
        compose.runOnIdle { model.expireInvitation("call") }
        compose.onNodeWithText("Voice or video call").assertDoesNotExist()
    }

    private fun show(state: FlintState): FlintModel {
        val model = FlintModel(ApplicationProvider.getApplicationContext<Application>(), state)
        compose.setContent { FlintApp(model) {} }
        return model
    }

    private fun message(id: String, author: String, body: String) = ChatMessage(
        id, author, body, "2026-01-01T10:00:00Z", false, "", "", emptyList(), emptyList(), false
    )
    @Test
    fun anActiveCameraOffersASwitchControl() {
        val me = Person("me", "sam", "Sam", "", "")
        val other = Person("peer", "lee", "Lee", "", "")
        val thread = Conversation("thread", other)
        show(FlintState(restoring = false, user = me, call = CallInvite("call", thread.id, other.id, "accepted"),
            connected = true, callStatus = "Connected", camera = true, conversations = listOf(thread)))
        compose.onNodeWithContentDescription("Switch camera").assertIsDisplayed().performClick()
    }
}
