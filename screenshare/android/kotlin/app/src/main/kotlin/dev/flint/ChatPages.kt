package dev.flint

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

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
            items(state.search, key = SearchHit::id) { hit ->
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
            if (state.searchCursor.isNotEmpty()) item {
                PageMore(state.searching) { model.search(query, media = false, more = true) }
            }
        }
    }
}

@Composable
internal fun SharedMediaScreen(state: FlintState, model: FlintModel) {
    val palette = chatPalette()
    LaunchedEffect(state.active?.id) { model.search("", media = true) }

    LazyVerticalGrid(GridCells.Adaptive(minSize = 150.dp), Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item(span = { GridItemSpan(maxLineSpan) }) { ConversationLabel(state.active?.person) }
        if (state.search.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
            if (state.searching) PageLoading()
            else PageEmpty(R.drawable.flint_picture, "Photos, videos, and files shared in this chat appear here.")
        }
        items(state.search, key = SearchHit::id) { hit ->
            val shape = RoundedCornerShape(11.dp)
            val files by produceState(emptyList<Attachment>(), hit.id, state.active?.id) {
                value = model.sharedAttachments(hit.id)
            }
            Column(Modifier.fillMaxWidth().background(palette.field, shape)
                .border(1.dp, palette.line, shape).padding(7.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (files.isEmpty()) {
                    FlintAction({ model.page(Page.Chats); model.jump(hit.id) }, Modifier.fillMaxWidth().heightIn(min = 60.dp)) {
                        Text(hit.files.joinToString().ifBlank { "Open attachment" }, Modifier.padding(8.dp),
                            fontSize = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    }
                } else BoxWithConstraints(Modifier.fillMaxWidth()) {
                    val width = maxWidth
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        files.forEach { InlineChatAttachment(it, model, width, palette) }
                    }
                }
                TextButton({ model.page(Page.Chats); model.jump(hit.id) }, Modifier.align(Alignment.End)) {
                    Text("View in chat", fontSize = 12.sp)
                }
            }
        }
        if (state.searchCursor.isNotEmpty()) item(span = { GridItemSpan(maxLineSpan) }) {
            PageMore(state.searching) { model.search("", media = true, more = true) }
        }
    }
}

@Composable
private fun ChatSearchField(value: String, edit: (String) -> Unit, placeholder: String) {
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
