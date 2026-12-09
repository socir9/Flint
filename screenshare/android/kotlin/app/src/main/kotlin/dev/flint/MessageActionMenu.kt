package dev.flint

import androidx.annotation.DrawableRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
internal fun MessageActionMenu(
    expanded: Boolean, choosingReaction: Boolean, dismiss: () -> Unit, mine: Boolean, pinned: Boolean,
    palette: ChatPalette, onReply: () -> Unit, onChooseReaction: () -> Unit, onReact: (String) -> Unit,
    onPin: () -> Unit, onEdit: () -> Unit, onDelete: () -> Unit
) {
    val colors = MaterialTheme.colorScheme
    DropdownMenu(
        expanded = expanded, onDismissRequest = dismiss, modifier = Modifier.width(if (choosingReaction) 252.dp else 206.dp),
        shape = RoundedCornerShape(15.dp), containerColor = palette.field,
        tonalElevation = 0.dp, shadowElevation = 10.dp, border = BorderStroke(1.dp, palette.line)
    ) {
        if (choosingReaction) {
            ReactionChoices(palette) { emoji ->
                dismiss()
                onReact(emoji)
            }
            return@DropdownMenu
        }
        MessageAction("Reply", R.drawable.flint_reply, palette.foreground, palette.muted) {
            dismiss()
            onReply()
        }
        MessageAction("React", R.drawable.flint_react, palette.foreground, palette.muted, onChooseReaction)
        HorizontalDivider(Modifier.padding(horizontal = 12.dp, vertical = 4.dp), color = palette.line)
        MessageAction(if (pinned) "Unpin" else "Pin", R.drawable.flint_pin, palette.foreground, palette.muted) {
            dismiss()
            onPin()
        }
        if (mine) {
            MessageAction("Edit", R.drawable.flint_edit, palette.foreground, palette.muted) {
                dismiss()
                onEdit()
            }
            HorizontalDivider(Modifier.padding(horizontal = 12.dp, vertical = 4.dp), color = palette.line)
            MessageAction("Delete", R.drawable.flint_delete, colors.error, palette.muted) {
                dismiss()
                onDelete()
            }
        }
    }
}

@Composable
private fun MessageAction(label: String, @DrawableRes icon: Int, textColor: Color, iconTint: Color, onClick: () -> Unit) {
    DropdownMenuItem(
        text = { Text(label, fontSize = 15.sp, fontWeight = FontWeight.Medium) },
        onClick = onClick,
        modifier = Modifier.padding(horizontal = 3.dp).heightIn(min = 47.dp),
        leadingIcon = { FlintIcon(icon, modifier = Modifier.size(20.dp), tint = iconTint) },
        colors = MenuDefaults.itemColors(textColor = textColor)
    )
}

private val reactionChoices = listOf(
    listOf("👍", "👎", "❤️", "😂", "🔥", "🎉"),
    listOf("✨", "🌿", "💫", "😺", "🚀", "👋")
)

@Composable
private fun ReactionChoices(palette: ChatPalette, onReact: (String) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 6.dp)) {
        reactionChoices.forEach { choices ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
                choices.forEach { emoji ->
                    FlintAction({ onReact(emoji) }, Modifier.size(40.dp).semantics {
                        contentDescription = "React $emoji"
                    }) {
                        Text(emoji, color = palette.foreground, fontSize = 21.sp)
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MessageReactionChips(
    reactions: List<MessageReaction>, viewerId: String?, end: Boolean, palette: ChatPalette,
    onReact: (String) -> Unit, onChooseReaction: () -> Unit
) {
    val groups = remember(reactions) { reactions.groupBy(MessageReaction::emoji) }
    val shape = RoundedCornerShape(12.dp)
    FlowRow(
        Modifier.padding(horizontal = 7.dp),
        horizontalArrangement = Arrangement.spacedBy(7.dp, if (end) Alignment.End else Alignment.Start),
        verticalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        groups.forEach { (emoji, reactionsForEmoji) ->
            val own = reactionsForEmoji.any { it.userId == viewerId }
            Row(
                Modifier.height(34.dp).clip(shape).background(if (own) palette.incoming else palette.field)
                    .then(if (own) Modifier.border(1.dp, palette.muted, shape) else Modifier)
                    .clickable(role = Role.Button) { onReact(emoji) }
                    .semantics {
                        selected = own
                        val count = reactionsForEmoji.size
                        contentDescription = "$emoji, $count ${if (count == 1) "reaction" else "reactions"}"
                    }
                    .padding(horizontal = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(emoji, fontSize = 16.sp)
                Text(reactionsForEmoji.size.toString(), color = palette.foreground, fontSize = 14.sp)
            }
        }
        FlintAction(onChooseReaction, Modifier.size(width = 40.dp, height = 34.dp),
            radius = 12, background = palette.field) {
            FlintIcon(R.drawable.flint_react, "Add reaction", Modifier.size(20.dp), palette.muted)
        }
    }
}
