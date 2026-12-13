package dev.flint

import android.graphics.Bitmap
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlinx.coroutines.launch

internal fun searchDays(hits: List<SearchHit>, zone: ZoneId = ZoneId.systemDefault()): Map<LocalDate?, List<SearchHit>> =
    hits.map { hit -> hit to runCatching { OffsetDateTime.parse(hit.time).toInstant() }.getOrNull() }
        .sortedByDescending { it.second }
        .groupBy({ it.second?.atZone(zone)?.toLocalDate() }, { it.first })

@Composable
private fun DateHeading(date: LocalDate?) {
    val label = date?.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM)) ?: "Date unavailable"
    Text(label, Modifier.padding(top = 8.dp, bottom = 2.dp), color = MaterialTheme.colorScheme.onSurfaceVariant,
        fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
}

@Composable
internal fun AddFriendScreen(state: FlintState, model: FlintModel) {
    var query by rememberSaveable { mutableStateOf("") }
    val friends = remember(state.contacts) { state.contacts.map(Person::id).toSet() }
    val colors = MaterialTheme.colorScheme
    LaunchedEffect(query) { model.findPeople(query) }
    LaunchedEffect(Unit) { model.refreshFriends(report = false) }

    Column(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(9.dp)) {
            ChatSearchField(query, { query = it.take(64) }, "Search by username")
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (query.isBlank() && state.requests.isNotEmpty()) {
                item {
                    Text("Incoming requests", Modifier.padding(vertical = 5.dp), color = colors.onSurfaceVariant,
                        fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                }
                items(state.requests, key = { "request/${it.id}" }) { request ->
                    PersonCard(request.sender) {
                        FlintAction({ model.respondToFriend(request, true) }, Modifier.size(40.dp),
                            background = colors.primary.copy(alpha = 0.18f)) {
                            FlintIcon(R.drawable.flint_check, "Accept request from ${request.sender.name}",
                                Modifier.size(18.dp), colors.primary)
                        }
                        FlintAction({ model.respondToFriend(request, false) }, Modifier.size(40.dp)) {
                            FlintIcon(R.drawable.flint_close, "Decline request from ${request.sender.name}",
                                Modifier.size(18.dp), colors.onSurfaceVariant)
                        }
                    }
                }
            } else if (state.findingPeople) item { PageLoading() }
            else if (state.friends.isEmpty()) item {
                PageEmpty(R.drawable.flint_user, when {
                    query.isBlank() -> "Search for a friend by their Flint username."
                    query.trim().length < 2 -> "Enter at least two characters."
                    else -> "No people found for “${query.trim()}”."
                })
            }
            items(state.friends, key = Person::id) { person ->
                PersonCard(person) {
                    when {
                        person.id in friends -> Text("Friends", color = colors.onSurfaceVariant, fontSize = 13.sp)
                        person.id in state.pendingFriends -> Text("Requested", color = colors.onSurfaceVariant, fontSize = 13.sp)
                        person.id in state.addingFriends -> CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                        else -> FlintAction({ model.addFriend(person) }, Modifier.sizeIn(minWidth = 62.dp).height(36.dp),
                            background = colors.primary.copy(alpha = 0.2f)) {
                            Text("Add", color = colors.primary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PersonCard(person: Person, actions: @Composable RowScope.() -> Unit) {
    val colors = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(12.dp)
    Row(Modifier.fillMaxWidth().heightIn(min = 70.dp).background(colors.surface, shape)
        .border(1.dp, colors.outlineVariant, shape).padding(horizontal = 12.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Avatar(person, 40)
        Column(Modifier.weight(1f)) {
            Text(person.name, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text("@${person.username}", color = colors.onSurfaceVariant, fontSize = 12.sp,
                maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        actions()
    }
}

@Composable
internal fun MessageSearchScreen(state: FlintState, model: FlintModel) {
    var query by rememberSaveable(state.active?.id) { mutableStateOf("") }
    val colors = MaterialTheme.colorScheme
    val days = remember(state.search) { searchDays(state.search) }
    LaunchedEffect(query, state.active?.id) { model.search(query, media = false) }

    Column(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(9.dp)) {
            ConversationLabel(state.active?.person)
            ChatSearchField(query, { query = it.take(200) }, "Search in this chat")
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (state.search.isEmpty()) item {
                if (state.searching) PageLoading()
                else PageEmpty(R.drawable.flint_search, when {
                    query.trim().length < 2 -> "Enter at least two characters to find a message."
                    else -> "No matching messages."
                })
            }
            days.forEach { (date, hits) ->
                item(key = "date/$date") { DateHeading(date) }
                items(hits, key = SearchHit::id) { hit ->
                    val shape = RoundedCornerShape(11.dp)
                    Row(Modifier.fillMaxWidth().clip(shape).background(colors.surface)
                        .border(1.dp, colors.outlineVariant, shape)
                        .clickable(onClickLabel = "Jump to message") { model.page(Page.Chats); model.jump(hit.id) }
                        .padding(14.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Text(hit.body.ifBlank { hit.files.joinToString().ifBlank { "Attachment" } }, Modifier.weight(1f),
                            fontSize = 15.sp, maxLines = 3, overflow = TextOverflow.Ellipsis)
                        Column(horizontalAlignment = Alignment.End) {
                            Text(timeLabel(hit.time), color = colors.onSurfaceVariant, fontSize = 12.sp)
                            FlintIcon(R.drawable.flint_arrow_right, modifier = Modifier.size(16.dp), tint = colors.onSurfaceVariant)
                        }
                    }
                }
            }
            if (state.searchCursor.isNotEmpty()) item {
                PageMore(state.searching) { model.search(query, media = false, more = true) }
            }
        }
    }
}

@Composable
internal fun SharedMediaScreen(state: FlintState, model: FlintModel) {
    LaunchedEffect(state.active?.id) { model.search("", media = true) }
    SharedMediaGrid(state, model)
}

@Composable
internal fun SharedMediaGrid(state: FlintState, model: FlintModel) {
    val palette = chatPalette()
    val days = remember(state.search) {
        searchDays(state.search).mapValues { (_, hits) ->
            hits.flatMap { hit ->
                List(maxOf(1, hit.attachmentCount, hit.files.size)) { index ->
                    MediaEntry(hit.id, index, hit.files.getOrNull(index).orEmpty().ifBlank { "Attachment" })
                }
            }
        }
    }
    val attachmentRevision by model.attachmentChanges.collectAsState()
    val scope = key(state.active?.id, attachmentRevision) { rememberCoroutineScope() }
    val files = remember(state.active?.id, attachmentRevision) { mutableStateMapOf<String, List<Attachment>>() }
    val loading = remember(state.active?.id, attachmentRevision) { mutableSetOf<String>() }

    LazyVerticalGrid(GridCells.Adaptive(minSize = 100.dp), Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item(span = { GridItemSpan(maxLineSpan) }) { ConversationLabel(state.active?.person) }
        if (state.search.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
            if (state.searching) PageLoading()
            else PageEmpty(R.drawable.flint_picture, "Photos, videos, and files shared in this chat appear here.")
        }
        days.forEach { (date, entries) ->
            item(key = "date/$date", span = { GridItemSpan(maxLineSpan) }) { DateHeading(date) }
            items(entries, key = { "${it.messageId}/${it.index}" }) { entry ->
                LaunchedEffect(entry.messageId, files) {
                    if (entry.messageId !in files && loading.add(entry.messageId)) scope.launch {
                        try {
                            model.sharedAttachments(entry.messageId)?.let { files[entry.messageId] = it }
                        } finally {
                            loading.remove(entry.messageId)
                        }
                    }
                }
                val file = files[entry.messageId]?.getOrNull(entry.index)
                if (file == null && entry.messageId in files) return@items
                MediaSquare(file?.name ?: entry.name, file, model, palette, jump = {
                    model.page(Page.Chats)
                    model.jump(entry.messageId)
                })
            }
        }
        if (state.searchCursor.isNotEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
            PageMore(state.searching) { model.search("", media = true, more = true) }
        }
    }
}

private data class MediaEntry(val messageId: String, val index: Int, val name: String)

@Composable
private fun MediaSquare(name: String, file: Attachment?, model: FlintModel, palette: ChatPalette, jump: () -> Unit) {
    val shape = RoundedCornerShape(10.dp)
    BoxWithConstraints(Modifier.fillMaxWidth().aspectRatio(1f).testTag("shared-media-tile").clip(shape).background(palette.field)
        .combinedClickable(onClickLabel = "Open $name", onLongClickLabel = "View in chat", onLongClick = jump,
            onClick = { if (file != null) model.open(file) else jump() }),
        contentAlignment = Alignment.Center) {
        val pixels = with(LocalDensity.current) { maxWidth.roundToPx() }
        val preview = key(file, pixels) {
            produceState<Bitmap?>(null) {
                if (file != null && (file.image || file.video)) value = model.attachmentPreview(file, pixels)
            }.value
        }
        if (preview != null) Image(preview.asImageBitmap(), name, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Column(Modifier.padding(8.dp), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(6.dp)) {
            val icon = when {
                file?.video == true -> R.drawable.flint_play
                file?.image == true -> R.drawable.flint_picture
                file?.playable == true -> R.drawable.flint_audio
                else -> R.drawable.flint_file
            }
            FlintIcon(icon, modifier = Modifier.size(22.dp), tint = palette.muted)
            Text(name, maxLines = 2, overflow = TextOverflow.Ellipsis, fontSize = 12.sp, color = palette.foreground)
        }
        if (preview != null && file?.video == true) {
            Box(Modifier.size(34.dp).background(Color.Black.copy(alpha = 0.6f), CircleShape),
                contentAlignment = Alignment.Center) {
                FlintIcon(R.drawable.flint_play, modifier = Modifier.size(17.dp), tint = Color.White)
            }
        }
    }
}

@Composable
internal fun ChatSearchField(value: String, edit: (String) -> Unit, placeholder: String) {
    val focus = LocalFocusManager.current
    OutlinedTextField(value, edit, Modifier.fillMaxWidth(), singleLine = true,
        placeholder = { Text(placeholder) },
        leadingIcon = { FlintIcon(R.drawable.flint_search, modifier = Modifier.size(21.dp)) },
        trailingIcon = if (value.isNotEmpty()) {
            { IconButton({ edit("") }) { FlintIcon(R.drawable.flint_close, "Clear search", Modifier.size(18.dp)) } }
        } else null,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { focus.clearFocus() }),
        shape = RoundedCornerShape(13.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = MaterialTheme.colorScheme.surface,
            unfocusedContainerColor = MaterialTheme.colorScheme.surface))
}

@Composable
private fun ConversationLabel(person: Person?) {
    if (person == null) return
    Row(Modifier.fillMaxWidth().padding(bottom = 2.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(9.dp)) {
        Avatar(person, 28)
        Text(person.name, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun PageEmpty(@DrawableRes icon: Int, message: String) {
    val colors = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 44.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.size(48.dp).background(colors.primary.copy(alpha = 0.14f), CircleShape),
            contentAlignment = Alignment.Center) {
            FlintIcon(icon, modifier = Modifier.size(24.dp), tint = colors.primary)
        }
        Text(message, color = colors.onSurfaceVariant, fontSize = 14.sp, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
    }
}

@Composable
private fun PageLoading() {
    Box(Modifier.fillMaxWidth().padding(vertical = 24.dp), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp)
    }
}

@Composable
private fun PageMore(loading: Boolean, load: () -> Unit) {
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        TextButton(load, enabled = !loading) { Text(if (loading) "Loading…" else "Load more") }
    }
}
