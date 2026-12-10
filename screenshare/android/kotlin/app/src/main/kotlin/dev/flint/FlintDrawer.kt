package dev.flint

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

internal val DrawerEdgeWidth = 28.dp

@Stable
internal class FlintDrawerState(private val scope: CoroutineScope) {
    var open by mutableStateOf(false)
        private set
    var progress by mutableFloatStateOf(0f)
        private set
    val visible by derivedStateOf { open || progress > 0f }
    private var animation: Job? = null

    fun settle(open: Boolean): Job {
        this.open = open
        animation?.cancel()
        val target = if (open) 1f else 0f
        return scope.launch {
            animate(progress, target, animationSpec = tween(165, easing = FastOutSlowInEasing)) { value, _ ->
                progress = value
            }
        }.also { animation = it }
    }

    fun dragTo(value: Float) {
        animation?.cancel()
        animation = null
        progress = value.coerceIn(0f, 1f)
    }
}

internal fun Modifier.drawerSwipe(state: FlintDrawerState, widthPx: Float, onOpening: () -> Unit): Modifier =
    pointerInput(state, widthPx, onOpening) {
        if (widthPx <= 0f) return@pointerInput
        val slop = viewConfiguration.touchSlop
        val flingSpeed = 520.dp.toPx()
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Main)
            val wasOpen = state.open
            var dragging = false
            var settled = false
            var initial = state.progress
            val tracker = VelocityTracker()
            tracker.addPosition(down.uptimeMillis, down.position)
            try {
                while (true) {
                    val change = awaitPointerEvent(PointerEventPass.Main).changes.firstOrNull { it.id == down.id } ?: break
                    val delta = change.position - down.position
                    if (change.isConsumed) break
                    tracker.addPosition(change.uptimeMillis, change.position)
                    if (!change.pressed) {
                        if (dragging) {
                            change.consume()
                            val velocity = tracker.calculateVelocity().x
                            val open = when {
                                abs(velocity) > flingSpeed -> velocity > 0
                                wasOpen -> state.progress > 0.72f
                                else -> state.progress >= 0.28f
                            }
                            state.settle(open)
                            settled = true
                        }
                        break
                    }
                    if (!dragging) {
                        val horizontal = abs(delta.x)
                        val vertical = abs(delta.y)
                        if (vertical > slop && horizontal < vertical * 1.2f) break
                        if ((!wasOpen && delta.x < -slop) || (wasOpen && delta.x > slop)) break
                        if (horizontal <= slop || horizontal < vertical * 1.2f) continue
                        dragging = true
                        initial = state.progress
                        if (!wasOpen) onOpening()
                    }
                    change.consume()
                    state.dragTo(initial + delta.x / widthPx)
                }
            } finally {
                if (dragging && !settled) state.settle(wasOpen)
            }
        }
    }

@Composable
internal fun FlintDrawer(
    state: FlintDrawerState, widthPx: Float, drawer: @Composable () -> Unit,
    content: @Composable BoxScope.() -> Unit
) {
    Box(Modifier.fillMaxSize()) {
        content()
        if (state.visible) {
            Box(Modifier.fillMaxSize().drawBehind {
                drawRect(Color.Black.copy(alpha = 0.5f * state.progress))
            }.semantics { contentDescription = "Dismiss navigation" }
                .clickable(interactionSource = null, indication = null) { state.settle(false) })
            Box(Modifier.align(AbsoluteAlignment.TopLeft).absoluteOffset {
                IntOffset(((state.progress - 1f) * widthPx).roundToInt(), 0)
            }.testTag("navigation-drawer")) { drawer() }
        }
    }
}
