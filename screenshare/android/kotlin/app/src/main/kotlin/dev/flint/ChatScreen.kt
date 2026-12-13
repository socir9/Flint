package dev.flint

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.os.SystemClock
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.content.contentReceiver
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.maxLength
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.sp
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import java.io.File
import java.time.OffsetDateTime
import java.time.format.DateTimeFormatter
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
internal fun Avatar(person: Person, size: Int = 33, showPresence: Boolean = true) {
    val model = LocalFlintModel.current
    val pixels = with(LocalDensity.current) { size.dp.roundToPx() }
    val image by produceState<Bitmap?>(null, person.avatar, pixels) {
        value = null
        value = model.avatar(person.avatar, pixels, square = true)
    }
    val dot by animateColorAsState(when (person.presence) {
        "online" -> Color(0xff54b888)
        "away", "idle" -> Color(0xffe6ad58)
        "busy", "dnd" -> Color(0xffce6675)
        else -> Color(0xff697280)
    }, tween(120), label = "presence")
    Box(Modifier.size(size.dp)) {
        Box(Modifier.fillMaxSize().clip(CircleShape).background(MaterialTheme.colorScheme.secondaryContainer),
            contentAlignment = Alignment.Center) {
            val photo = image
            if (photo != null) Image(photo.asImageBitmap(), null, Modifier.fillMaxSize(),
                contentScale = ContentScale.Crop, filterQuality = FilterQuality.High)
            else Text(person.name.take(1).uppercase(), color = MaterialTheme.colorScheme.onSecondaryContainer,
                fontWeight = FontWeight.SemiBold, fontSize = (size * 0.45f).sp)
        }
        if (showPresence && person.presence.isNotEmpty())
            Box(Modifier.align(Alignment.BottomEnd).size(10.dp).background(dot, CircleShape)
                .border(1.dp, MaterialTheme.colorScheme.background, CircleShape)
                .semantics { contentDescription = person.presence.replaceFirstChar { it.uppercase() } })
    }
}

internal data class ChatPalette(
    val background: Color, val incoming: Color, val outgoing: Color,
    val field: Color, val line: Color, val foreground: Color, val muted: Color
)

@Composable
internal fun chatPalette(): ChatPalette =
    if (MaterialTheme.colorScheme.background.luminance() < 0.5f) ChatPalette(
        Color(0xff141416), Color(0xff252629), Color(0xff343538), Color(0xff1f2023),
        Color(0xff38393e), Color(0xffededf0), Color(0xff838b99)
    ) else ChatPalette(
        Color(0xfff5f6f8), Color(0xffe6e8ed), Color(0xffd9dde5), Color.White,
        Color(0xffd3d7df), Color(0xff202733), Color(0xff606c7d)
    )

@Composable
internal fun ChatScreen(state: FlintState, model: FlintModel) {
    val palette = chatPalette()
    val active = state.active

    Column(Modifier.fillMaxSize().background(palette.background)) {
        if (active == null) {
            Column(Modifier.weight(1f).fillMaxWidth().padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center) {
                val hasFriends = state.contacts.isNotEmpty() || state.conversations.isNotEmpty()
                Text(if (hasFriends) "Choose a friend from the drawer" else "No conversations yet", color = palette.muted)
                if (!hasFriends) TextButton({ model.page(Page.AddFriend) }) { Text("Add a friend") }
            }
        } else key(active.id) {
            ConversationView(state, model, palette, Modifier.weight(1f))
            if (state.peerTyping) {
                Text("${active.person.name} is typing…", color = palette.muted, fontSize = 13.sp,
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp))
            }
            Composer(state, model, palette)
        }
    }
}

private fun sameMessageGroup(first: ChatMessage, second: ChatMessage?) =
    second != null && first.author == second.author && first.time.take(16) == second.time.take(16)

private data class MessageHighlight(val id: String, val revision: Int)

private const val MESSAGE_HIGHLIGHT_MILLIS = 5000L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun HistoryPullBox(
    enabled: Boolean, refreshing: Boolean, loadEarlier: () -> Unit, modifier: Modifier = Modifier,
    content: @Composable BoxWithConstraintsScope.() -> Unit
) {
    val pull = rememberPullToRefreshState()
    BoxWithConstraints(modifier.pullToRefresh(refreshing, pull, enabled = enabled, onRefresh = loadEarlier)) {
        content()
        PullToRefreshDefaults.Indicator(pull, refreshing, Modifier.align(Alignment.TopCenter),
            containerColor = MaterialTheme.colorScheme.surface, color = MaterialTheme.colorScheme.primary)
    }
}

@Composable
private fun ConversationView(state: FlintState, model: FlintModel, palette: ChatPalette, modifier: Modifier) {
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val audio = remember(context, model, scope) { ChatAudioPlayer(context, scope, model::audioFile) }
    DisposableEffect(audio) { onDispose(audio::close) }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { audio.pause() }
    LaunchedEffect(state.page, state.call, state.media) {
        if (state.page != Page.Chats || state.call != null || state.media != null) audio.pause()
    }
    val reversed = remember(state.messages) { state.messages.asReversed() }
    val mostRecent = reversed.firstOrNull()
    val receipts = remember(reversed, state.user?.id, state.peerRead, state.delivered) {
        receiptMarkers(reversed, state.user?.id, state.peerRead?.position, state.delivered)
    }
    val showLatest by remember {
        derivedStateOf { list.firstVisibleItemIndex > 0 || list.firstVisibleItemScrollOffset > 64 }
    }
    var lastSeenNewest by rememberSaveable { mutableStateOf<String?>(null) }
    var highlight by remember { mutableStateOf<MessageHighlight?>(null) }
    var highlightRevision by remember { mutableIntStateOf(0) }
    LaunchedEffect(highlight) {
        if (highlight != null) {
            delay(MESSAGE_HIGHLIGHT_MILLIS)
            highlight = null
        }
    }
    LaunchedEffect(mostRecent?.id) {
        val message = mostRecent ?: return@LaunchedEffect
        val previous = lastSeenNewest
        if (previous == message.id) return@LaunchedEffect
        lastSeenNewest = message.id
        if (list.firstVisibleItemIndex <= 1 || previous != null && message.author == state.user?.id) list.scrollToItem(0)
    }
    LaunchedEffect(state.searchTarget, reversed) {
        if (state.searchTarget.isNotBlank()) {
            val position = reversed.indexOfFirst { it.id == state.searchTarget }
            if (position >= 0) {
                list.scrollToItem(position)
                highlight = MessageHighlight(state.searchTarget, ++highlightRevision)
                model.finishJump(state.searchTarget)
            }
        }
    }
    HistoryPullBox(state.older.isNotBlank(), state.loadingHistory && reversed.isNotEmpty(), model::older,
        modifier.fillMaxWidth()) {
        val bubbleWidth = minOf((maxWidth - 32.dp).coerceAtLeast(0.dp) * 0.86f, 520.dp)
        LazyColumn(state = list, reverseLayout = true, modifier = Modifier.fillMaxSize().testTag("chat-message-list"),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp)) {
            items(count = reversed.size, key = { reversed[it].id }, contentType = { "message" }) { index ->
                val message = reversed[index]
                val original = remember(state.messages, message.replyId) {
                    if (message.replyId.isNotBlank()) state.messages.firstOrNull { it.id == message.replyId } else null
                }
                val mine = message.author == state.user?.id
                MessageRow(message, mine,
                    groupedAbove = sameMessageGroup(message, reversed.getOrNull(index + 1)),
                    groupedBelow = sameMessageGroup(message, reversed.getOrNull(index - 1)),
                    selected = state.draft.quote?.id == message.id, highlighted = highlight?.id == message.id,
                    bubbleWidth, palette, model, audio, viewerId = state.user?.id, original = original,
                    receipt = receipts[message.id], peer = state.active?.person, readAt = state.peerRead?.at,
                    clearHighlight = { if (highlight?.id == message.id) highlight = null })
            }
            if (state.older.isNotBlank()) item(key = "older") {
                TextButton(model::older, Modifier.fillMaxWidth(), enabled = !state.loadingHistory) {
                    Text(if (state.loadingHistory) "Loading…" else "Load earlier messages")
                }
            }
        }
        if (reversed.isEmpty()) {
            if (state.loadingHistory) CircularProgressIndicator(Modifier.align(Alignment.Center))
            else if (state.historyError) Column(Modifier.align(Alignment.Center), horizontalAlignment = Alignment.CenterHorizontally) {
                Text("Could not load messages.", color = palette.muted, fontSize = 17.sp,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                TextButton(model::retryHistory) { Text("Retry") }
            }
            else Text("Say hello to ${state.active?.person?.name.orEmpty()}", Modifier.align(Alignment.Center),
                color = palette.muted, fontSize = 17.sp)
        }
        AnimatedVisibility(showLatest, Modifier.align(Alignment.BottomEnd).padding(end = 24.dp, bottom = 14.dp),
            enter = fadeIn(tween(100)), exit = fadeOut(tween(100))) {
            FlintAction({ scope.launch { list.animateScrollToItem(0) } },
                Modifier.size(36.dp).border(1.dp, palette.line, CircleShape), radius = 18,
                background = palette.background) {
                FlintIcon(R.drawable.flint_chevron, "Jump to latest", Modifier.size(20.dp), palette.muted)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MessageRow(
    message: ChatMessage, mine: Boolean,
    groupedAbove: Boolean, groupedBelow: Boolean, selected: Boolean, highlighted: Boolean,
    bubbleWidth: Dp, palette: ChatPalette, model: FlintModel, audio: ChatAudioPlayer, viewerId: String?, original: ChatMessage?,
    receipt: MessageReceipt?, peer: Person?, readAt: java.time.Instant?, clearHighlight: () -> Unit
) {
    val accent = MaterialTheme.colorScheme.primary
    if (message.deleted) {
        val tint by animateColorAsState(if (highlighted) accent else palette.muted, tween(120), label = "deleted message")
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 7.dp)
            .then(if (highlighted) Modifier.clickable(onClick = clearHighlight)
                .semantics { stateDescription = "Highlighted message" } else Modifier),
            horizontalArrangement = Arrangement.spacedBy(7.dp, if (mine) Alignment.End else Alignment.Start),
            verticalAlignment = Alignment.CenterVertically) {
            FlintIcon(R.drawable.flint_delete, modifier = Modifier.size(14.dp), tint = tint)
            Text("Message deleted", color = tint, fontSize = 14.sp, fontStyle = FontStyle.Italic)
        }
        return
    }
    val end = mine
    val largeEmoji = remember(message.body, message.attachments.isEmpty()) {
        message.attachments.isEmpty() && isEmojiOnly(message.body)
    }
    var options by remember { mutableStateOf(false) }
    var choosingReaction by remember { mutableStateOf(false) }
    var drag by remember { mutableFloatStateOf(0f) }
    val returned = remember { Animatable(0f) }
    val threshold = with(LocalDensity.current) { 30.dp.toPx() }
    val normal = when {
        selected -> if (mine) palette.outgoing.copy(alpha = 0.75f) else palette.outgoing
        mine -> palette.outgoing
        else -> palette.incoming
    }
    val motion = tween<Color>(if (highlighted) 150 else 120)
    val background by animateColorAsState(
        if (highlighted) lerp(normal, accent, 0.24f) else normal,
        motion, label = "message color")
    val outline by animateColorAsState(accent.copy(alpha = if (highlighted) 0.95f else 0f),
        motion, label = "jump highlight")
    val radius = 13.dp
    val shape = RoundedCornerShape(
        topStart = if (!end && groupedAbove) 1.dp else radius,
        topEnd = if (end && groupedAbove) 1.dp else radius,
        bottomEnd = if (end && groupedBelow) 1.dp else radius,
        bottomStart = if (!end && groupedBelow) 1.dp else radius
    )
    val time = remember(message.time) { timeLabel(message.time) }
    val mediaOnly = message.body.isBlank() && message.attachments.size == 1 &&
        (message.attachments.first().image || message.attachments.first().video) &&
        message.replyId.isBlank()
    Box(Modifier.fillMaxWidth().padding(bottom = if (groupedBelow) 2.dp else 16.dp),
        contentAlignment = if (end) Alignment.CenterEnd else Alignment.CenterStart) {
        val revealReply by remember { derivedStateOf { abs(drag) >= threshold } }
        if (revealReply) FlintIcon(R.drawable.flint_reply, modifier = Modifier.align(
            if (drag < 0f) Alignment.CenterEnd else Alignment.CenterStart).padding(5.dp).size(20.dp), tint = palette.muted)
        Column(
            Modifier.widthIn(max = bubbleWidth)
                .offset { IntOffset((drag + returned.value).roundToInt(), 0) }
                .draggable(rememberDraggableState { drag += it },
                    Orientation.Horizontal,
                    onDragStarted = { returned.snapTo(0f) },
                    onDragStopped = {
                        if (abs(drag) >= threshold) model.reply(message)
                        returned.snapTo(drag)
                        drag = 0f
                        returned.animateTo(0f, tween(145))
                    }),
            horizontalAlignment = if (end) Alignment.End else Alignment.Start
        ) {
            Column(Modifier.clip(shape).background(background)
                    .then(if (outline.alpha > 0) Modifier.border(2.dp, outline, shape) else Modifier)
                    .then(if (highlighted) Modifier.semantics { stateDescription = "Highlighted message" } else Modifier)
                    .combinedClickable(onClick = clearHighlight,
                        onLongClick = { choosingReaction = false; options = true },
                        onLongClickLabel = "Message options")
                    .padding(horizontal = if (mediaOnly) 0.dp else 12.dp, vertical = if (mediaOnly) 0.dp else 7.dp)
            ) {
                if (message.replyId.isNotBlank()) {
                    MessageQuote(message, original, model, palette) {
                        clearHighlight()
                        model.jump(message.replyId)
                    }
                }
                if (mediaOnly) {
                    Box {
                        InlineChatAttachment(message.attachments.first(), model, audio, bubbleWidth, palette, clearHighlight)
                        Text(time, Modifier.align(Alignment.BottomEnd).padding(4.dp)
                            .background(palette.field.copy(alpha = 0.9f), CircleShape).padding(horizontal = 6.dp, vertical = 2.dp),
                            fontSize = 12.sp, color = palette.muted)
                    }
                } else if (message.attachments.isEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                        verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(message.body,
                            fontSize = if (largeEmoji) 36.sp else 17.sp, lineHeight = if (largeEmoji) 42.sp else 22.sp,
                            letterSpacing = 0.sp, color = palette.foreground)
                        Text(if (message.edited) "edited  $time" else time, Modifier.align(Alignment.Bottom),
                            color = palette.muted, fontSize = 12.sp, lineHeight = 15.sp, letterSpacing = 0.sp)
                    }
                } else {
                    if (message.body.isNotBlank()) Text(message.body, Modifier.padding(bottom = 4.dp),
                        fontSize = 17.sp, lineHeight = 22.sp, color = palette.foreground)
                    message.attachments.forEach {
                        InlineChatAttachment(it, model, audio, (bubbleWidth - 24.dp).coerceAtLeast(1.dp), palette, clearHighlight)
                    }
                    Text(time, Modifier.align(Alignment.End), color = palette.muted, fontSize = 12.sp)
                }
            }
            val chooseReaction = { choosingReaction = true; options = true }
            if (message.reactions.isNotEmpty()) {
                Spacer(Modifier.height(2.dp))
                MessageReactionChips(message.reactions, viewerId, end, palette,
                    onReact = { model.react(message, it) }, onChooseReaction = chooseReaction)
            }
            if (receipt != null) {
                val readLabel = readAt?.atZone(java.time.ZoneId.systemDefault())
                    ?.format(DateTimeFormatter.ofPattern("dd MMM HH:mm"))?.let { "Read · $it" } ?: "Read"
                val status = when (receipt) {
                    MessageReceipt.Read -> "$readLabel · ${peer?.name.orEmpty()}"
                    MessageReceipt.Delivered -> "Message delivered"
                    MessageReceipt.Sent -> "Message sent"
                }
                Row(Modifier.padding(top = 5.dp, end = 5.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (receipt == MessageReceipt.Read) {
                        Text(readLabel, fontSize = 11.sp, color = palette.muted, modifier = Modifier.padding(end = 5.dp))
                    }
                    Box(Modifier.size(16.dp)
                        .semantics { contentDescription = status }, contentAlignment = Alignment.Center) {
                        if (receipt == MessageReceipt.Read && peer != null) {
                            Avatar(peer, size = 16, showPresence = false)
                        } else {
                            Box(Modifier.fillMaxSize().border(1.5.dp, palette.muted, CircleShape),
                                contentAlignment = Alignment.Center) {
                                if (receipt != MessageReceipt.Sent)
                                    FlintIcon(R.drawable.flint_check, modifier = Modifier.size(11.dp), tint = palette.muted)
                            }
                        }
                    }
                }
            }
            MessageActionMenu(
                expanded = options, choosingReaction = choosingReaction, dismiss = { options = false },
                mine = mine, pinned = message.pinned, palette = palette, onReply = { model.reply(message) },
                onChooseReaction = chooseReaction, onReact = { model.react(message, it) },
                onPin = { model.pin(message) }, onEdit = { model.edit(message) }, onDelete = { model.delete(message) }
            )
        }
    }
}

private fun List<Attachment>.replyMedia() = firstOrNull { it.image || it.video }

@Composable
private fun MessageQuote(
    message: ChatMessage, original: ChatMessage?, model: FlintModel, palette: ChatPalette, jump: () -> Unit
) {
    val media = if (original == null) {
        val revision by model.attachmentChanges.collectAsState()
        key(message.replyId, revision) {
            produceState<Attachment?>(null) { value = model.sharedAttachments(message.replyId)?.replyMedia() }.value
        }
    } else if (original.deleted) null else original.attachments.replyMedia()
    Row(Modifier.padding(bottom = 5.dp).clip(RoundedCornerShape(6.dp)).background(palette.field)
        .clickable(onClickLabel = "Jump to original message", onClick = jump)
        .padding(horizontal = 8.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
        if (media != null) ReplyThumbnail(media, model, palette)
        Text(message.quote.ifBlank { media?.let(::replyMediaLabel) ?: "Original message" },
            fontSize = 13.sp, color = palette.muted, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

private fun replyMediaLabel(media: Attachment) = if (media.video) "Video" else "Photo"

@Composable
private fun ReplyThumbnail(media: Attachment, model: FlintModel, palette: ChatPalette) {
    val size = 32.dp
    val pixels = with(LocalDensity.current) { size.roundToPx() }
    val bitmap by key(media, pixels) {
        produceState<Bitmap?>(null) { value = model.attachmentPreview(media, pixels) }
    }
    val label = "${replyMediaLabel(media)} reply preview"
    Box(Modifier.size(size).clip(RoundedCornerShape(5.dp)).background(palette.incoming)
        .semantics { contentDescription = label },
        contentAlignment = Alignment.Center) {
        val thumbnail = bitmap
        if (thumbnail != null) {
            Image(thumbnail.asImageBitmap(), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            if (media.video) {
                Box(Modifier.size(17.dp).background(Color.Black.copy(alpha = 0.62f), CircleShape),
                    contentAlignment = Alignment.Center) {
                    FlintIcon(R.drawable.flint_play, modifier = Modifier.size(11.dp), tint = Color.White)
                }
            }
        } else FlintIcon(if (media.video) R.drawable.flint_play else R.drawable.flint_picture,
            modifier = Modifier.size(16.dp), tint = palette.muted)
    }
}

@Composable
internal fun ChatVideoPreview(thumbnail: Bitmap?, name: String, maxWidth: Dp, palette: ChatPalette, play: () -> Unit) {
    // The decoded frame already includes Android's rotation transform.
    val frame = if (thumbnail != null) {
        val ratio = thumbnail.width.toFloat() / thumbnail.height
        Modifier.width(minOf(maxWidth, 384.dp * ratio)).aspectRatio(ratio)
    } else Modifier.width(maxWidth).height(144.dp)
    Box(frame.clip(RoundedCornerShape(8.dp)).background(palette.field)
        .clickable(onClickLabel = "Play video", onClick = play), contentAlignment = Alignment.Center) {
        if (thumbnail != null) Image(thumbnail.asImageBitmap(), "Preview of $name", Modifier.fillMaxSize(),
            contentScale = ContentScale.Fit, filterQuality = FilterQuality.High)
        Box(Modifier.size(42.dp).background(Color.Black.copy(alpha = 0.62f), CircleShape),
            contentAlignment = Alignment.Center) {
            FlintIcon(R.drawable.flint_play, "Play $name", Modifier.size(24.dp), Color.White)
        }
        if (thumbnail == null) Text(name, Modifier.align(Alignment.BottomStart).padding(10.dp),
            fontSize = 12.sp, color = palette.foreground, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun InlineChatAttachment(
    file: Attachment, model: FlintModel, audio: ChatAudioPlayer, maxWidth: Dp, palette: ChatPalette,
    onInteract: () -> Unit
) {
    if (file.audio) {
        InlineAudio(file, audio, palette, Modifier.width(minOf(252.dp, maxWidth)), onInteract) {
            AttachmentDownloadButton(file, model, palette.muted, onInteract, compact = true)
        }
        return
    }
    val pixels = with(LocalDensity.current) { maxOf(maxWidth, 280.dp).roundToPx() }
    val bitmap by key(file, pixels) {
        produceState<Bitmap?>(null) { value = model.attachmentPreview(file, pixels) }
    }
    val thumbnail = bitmap
    if (file.video) {
        ChatVideoPreview(thumbnail, file.name, maxWidth, palette) { onInteract(); model.open(file) }
    } else if (thumbnail != null) {
        val ratio = thumbnail.width.toFloat() / thumbnail.height.coerceAtLeast(1)
        val width = minOf(maxWidth, maxOf(112.dp, 280.dp * ratio))
        Image(thumbnail.asImageBitmap(), file.name, Modifier.width(width).height((width / ratio).coerceIn(56.dp, 280.dp))
            .clickable { onInteract(); model.open(file) }, contentScale = ContentScale.Fit, filterQuality = FilterQuality.High)
    } else if (file.image) {
        Box(Modifier.width(maxWidth).heightIn(min = 64.dp).aspectRatio(16f / 9f)
            .clip(RoundedCornerShape(8.dp)).background(palette.field)
            .clickable(onClickLabel = "Open photo") { onInteract(); model.open(file) }, contentAlignment = Alignment.Center) {
            FlintIcon(R.drawable.flint_picture, "Photo attachment", Modifier.size(26.dp), palette.muted)
        }
    } else {
        Row(Modifier.widthIn(max = maxWidth).heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(Modifier.weight(1f, fill = false).clip(RoundedCornerShape(8.dp)).clickable { onInteract(); model.open(file) }
                .padding(start = 9.dp, end = 5.dp, top = 10.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FlintIcon(if (file.playable) R.drawable.flint_play else R.drawable.flint_file,
                    modifier = Modifier.size(17.dp), tint = palette.muted)
                Text(if (file.voiceMessage) "Voice message" else file.name, Modifier.weight(1f, fill = false), color = palette.foreground, fontSize = 14.sp,
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            AttachmentDownloadButton(file, model, palette.muted, onInteract)
        }
    }
}

@Composable
private fun AttachmentDownloadButton(
    file: Attachment, model: FlintModel, tint: Color, onInteract: () -> Unit, compact: Boolean = false
) {
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(
        file.type.ifBlank { "application/octet-stream" }
    )) { uri -> if (uri != null) model.saveAttachment(file, uri) }
    FlintAction({ onInteract(); save.launch(file.name) }, Modifier.size(if (compact) 30.dp else 44.dp)) {
        FlintIcon(R.drawable.flint_download, "Download ${file.name}", Modifier.size(if (compact) 16.dp else 21.dp), tint)
    }
}

internal fun timeLabel(time: String): String = runCatching {
    OffsetDateTime.parse(time).atZoneSameInstant(java.time.ZoneId.systemDefault())
        .format(DateTimeFormatter.ofPattern("HH:mm"))
}.getOrDefault("")

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Composer(state: FlintState, model: FlintModel, palette: ChatPalette) {
    val colors = MaterialTheme.colorScheme
    val context = LocalContext.current
    val clipboard = androidx.compose.ui.platform.LocalClipboard.current
    val pasteScope = rememberCoroutineScope()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments(), model::stage)
    var attach by remember { mutableStateOf(false) }
    var recording by remember { mutableStateOf<CompletableDeferred<Boolean>?>(null) }
    var startedAt by remember { mutableLongStateOf(0L) }
    val canRecord = state.call == null && !state.sendingHere && !state.importingHere && state.draft.editing.isBlank()
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted && canRecord && state.page == Page.Chats) recording = CompletableDeferred()
        else if (!granted) model.microphonePermissionDenied()
    }
    LaunchedEffect(recording) {
        val request = recording ?: return@LaunchedEffect
        try {
            model.recordVoice(request) { startedAt = SystemClock.elapsedRealtime() }
        } finally {
            startedAt = 0L
            recording = null
        }
    }
    LaunchedEffect(state.page, state.call) {
        if (state.page != Page.Chats || state.call != null) recording?.complete(false)
    }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { recording?.complete(false) }
    Surface(color = palette.background) {
        Column(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 3.dp, bottom = 9.dp)) {
            val draft = state.draft
            val preview = draft.quote?.let { "Replying to " + (if (it.author == state.user?.id) state.user?.name else state.active?.person?.name) }
                ?: if (draft.editing.isNotBlank()) "Editing message" else null
            var lastPreview by remember { mutableStateOf("") }
            var lastQuote by remember { mutableStateOf<ChatMessage?>(null) }
            SideEffect { if (preview != null) { lastPreview = preview; lastQuote = draft.quote } }
            AnimatedVisibility(preview != null, enter = slideInVertically(tween(130)) { it / 2 } + fadeIn(tween(100)),
                exit = slideOutVertically(tween(105)) { it / 2 } + fadeOut(tween(95))) {
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp))
                    .background(MaterialTheme.colorScheme.surfaceVariant).padding(start = 12.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    val quote = if (preview != null) draft.quote else lastQuote
                    val media = quote?.attachments?.replyMedia()
                    if (media != null) {
                        ReplyThumbnail(media, model, palette)
                        Spacer(Modifier.width(8.dp))
                    }
                    Column(Modifier.weight(1f)) {
                        Text(preview ?: lastPreview, style = MaterialTheme.typography.labelLarge,
                            color = MaterialTheme.colorScheme.primary)
                        val excerpt = quote?.body.orEmpty().ifBlank { media?.let(::replyMediaLabel).orEmpty() }
                        if (excerpt.isNotBlank()) Text(excerpt, maxLines = 1, overflow = TextOverflow.Ellipsis,
                            style = MaterialTheme.typography.bodySmall)
                    }
                    IconButton({ if (draft.editing.isNotBlank()) model.cancelEdit() else model.reply(null) }) {
                        Icon(Icons.Default.Close, "Cancel reply or edit")
                    }
                }
            }
            AnimatedVisibility(draft.files.isNotEmpty() || state.importingHere) {
                LazyRow(horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                    if (state.importingHere) item { Text("Preparing files…", Modifier.padding(12.dp)) }
                    items(draft.files, key = { it.file.path }) { file ->
                        if (file.type.startsWith("image/")) DraftPhoto(file, state.sendingHere, palette) { model.remove(file) }
                        else if (file.recordedVoice)
                            DraftVoice(file, state.sendingHere, palette) { model.remove(file) }
                        else InputChip(true, { model.remove(file) }, enabled = !state.sendingHere,
                            label = { Text(file.name, maxLines = 1) }, trailingIcon = { Icon(Icons.Default.Close, "Remove attachment") },
                            modifier = Modifier.widthIn(max = 200.dp))
                    }
                }
            }
            val request = recording
            if (request != null) {
                RecordingBar(startedAt, palette, cancel = { request.complete(false) }, stop = { request.complete(true) })
            }
            val shape = RoundedCornerShape(22.dp)
            val canSend = !state.sendingHere && !state.importingHere && (draft.text.isNotBlank() || draft.files.isNotEmpty())
            if (request == null) Row(Modifier.fillMaxWidth().heightIn(min = 50.dp).padding(vertical = 3.dp),
                horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
                val canAttach = draft.editing.isBlank() && !state.sendingHere && !state.importingHere &&
                    draft.files.none(StagedFile::recordedVoice)
                Box {
                    FlintAction({ attach = true }, Modifier.size(48.dp), enabled = canAttach) {
                        Box(Modifier.size(32.dp).clip(CircleShape)
                            .background(colors.primary.copy(alpha = if (canAttach) 1f else 0.35f)),
                            contentAlignment = Alignment.Center) {
                            FlintIcon(R.drawable.flint_plus, "Attach files", Modifier.size(23.dp), colors.onPrimary)
                        }
                    }
                    AttachmentMenu(attach && canAttach, palette.field, palette.line, palette.foreground, palette.muted,
                        onDismiss = { attach = false }, paste = {
                            attach = false
                            pasteScope.launch {
                                val clip = try { clipboard.getClipEntry()?.clipData } catch (_: SecurityException) { null }
                                if (model.state.value.active?.id == state.active?.id) model.pasteImages(clip)
                            }
                        }, choose = { mimeTypes ->
                            attach = false
                            picker.launch(mimeTypes)
                        })
                }
                var focused by remember { mutableStateOf(false) }
                val fieldBorder by animateColorAsState(if (focused) colors.primary
                    else palette.line, tween(100), label = "composer focus")
                Row(Modifier.weight(1f).heightIn(min = 44.dp).background(palette.field, shape)
                    .border(1.dp, fieldBorder, shape).padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    val field = remember(state.active?.id, draft.editing) { TextFieldState(draft.text) }
                    LaunchedEffect(field) {
                        snapshotFlow { field.text.toString() }.collect { value ->
                            val current = model.state.value
                            if (current.active?.id == state.active?.id && current.draft.editing == draft.editing)
                                model.type(value)
                        }
                    }
                    LaunchedEffect(field, draft.text) {
                        if (field.text.toString() != draft.text) field.setTextAndPlaceCursorAtEnd(draft.text)
                    }
                    BasicTextField(field, Modifier.weight(1f).onFocusChanged { focused = it.hasFocus }
                        .contentReceiver { content ->
                            val clip = content.clipEntry.clipData
                            if (!clip.description.hasMimeType("image/*")) content
                            else {
                                if (canAttach) model.pasteImages(clip, content)
                                null
                            }
                        },
                        inputTransformation = InputTransformation.maxLength(4000),
                        lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = 6), textStyle = TextStyle(fontSize = 17.sp, lineHeight = 22.sp, color = palette.foreground),
                        cursorBrush = SolidColor(colors.primary), keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                        onKeyboardAction = { if (canSend) model.send() },
                        decorator = { input ->
                            Box {
                                if (draft.text.isEmpty()) Text("Message…",
                                    fontSize = 17.sp, color = palette.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                input()
                            }
                        })
                }
                if (canSend) {
                    FlintAction(model::send, Modifier.size(48.dp)) {
                        Box(Modifier.size(39.dp).clip(CircleShape).background(colors.primary), contentAlignment = Alignment.Center) {
                            FlintIcon(R.drawable.flint_send, if (draft.editing.isNotBlank()) "Save message" else "Send message",
                                Modifier.size(23.dp), colors.onPrimary)
                        }
                    }
                } else {
                    FlintAction({
                        if (ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED)
                            recording = CompletableDeferred()
                        else permission.launch(Manifest.permission.RECORD_AUDIO)
                    }, Modifier.size(48.dp), enabled = canRecord) {
                        FlintIcon(R.drawable.flint_microphone, "Record voice message", Modifier.size(24.dp),
                            if (canRecord) colors.primary else palette.muted)
                    }
                }
            }
        }
    }
}

@Composable
private fun RecordingBar(startedAt: Long, palette: ChatPalette, cancel: () -> Unit, stop: () -> Unit) {
    var seconds by remember(startedAt) { mutableIntStateOf(0) }
    LaunchedEffect(startedAt) {
        while (startedAt > 0) {
            seconds = ((SystemClock.elapsedRealtime() - startedAt) / 1000).toInt()
            delay(200)
        }
    }
    val error = MaterialTheme.colorScheme.error
    val elapsed = "${seconds / 60}:${(seconds % 60).toString().padStart(2, '0')}"
    Row(Modifier.fillMaxWidth().height(50.dp).background(palette.field, CircleShape).padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FlintAction(cancel, Modifier.size(40.dp), radius = 20) {
            FlintIcon(R.drawable.flint_close, "Discard recording", Modifier.size(21.dp), palette.muted)
        }
        Box(Modifier.size(7.dp).background(error, CircleShape))
        Text(if (startedAt > 0) "Recording $elapsed" else "Starting microphone…", Modifier.weight(1f),
            color = palette.foreground, fontSize = 14.sp, maxLines = 1)
        FlintAction(stop, Modifier.size(40.dp), enabled = startedAt > 0, radius = 20, background = error) {
            Box(Modifier.size(13.dp).background(MaterialTheme.colorScheme.onError, RoundedCornerShape(2.dp))
                .semantics { contentDescription = "Stop recording" })
        }
    }
}

@Composable
private fun DraftVoice(file: StagedFile, sending: Boolean, palette: ChatPalette, remove: () -> Unit) {
    Row(Modifier.width(268.dp).padding(vertical = 4.dp).clip(RoundedCornerShape(12.dp)).background(palette.field),
        verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { AudioViewer(file.file, compact = true) }
        FlintAction(remove, Modifier.size(40.dp), enabled = !sending) {
            FlintIcon(R.drawable.flint_close, "Remove voice message", Modifier.size(18.dp), palette.muted)
        }
    }
}

@Composable
private fun DraftPhoto(file: StagedFile, sending: Boolean, palette: ChatPalette, remove: () -> Unit) {
    val pixels = with(LocalDensity.current) { 96.dp.roundToPx() }
    val image by produceState<Bitmap?>(null, file.file, pixels) {
        value = withContext(Dispatchers.IO) { loadLocalPhoto(file.file, pixels) }
    }
    Box(Modifier.padding(vertical = 5.dp).size(96.dp, 72.dp)
        .clip(RoundedCornerShape(10.dp)).background(palette.field), contentAlignment = Alignment.Center) {
        val photo = image
        if (photo != null) Image(photo.asImageBitmap(), "Photo preview", Modifier.fillMaxSize(),
            contentScale = ContentScale.Crop, filterQuality = FilterQuality.High)
        else FlintIcon(R.drawable.flint_picture, "Photo attachment", Modifier.size(22.dp), palette.muted)
        FlintAction(remove, Modifier.align(Alignment.TopEnd).padding(3.dp).size(30.dp), enabled = !sending,
            radius = 15, background = Color.Black.copy(alpha = 0.62f)) {
            FlintIcon(R.drawable.flint_close, "Remove photo", Modifier.size(16.dp), Color.White)
        }
    }
}

@Composable
private fun ZoomablePhoto(bitmap: Bitmap, description: String) {
    val image = remember(bitmap) { bitmap.asImageBitmap() }
    BoxWithConstraints(Modifier.fillMaxSize().clipToBounds()) {
        val width = constraints.maxWidth.toFloat()
        val height = constraints.maxHeight.toFloat()
        val fit = minOf(width / bitmap.width, height / bitmap.height)
        var view by remember(bitmap, width, height) { mutableStateOf(PhotoTransform()) }
        fun transform(focus: Offset, pan: Offset, factor: Float) {
            view = view.update(width, height, bitmap.width * fit, bitmap.height * fit, focus, pan, factor)
        }
        Image(image, description, Modifier.fillMaxSize()
            .pointerInput(bitmap, width, height) {
                detectTapGestures(onDoubleTap = {
                    if (view.scale > 1f) view = PhotoTransform() else transform(it, Offset.Zero, 2.5f)
                })
            }
            .pointerInput(bitmap, width, height) {
                detectTransformGestures { focus, pan, zoom, _ -> transform(focus, pan, zoom) }
            }
            .graphicsLayer {
                scaleX = view.scale
                scaleY = view.scale
                translationX = view.offset.x
                translationY = view.offset.y
            }, filterQuality = FilterQuality.High)
    }
}

@Composable
internal fun MediaViewer(media: MediaFile, model: FlintModel) {
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(
        media.attachment.type.ifBlank { "application/octet-stream" })) { it?.let(model::saveMedia) }
    Dialog(model::closeMedia, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    IconButton(model::closeMedia) { Icon(Icons.Default.Close, "Close attachment") }
                    Text(if (media.attachment.voiceMessage) "Voice message" else media.attachment.name,
                        Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    TextButton({ save.launch(media.attachment.name) }) { Text("Save") }
                }
                BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                    when {
                        media.attachment.video -> VideoPlayback(media, model, Modifier.fillMaxSize())
                        media.attachment.image && media.file != null -> {
                            val edge = with(LocalDensity.current) { maxOf(maxWidth, maxHeight).roundToPx().coerceIn(1, 2560) }
                            val image by produceState<Bitmap?>(null, media.file, edge) {
                                value = withContext(Dispatchers.IO) {
                                    try { decodePhoto(media.file, edge) } catch (_: java.io.IOException) { null }
                                }
                            }
                            image?.let { ZoomablePhoto(it, media.attachment.name) }
                        }
                        media.attachment.audio && media.file != null -> AudioViewer(media.file)
                        else -> Text("Save this file to open it in another app.")
                    }
                }
            }
        }
    }
}

@Composable
private fun AudioViewer(file: File, compact: Boolean = false) {
    var player by remember { mutableStateOf<android.media.MediaPlayer?>(null) }
    var playing by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf(false) }
    var position by remember { mutableFloatStateOf(0f) }
    var scrubbing by remember { mutableStateOf(false) }
    LaunchedEffect(player, playing) {
        while (playing && player != null) {
            if (!scrubbing) position = player?.currentPosition?.toFloat() ?: 0f
            delay(100)
        }
    }
    DisposableEffect(file) {
        val audio = android.media.MediaPlayer()
        try {
            audio.setDataSource(file.path)
            audio.setOnPreparedListener { player = it }
            audio.setOnCompletionListener { playing = false; position = 0f }
            audio.setOnErrorListener { _, _, _ -> error = true; true }
            audio.prepareAsync()
        } catch (_: Exception) { error = true }
        onDispose { player = null; audio.release() }
    }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) {
        if (playing) player?.pause()
        playing = false
    }
    val toggle = {
        player?.let {
            if (playing) it.pause() else it.start()
            playing = !playing
        }
        Unit
    }
    if (error) Text("This audio could not be played.")
    else if (compact) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(toggle, enabled = player != null) { Text(if (playing) "Pause" else "Play") }
            Text("Voice message", fontSize = 14.sp)
        }
    }
    else Column(Modifier.widthIn(max = 440.dp).fillMaxWidth().padding(25.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Slider(position, { scrubbing = true; position = it }, enabled = player != null,
            valueRange = 0f..(player?.duration ?: 1).coerceAtLeast(1).toFloat(),
            onValueChangeFinished = { player?.seekTo(position.toInt()); scrubbing = false })
        Button(toggle, enabled = player != null) { Text(if (playing) "Pause" else "Play") }
    }
}
