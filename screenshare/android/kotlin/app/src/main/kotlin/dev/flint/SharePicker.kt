package dev.flint

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.os.Build
import android.provider.OpenableColumns
import android.util.Size
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SharePicker(share: IncomingShare, state: FlintState, model: FlintModel) {
    val colors = MaterialTheme.colorScheme
    var query by rememberSaveable { mutableStateOf("") }
    val people = remember(state.contacts, state.conversations, query) {
        val term = query.trim().removePrefix("@")
        (state.conversations.map(Conversation::person) + state.contacts).distinctBy(Person::id)
            .filter { it.name.contains(term, true) || it.username.contains(term, true) }
    }
    ModalBottomSheet(onDismissRequest = model::cancelShare,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = colors.background, contentColor = colors.onBackground, dragHandle = null) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 18.dp).padding(top = 8.dp, bottom = 12.dp)) {
            Box(Modifier.align(Alignment.CenterHorizontally).size(36.dp, 4.dp)
                .background(colors.onSurfaceVariant.copy(alpha = 0.35f), RoundedCornerShape(2.dp)))
            Row(Modifier.fillMaxWidth().height(62.dp), verticalAlignment = Alignment.CenterVertically) {
                FlintIcon(R.drawable.flint_mark, modifier = Modifier.size(26.dp), tint = colors.primary)
                Text("Share to Flint", Modifier.weight(1f).padding(start = 10.dp), fontSize = 21.sp,
                    fontWeight = FontWeight.SemiBold)
                IconButton(model::cancelShare) {
                    FlintIcon(R.drawable.flint_close, "Cancel share", Modifier.size(19.dp), colors.onSurfaceVariant)
                }
            }
            ShareSummary(share)
            Spacer(Modifier.height(14.dp))
            ChatSearchField(query, { query = it }, "Search friends")
            if (state.shareError.isNotEmpty()) Text(state.shareError, Modifier.padding(top = 10.dp),
                color = colors.error, fontSize = 14.sp)
            LazyColumn(Modifier.fillMaxWidth().heightIn(max = 410.dp).weight(1f, fill = false),
                contentPadding = PaddingValues(vertical = 8.dp)) {
                if (people.isEmpty()) item {
                    Text(when {
                        query.isNotBlank() -> "No matching friends"
                        !state.online -> "Waiting for your conversations…"
                        else -> "Add a friend in Flint to share with them."
                    }, Modifier.padding(vertical = 24.dp), color = colors.onSurfaceVariant)
                }
                items(people, key = Person::id) { person ->
                    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
                        .clickable(enabled = state.shareRecipient == null) { model.shareWith(person) }
                        .padding(horizontal = 6.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Avatar(person, 43)
                        Column(Modifier.weight(1f)) {
                            Text(person.name, fontSize = 16.sp, fontWeight = FontWeight.Medium,
                                maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text("@${person.username}", color = colors.onSurfaceVariant, fontSize = 13.sp,
                                maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        if (state.shareRecipient == person.id)
                            CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                        else FlintIcon(R.drawable.flint_arrow_right, modifier = Modifier.size(18.dp), tint = colors.onSurfaceVariant)
                    }
                }
            }
        }
    }
}

private data class Preview(val name: String, val image: Bitmap?)

@Composable
private fun ShareSummary(share: IncomingShare) {
    val colors = MaterialTheme.colorScheme
    val resolver = LocalContext.current.contentResolver
    val uri = share.files.firstOrNull()
    val preview by produceState<Preview?>(null, share) {
        if (uri == null) return@produceState
        value = withContext(Dispatchers.IO) {
            val name = runCatching {
                resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                    if (it.moveToFirst()) it.getString(0)?.substringAfterLast('/')?.take(255) else null
                }
            }.getOrNull()
            val image = runCatching {
                val type = resolver.getType(uri) ?: share.mime
                when {
                    type.startsWith("image/") -> ImageDecoder.decodeBitmap(ImageDecoder.createSource(resolver, uri)) {
                        decoder, info, _ ->
                        decoder.setTargetSampleSize((maxOf(info.size.width, info.size.height) / 180).coerceAtLeast(1))
                    }
                    type.startsWith("video/") && Build.VERSION.SDK_INT >= 29 ->
                        resolver.loadThumbnail(uri, Size(180, 180), null)
                    else -> null
                }
            }.getOrNull()
            Preview(name ?: "Attachment", image)
        }
    }
    val link = share.text.startsWith("https://", true) || share.text.startsWith("http://", true)
    val title = when {
        share.files.size > 1 -> "${share.files.size} files"
        uri != null -> preview?.name ?: "Attachment"
        link -> "Link"
        else -> "Text"
    }
    Row(Modifier.fillMaxWidth().background(colors.surface, RoundedCornerShape(16.dp)).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.size(48.dp).clip(RoundedCornerShape(11.dp)).background(colors.primaryContainer),
            contentAlignment = Alignment.Center) {
            val image = preview?.image
            if (image != null) Image(image.asImageBitmap(), "Attachment preview",
                Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            else FlintIcon(when {
                uri != null -> R.drawable.flint_file
                link -> R.drawable.flint_link
                else -> R.drawable.flint_edit
            }, modifier = Modifier.size(23.dp), tint = colors.primary)
        }
        Column(Modifier.weight(1f)) {
            Text(title, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(share.text.ifBlank { if (share.files.size > 1) preview?.name ?: "Attachments" else "Review in chat" },
                color = colors.onSurfaceVariant, fontSize = 13.sp, lineHeight = 17.sp,
                maxLines = 2, overflow = TextOverflow.Ellipsis)
        }
    }
}
