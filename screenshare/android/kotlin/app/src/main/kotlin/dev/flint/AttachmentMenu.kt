package dev.flint

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties

@Composable
internal fun AttachmentMenu(
    expanded: Boolean, background: Color, outline: Color, foreground: Color, iconTint: Color,
    onDismiss: () -> Unit, paste: () -> Unit, choose: (Array<String>) -> Unit
) {
    val gap = with(LocalDensity.current) { 5.dp.roundToPx() }
    val rightToLeft = LocalLayoutDirection.current == LayoutDirection.Rtl
    val position = remember(gap) {
        object : PopupPositionProvider {
            override fun calculatePosition(
                anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize
            ): IntOffset {
                val maxX = (windowSize.width - popupContentSize.width).coerceAtLeast(0)
                val x = if (layoutDirection == LayoutDirection.Rtl) anchorBounds.right - popupContentSize.width
                    else anchorBounds.left
                return IntOffset(x.coerceIn(0, maxX), (anchorBounds.top - popupContentSize.height - gap).coerceAtLeast(0))
            }
        }
    }

    val visibility = remember { MutableTransitionState(false) }
    SideEffect { visibility.targetState = expanded }
    if (!expanded && visibility.isIdle && !visibility.currentState) return
    val origin = TransformOrigin(if (rightToLeft) 0.9f else 0.1f, 1f)

    Popup(position, onDismissRequest = onDismiss, properties = PopupProperties(focusable = expanded)) {
        AnimatedVisibility(
            visibleState = visibility,
            enter = fadeIn(tween(110)) + scaleIn(tween(145, easing = FastOutSlowInEasing), 0.9f, origin),
            exit = fadeOut(tween(95)) + scaleOut(tween(110), 0.94f, origin)
        ) {
            Column(Modifier.width(228.dp).drawWithCache {
                val strokeWidth = 1.dp.toPx()
                val inset = strokeWidth / 2
                val radius = 15.dp.toPx()
                val tail = 14.dp.toPx()
                val left = inset
                val right = size.width - inset
                val lowerLeft = if (rightToLeft) radius else 7.dp.toPx()
                val lowerRight = if (rightToLeft) 7.dp.toPx() else radius
                val bodyBottom = size.height - tail
                val tip = if (rightToLeft) right - 16.dp.toPx() else left + 16.dp.toPx()
                val path = Path().apply {
                    moveTo(left + radius, inset)
                    lineTo(right - radius, inset)
                    quadraticTo(right, inset, right, inset + radius)
                    lineTo(right, bodyBottom - lowerRight)
                    quadraticTo(right, bodyBottom, right - lowerRight, bodyBottom)
                    lineTo(tip + 8.dp.toPx(), bodyBottom)
                    lineTo(tip, size.height - inset)
                    lineTo(tip - 8.dp.toPx(), bodyBottom)
                    lineTo(left + lowerLeft, bodyBottom)
                    quadraticTo(left, bodyBottom, left, bodyBottom - lowerLeft)
                    lineTo(left, inset + radius)
                    quadraticTo(left, inset, left + radius, inset)
                    close()
                }
                onDrawBehind {
                    drawPath(path, background)
                    drawPath(path, outline, style = Stroke(width = strokeWidth))
                }
            }.padding(start = 12.dp, end = 12.dp, top = 6.dp, bottom = 20.dp)) {
                AttachmentMenuItem("Photo or video", R.drawable.flint_picture, foreground, iconTint, expanded) {
                    choose(arrayOf("image/*", "video/*"))
                }
                HorizontalDivider(color = outline.copy(alpha = 0.8f))
                AttachmentMenuItem("Paste image", R.drawable.flint_paste, foreground, iconTint, expanded, paste)
                HorizontalDivider(color = outline.copy(alpha = 0.8f))
                AttachmentMenuItem("Other file", R.drawable.flint_file, foreground, iconTint, expanded) {
                    choose(arrayOf("*/*"))
                }
            }
        }
    }
}

@Composable
private fun AttachmentMenuItem(label: String, @DrawableRes icon: Int, foreground: Color, iconTint: Color, enabled: Boolean, click: () -> Unit) {
    Row(Modifier.fillMaxWidth().height(56.dp).clickable(enabled = enabled, role = Role.Button, onClick = click).padding(horizontal = 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        FlintIcon(icon, modifier = Modifier.size(23.dp), tint = iconTint)
        Text(label, color = foreground, fontSize = 16.sp, letterSpacing = 0.sp)
    }
}
