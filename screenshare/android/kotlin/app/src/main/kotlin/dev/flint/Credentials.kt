package dev.flint

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
internal fun Credentials(state: FlintState, model: FlintModel) {
    var register by rememberSaveable { mutableStateOf(false) }
    var name by rememberSaveable { mutableStateOf(model.rememberedIdentifier) }
    var password by remember { mutableStateOf("") }
    var rememberSession by rememberSaveable { mutableStateOf(model.rememberSession) }
    var reveal by remember { mutableStateOf(false) }
    var localNotice by rememberSaveable { mutableStateOf("") }
    val focus = LocalFocusManager.current
    val colors = MaterialTheme.colorScheme
    val submit = {
        val validation = when {
            name.isBlank() -> "Enter your username."
            password.isEmpty() -> "Enter your password."
            register && password.length < 8 -> "Use at least 8 characters."
            else -> ""
        }
        localNotice = validation
        if (!state.busy && validation.isEmpty()) {
            focus.clearFocus()
            model.signIn(name, password, rememberSession, register)
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize().imePadding(), contentAlignment = Alignment.Center) {
        val compact = maxHeight < 680.dp
        val cardHeight = if (register) (if (compact) 412 else 520) else (if (compact) 520 else 640)
        val fieldY = if (register) (if (compact) 148 else 194) else (if (compact) 168 else 212)
        val fieldHeight = if (register) (if (compact) 44 else 54) else (if (compact) 50 else 58)
        val fieldGap = if (compact) 10 else 12
        val buttonY = if (register) (if (compact) 266 else 342) else (if (compact) 336 else 408)
        val buttonHeight = if (compact) (if (register) 48 else 50) else 58
        val footerY = if (register) (if (compact) 330 else 420) else (if (compact) 440 else 542)
        val logoY = if (register) (if (compact) 18 else 32) else (if (compact) 22 else 42)
        val logoSize = if (register) (if (compact) 40 else 52) else (if (compact) 48 else 60)
        val layoutHeight = maxHeight
        Column(Modifier.fillMaxWidth().heightIn(min = layoutHeight).verticalScroll(rememberScrollState())
            .padding(horizontal = 12.dp), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center) {
            Box(Modifier.widthIn(max = 488.dp).fillMaxWidth().height(cardHeight.dp)
                .border(1.dp, colors.outlineVariant, RoundedCornerShape(22.dp))) {
                FlintIcon(R.drawable.flint_mark, modifier = Modifier.align(Alignment.TopCenter).offset(y = logoY.dp)
                    .size(logoSize.dp), tint = colors.primary)
                Text(if (register) "Create an account" else "Flint",
                    Modifier.align(Alignment.TopCenter).offset(y = (if (register) {
                        if (compact) 68 else 102
                    } else if (compact) 78 else 112).dp),
                    fontSize = (if (!register) 30 else if (compact) 25 else 28).sp, fontWeight = FontWeight.SemiBold)
                Text(if (state.share != null) "Sign in to choose who to share with." else if (register) "Connect, meet, and share with Flint." else "Connect, meet, and share — all in one place.",
                    Modifier.fillMaxWidth().offset(y = (if (register) {
                        if (compact) 108 else 148
                    } else if (compact) 122 else 158).dp).padding(horizontal = 24.dp),
                    fontSize = (if (register) 14 else 15).sp, textAlign = TextAlign.Center,
                    color = colors.onSurfaceVariant)
                CompositionLocalProvider(LocalTextSelectionColors provides TextSelectionColors(colors.primary, Color.Transparent)) {
                    Column(Modifier.fillMaxWidth().offset(y = fieldY.dp).padding(horizontal = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(fieldGap.dp)) {
                        CredentialField(name, { name = it }, "Username", R.drawable.flint_user, state.busy,
                            Modifier.fillMaxWidth().height(fieldHeight.dp),
                            KeyboardOptions(keyboardType = KeyboardType.Ascii, imeAction = ImeAction.Next,
                                autoCorrectEnabled = false),
                            KeyboardActions(onNext = { focus.moveFocus(FocusDirection.Down) }))
                        CredentialField(password, { password = it }, if (register) "Password (at least 8 characters)" else "Password",
                            R.drawable.flint_lock, state.busy,
                            Modifier.fillMaxWidth().height(fieldHeight.dp).testTag("password"),
                            KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
                            KeyboardActions(onDone = { submit() }), reveal, { reveal = !reveal })
                    }
                }
                if (!register) {
                    Row(Modifier.fillMaxWidth().offset(y = (if (compact) 290 else 354).dp).padding(horizontal = 16.dp)
                        .height(28.dp), horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically) {
                        Row(Modifier.toggleable(rememberSession, enabled = !state.busy, role = Role.Checkbox,
                            onValueChange = { rememberSession = it }), verticalAlignment = Alignment.CenterVertically) {
                            val shape = RoundedCornerShape(5.dp)
                            Box(Modifier.size(24.dp).background(if (rememberSession) colors.primary else colors.surface, shape)
                                .border(1.dp, if (rememberSession) colors.primary else colors.outlineVariant, shape),
                                contentAlignment = Alignment.Center) {
                                if (rememberSession) FlintIcon(R.drawable.flint_check, modifier = Modifier.size(16.dp), tint = colors.onPrimary)
                            }
                            Spacer(Modifier.width(12.dp))
                            Text("Remember me", fontSize = 12.sp)
                        }
                        FlintAction({
                            localNotice = "Password recovery will be available when the account service is connected."
                        }, enabled = !state.busy) { Text("Forgot password?", fontSize = 12.sp, color = colors.primary) }
                    }
                    Row(Modifier.fillMaxWidth().offset(y = (if (compact) 410 else 504).dp).height(20.dp)
                        .padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                        HorizontalDivider(Modifier.weight(1f), color = colors.outlineVariant)
                        Text("or", Modifier.width(52.dp), fontSize = 14.sp,
                            color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
                        HorizontalDivider(Modifier.weight(1f), color = colors.outlineVariant)
                    }
                }
                FlintAction(submit, Modifier.fillMaxWidth().offset(y = buttonY.dp).padding(horizontal = 16.dp)
                    .height(buttonHeight.dp), enabled = !state.busy, radius = 13,
                    background = if (state.busy) colors.primary.copy(alpha = 0.6f) else colors.primary) {
                    val text = when {
                        state.busy && register -> "Creating account…"
                        state.busy -> "Logging in…"
                        register -> "Create account"
                        else -> "Log in"
                    }
                    Text(text, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, color = colors.onPrimary)
                    if (!register) FlintIcon(R.drawable.flint_arrow_right, modifier = Modifier.align(Alignment.CenterEnd)
                        .padding(end = 20.dp).size(22.dp), tint = colors.onPrimary)
                }
                Row(Modifier.align(Alignment.TopCenter).offset(y = footerY.dp).height(28.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Text(if (register) "Already have an account?" else "Don’t have an account?",
                        fontSize = (if (register) 14 else 15).sp, color = colors.onSurfaceVariant)
                    Spacer(Modifier.width(8.dp))
                    FlintAction({
                        focus.clearFocus(force = true)
                        register = !register
                        password = ""
                        reveal = false
                        localNotice = ""
                        model.clearNotice()
                    }, enabled = !state.busy) {
                        Text(if (register) "Log in" else "Sign up", color = colors.primary,
                            fontSize = (if (register) 14 else 15).sp, fontWeight = FontWeight.SemiBold)
                    }
                }
                Text(localNotice.ifBlank { state.notice }, Modifier.align(Alignment.BottomCenter).fillMaxWidth()
                    .padding(horizontal = 24.dp, vertical = 8.dp)
                    .semantics { liveRegion = LiveRegionMode.Polite }, color = colors.onSurfaceVariant,
                    fontSize = 11.sp, textAlign = TextAlign.Center)
            }
        }
    }
}

@Composable
private fun CredentialField(
    value: String, edit: (String) -> Unit, placeholder: String, icon: Int, busy: Boolean,
    modifier: Modifier, options: KeyboardOptions, actions: KeyboardActions,
    reveal: Boolean = false, toggle: (() -> Unit)? = null
) {
    var focused by remember { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    val border by animateColorAsState(if (focused) colors.primary else colors.outlineVariant, tween(100), label = "field focus")
    val shape = RoundedCornerShape(13.dp)
    BasicTextField(value, edit, modifier.onFocusChanged { focused = it.hasFocus },
        enabled = !busy, singleLine = true, textStyle = TextStyle(color = colors.onSurface, fontSize = 16.sp),
        cursorBrush = SolidColor(colors.primary), keyboardOptions = options, keyboardActions = actions,
        visualTransformation = if (toggle != null && !reveal) PasswordVisualTransformation() else VisualTransformation.None,
        decorationBox = { input ->
            Box(Modifier.fillMaxSize().background(colors.surface, shape).border(1.dp, border, shape)) {
                FlintIcon(icon, modifier = Modifier.align(Alignment.CenterStart).padding(start = 18.dp).size(24.dp),
                    tint = colors.onSurfaceVariant)
                Box(Modifier.align(Alignment.CenterStart).fillMaxWidth()
                    .padding(start = 58.dp, end = if (toggle == null) 18.dp else 52.dp)) {
                    if (value.isEmpty()) Text(placeholder, fontSize = 16.sp, color = colors.onSurfaceVariant,
                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                    input()
                }
                if (toggle != null) FlintAction(toggle, Modifier.align(Alignment.CenterEnd).padding(end = 12.dp).size(36.dp),
                    enabled = !busy) {
                    FlintIcon(if (reveal) R.drawable.flint_eye else R.drawable.flint_eye_off,
                        if (reveal) "Hide password" else "Show password", Modifier.size(22.dp), colors.onSurfaceVariant)
                }
            }
        })
}
