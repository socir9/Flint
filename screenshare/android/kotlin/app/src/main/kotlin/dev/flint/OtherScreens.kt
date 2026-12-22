package dev.flint

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.graphics.Bitmap
import android.view.View
import android.widget.ImageView
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import java.nio.ByteBuffer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
internal fun HomeScreen(state: FlintState, model: FlintModel, start: () -> Unit,
    fullscreen: Boolean, setFullscreen: (Boolean) -> Unit) {
    val call = state.call
    if (call != null) {
        CallScreen(state, model, fullscreen, setFullscreen)
        return
    }
    var joinNotice by rememberSaveable { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        val height = maxHeight
        Column(Modifier.fillMaxWidth().heightIn(min = height).verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center) {
            Box(Modifier.fillMaxWidth().height(324.dp)) {
                FlintIcon(R.drawable.flint_monitor, modifier = Modifier.align(Alignment.TopCenter).size(82.dp),
                    tint = colors.primary)
                Text("Share your screen", Modifier.fillMaxWidth().padding(top = 106.dp), fontSize = 27.sp,
                    fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
                Text("Start a meeting and share your screen with others.", Modifier.fillMaxWidth().padding(top = 158.dp),
                    fontSize = 16.sp, color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
                FlintAction(start, Modifier.align(Alignment.TopCenter).offset(y = 218.dp).size(184.dp, 52.dp),
                    background = colors.primary) {
                    FlintIcon(R.drawable.flint_play, modifier = Modifier.align(Alignment.CenterStart).padding(start = 61.dp)
                        .size(13.dp, 14.dp), tint = colors.onPrimary)
                    Text("Start", Modifier.align(Alignment.CenterStart).padding(start = 86.dp),
                        color = colors.onPrimary, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                }
                FlintAction({ joinNotice = true }, Modifier.align(Alignment.TopCenter).offset(y = 291.dp).size(184.dp, 36.dp)) {
                    FlintIcon(R.drawable.flint_link, modifier = Modifier.align(Alignment.CenterStart).padding(start = 14.dp)
                        .size(18.dp), tint = colors.onSurfaceVariant)
                    Text("Join with a link", color = colors.onSurfaceVariant, fontSize = 14.sp)
                }
            }
        }
        if (joinNotice) AlertDialog(onDismissRequest = { joinNotice = false },
            title = { Text("Join with a link") }, text = { Text("Joining meetings is not available yet.") },
            confirmButton = { TextButton({ joinNotice = false }) { Text("Close") } })
    }
}

@Composable
internal fun CallPicker(state: FlintState, close: () -> Unit, call: (Conversation) -> Unit) {
    var selected by rememberSaveable { mutableStateOf("") }
    var query by rememberSaveable { mutableStateOf("") }
    val friends = remember(state.conversations, query) {
        state.conversations.filter { it.person.name.contains(query.trim(), ignoreCase = true) }
    }
    val choice = state.conversations.firstOrNull { it.id == selected }
    val colors = MaterialTheme.colorScheme
    Dialog(close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        FlintPanel(Modifier.widthIn(max = 660.dp).fillMaxWidth().padding(horizontal = 16.dp).heightIn(max = 520.dp),
            corner = 16) {
            Column(Modifier.fillMaxWidth().padding(24.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.size(48.dp).background(colors.primary, CircleShape), contentAlignment = Alignment.Center) {
                        FlintIcon(R.drawable.flint_phone, modifier = Modifier.size(22.dp), tint = colors.onPrimary)
                    }
                    Column(Modifier.weight(1f).padding(start = 16.dp)) {
                        Text("Start a call", fontSize = 21.sp, fontWeight = FontWeight.SemiBold)
                        Text("Choose a friend to call and share your screen.", fontSize = 12.sp, color = colors.onSurfaceVariant)
                    }
                    FlintAction(close, Modifier.size(32.dp)) {
                        FlintIcon(R.drawable.flint_close, "Close call picker", Modifier.size(18.dp), colors.onSurfaceVariant)
                    }
                }
                OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth(), singleLine = true,
                    placeholder = { Text("Search friends…", fontSize = 13.sp) },
                    leadingIcon = { FlintIcon(R.drawable.flint_search, modifier = Modifier.size(20.dp)) },
                    shape = RoundedCornerShape(10.dp))
                if (friends.isEmpty()) Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.Center) {
                    Text(if (query.isBlank()) "Add a friend in Chats to start a call." else "No friends match your search.",
                        fontSize = 14.sp, color = colors.onSurfaceVariant)
                }
                else LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(friends, key = Conversation::id) { item ->
                        val active = item.id == selected
                        FlintAction({ selected = item.id }, Modifier.fillMaxWidth().height(72.dp)
                            .border(1.dp, if (active) colors.primary.copy(alpha = 0.55f) else colors.outlineVariant, CircleShape),
                            radius = 36, background = if (active) colors.primary.copy(alpha = 0.26f) else colors.surface) {
                            Row(Modifier.fillMaxWidth().padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                                Avatar(item.person, 48)
                                Column(Modifier.padding(start = 10.dp)) {
                                    Text(item.person.name, fontSize = 14.sp)
                                    Text(item.person.presence.replaceFirstChar { it.uppercase() }.ifBlank { "Offline" },
                                        fontSize = 10.sp, color = colors.onSurfaceVariant)
                                }
                            }
                        }
                    }
                }
                FlintAction({ choice?.let(call) }, Modifier.fillMaxWidth().height(44.dp), enabled = choice != null,
                    background = if (choice != null) colors.primary else colors.primary.copy(alpha = 0.26f)) {
                    val tint = if (choice != null) colors.onPrimary else colors.onSurfaceVariant
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        FlintIcon(R.drawable.flint_phone, modifier = Modifier.size(20.dp), tint = tint)
                        Text(choice?.let { "Call ${it.person.name}" } ?: "Choose a friend", fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold, color = tint)
                    }
                }
            }
        }
    }
}

@Composable
private fun CallScreen(state: FlintState, model: FlintModel, full: Boolean, setFullscreen: (Boolean) -> Unit) {
    val session = CallSession.get(androidx.compose.ui.platform.LocalContext.current)
    val remote = state.conversations.firstOrNull { it.id == state.call?.conversation }?.person
    var volumes by rememberSaveable { mutableStateOf(false) }
    val colors = MaterialTheme.colorScheme
    val view = androidx.compose.ui.platform.LocalView.current
    val window = (androidx.compose.ui.platform.LocalContext.current as? androidx.activity.ComponentActivity)?.window
    // Real fullscreen: the toolbar is hidden by the host and the system bars follow this flag.
    DisposableEffect(full, window) {
        val controller = window?.let { androidx.core.view.WindowCompat.getInsetsController(it, view) }
        if (full) controller?.hide(androidx.core.view.WindowInsetsCompat.Type.systemBars())
        else controller?.show(androidx.core.view.WindowInsetsCompat.Type.systemBars())
        onDispose { controller?.show(androidx.core.view.WindowInsetsCompat.Type.systemBars()) }
    }
    DisposableEffect(Unit) { onDispose { setFullscreen(false) } }
    Column(Modifier.fillMaxSize().padding(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            if (state.connected) {
                Box(Modifier.fillMaxSize().clip(RoundedCornerShape(14.dp))) {
                    FramePreview({ session.bridge.frame() }, Modifier.fillMaxSize(),
                        recycle = { session.bridge.recycleFrame(it) })
                    if (state.camera || state.sharing) FramePreview({ session.bridge.localFrame() },
                        Modifier.align(Alignment.BottomEnd).padding(10.dp).size(120.dp, 72.dp).clip(RoundedCornerShape(9.dp)),
                        width = 480, height = 270)
                    FlintAction({ setFullscreen(!full) }, Modifier.align(Alignment.TopEnd).size(48.dp)) {
                        FlintIcon(if (full) R.drawable.flint_reduce else R.drawable.flint_expand,
                            if (full) "Exit fullscreen" else "Fullscreen", Modifier.size(24.dp), colors.onSurfaceVariant)
                    }
                }
            }
                    if (state.camera) FlintAction({ model.switchCamera() }, Modifier.align(Alignment.TopStart).size(48.dp)) {
                        FlintIcon(R.drawable.flint_refresh, "Switch camera", Modifier.size(24.dp), colors.onSurfaceVariant)
                    }
            if (!full && !state.camera && !state.sharing) {
                Column(Modifier.align(if (state.connected) Alignment.TopCenter else Alignment.Center),
                    horizontalAlignment = Alignment.CenterHorizontally) {
                    FlintPanel(corner = 36) {
                        Row(Modifier.padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                            remote?.let { Avatar(it, 64); Spacer(Modifier.width(20.dp)) }
                            Text(remote?.name ?: "Call", Modifier.padding(end = 16.dp), fontSize = 26.sp)
                        }
                    }
                    Spacer(Modifier.height(15.dp))
                    Text(state.callStatus.ifBlank { "Calling…" }, fontSize = 21.sp, color = colors.onSurfaceVariant)
                }
            }
        }
        AnimatedVisibility(volumes) {
            Volume("Output volume", "Adjust the volume of incoming call audio.", state.volume) { model.setVolume(it, false) }
        }
        Row(Modifier.widthIn(max = 344.dp).fillMaxWidth().padding(vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally)) {
            CallControl(R.drawable.flint_microphone, if (state.muted) "Unmute microphone" else "Mute microphone",
                Modifier.weight(1f), state.muted, state.connected) { model.toggleMute() }
            CallControl(if (state.camera) R.drawable.flint_video else R.drawable.flint_video_off,
                if (state.camera) "Turn camera off" else "Turn camera on", Modifier.weight(1f), state.camera, state.connected) {
                model.toggleVideo(true)
            }
            CallControl(R.drawable.flint_monitor, if (state.sharing) "Stop sharing screen" else "Share screen",
                Modifier.weight(1f), state.sharing, state.connected) { model.toggleVideo(false) }
            CallControl(R.drawable.flint_more, "Audio volume controls", Modifier.weight(1f), volumes) { volumes = !volumes }
            CallControl(R.drawable.flint_hangup, "End call", Modifier.weight(1f), danger = true, click = model::endCall)
        }
    }
}

@Composable
private fun CallControl(icon: Int, label: String, modifier: Modifier, selected: Boolean = false,
    enabled: Boolean = true, danger: Boolean = false, click: () -> Unit
) {
    val colors = MaterialTheme.colorScheme
    val background by animateColorAsState(when {
        danger -> Color(0xffed4057)
        selected -> colors.primary
        else -> colors.surface
    }, tween(120), label = "call control")
    FlintAction(click, modifier.widthIn(max = 56.dp).aspectRatio(1f), enabled = enabled, radius = 28, background = background) {
        FlintIcon(icon, label, Modifier.size(24.dp), if (danger || selected) Color.White else colors.onSurfaceVariant)
    }
}

@Composable
private fun FramePreview(frame: () -> ByteArray?, modifier: Modifier, width: Int = 960, height: Int = 540,
    recycle: ((ByteArray) -> Unit)? = null) {
    val nextFrame by rememberUpdatedState(frame)
    val nextRecycle by rememberUpdatedState(recycle)
    AndroidView(factory = { context ->
        object : ImageView(context) {
            private var bitmap: Bitmap? = null
            private val tick = object : Runnable {
                override fun run() {
                    // isShown covers window visibility: a stopped activity keeps the
                    // view attached, and polling there would only wake the UI thread.
                    if (!isAttachedToWindow || !isShown) return
                    val pixels = nextFrame()
                    if (pixels != null && pixels.size == width * height * 4) {
                        val target = bitmap ?: Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).also { bitmap = it }
                        target.copyPixelsFromBuffer(ByteBuffer.wrap(pixels))
                        // The producer hands each buffer out once; returning it after the
                        // copy lets the bounded pool reuse it instead of the GC.
                        nextRecycle?.invoke(pixels)
                        if (drawable == null) setImageBitmap(target) else invalidate()
                    }
                    postDelayed(this, 24)
                }
            }

            override fun onAttachedToWindow() { super.onAttachedToWindow(); post(tick) }
            override fun onDetachedFromWindow() {
                removeCallbacks(tick)
                setImageDrawable(null)
                bitmap = null
                super.onDetachedFromWindow()
            }
            override fun onWindowVisibilityChanged(visibility: Int) {
                super.onWindowVisibilityChanged(visibility)
                removeCallbacks(tick)
                if (visibility == View.VISIBLE && isAttachedToWindow) post(tick)
            }
            override fun onVisibilityChanged(changedView: View, visibility: Int) {
                super.onVisibilityChanged(changedView, visibility)
                removeCallbacks(tick)
                if (visibility == View.VISIBLE && isAttachedToWindow && windowVisibility == View.VISIBLE) post(tick)
            }
        }.apply { scaleType = ImageView.ScaleType.FIT_CENTER }
    }, modifier = modifier)
}

@Composable
private fun FlintPanel(modifier: Modifier = Modifier, corner: Int = 12, content: @Composable () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(corner.dp)
    Surface(modifier, shape, color = colors.surface,
        border = androidx.compose.foundation.BorderStroke(1.dp, colors.outlineVariant), content = content)
}

@Composable
private fun PanelHeading(title: String, description: String) {
    Text(title, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
    Text(description, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

private fun openAlertSettings(context: android.content.Context, channel: String?) {
    val intent = android.content.Intent(if (channel != null)
        android.provider.Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS
        else android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS)
        .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, context.packageName)
    if (channel != null) intent.putExtra(android.provider.Settings.EXTRA_CHANNEL_ID, channel)
    if (intent.resolveActivity(context.packageManager) != null) context.startActivity(intent)
    else context.startActivity(android.content.Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
        android.net.Uri.parse("package:${context.packageName}")))
}

private fun batteryOptimizationDisabled(context: Context): Boolean {
    if (Build.VERSION.SDK_INT < 23) return true
    val power = context.getSystemService(PowerManager::class.java)
    return power?.isIgnoringBatteryOptimizations(context.packageName) == true
}

private fun openBatteryOptimizationSettings(context: Context) {
    val request = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS)
        .setData(Uri.parse("package:${context.packageName}"))
    val fallback = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
    context.startActivity(if (request.resolveActivity(context.packageManager) != null) request else fallback)
}

@Composable
private fun MessageAlerts(model: FlintModel) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val manager = context.getSystemService(android.app.NotificationManager::class.java)
    var background by remember { mutableStateOf(model.backgroundMessages) }
    var connected by remember { mutableStateOf(model.keepChatConnected) }
    var serviceAllowed by remember { mutableStateOf(true) }
    var batteryAllowed by remember { mutableStateOf(batteryOptimizationDisabled(context)) }
    var allowed by remember { mutableStateOf(manager.areNotificationsEnabled()) }
    var importance by remember { mutableIntStateOf(0) }
    androidx.lifecycle.compose.LifecycleResumeEffect(context) {
        allowed = manager.areNotificationsEnabled()
        serviceAllowed = MessageConnectionService.channelAllowed(context)
        batteryAllowed = batteryOptimizationDisabled(context)
        importance = manager.getNotificationChannel(MessageNotifier.CHANNEL)?.importance ?: 0
        onPauseOrDispose { }
    }
    FlintPanel(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Message alerts in the background", fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                Switch(checked = background, onCheckedChange = {
                    model.setBackgroundMessages(it)
                    background = it
                })
            }
            Text(when {
                !allowed -> "Allow notifications in Android to receive message alerts."
                importance == android.app.NotificationManager.IMPORTANCE_NONE -> "Message notifications are blocked in Android."
                !background -> "Message alerts are off while Flint is in the background."
                connected && serviceAllowed -> "Flint keeps chat connected while minimized and shows a silent status notification."
                else -> "Android may delay alerts while Flint sleeps. Periodic checks can recover unread messages."
            }, color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp)
            if (allowed && importance in 1 until android.app.NotificationManager.IMPORTANCE_HIGH) {
                Text("For banners, enable pop-up alerts for Messages in Android.", fontSize = 13.sp)
            }
            if (background && allowed && importance > 0) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text("Keep chat connected", modifier = Modifier.weight(1f))
                    Switch(checked = connected, onCheckedChange = {
                        model.setKeepChatConnected(it)
                        connected = it
                    })
                }
                Text("For delayed alerts, keep Flint in recent apps and allow background activity and autostart. This uses more battery and shows a status notification.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp)
                if (connected && !serviceAllowed) {
                    Text("Enable Background messaging in Android to keep chat connected.", fontSize = 13.sp)
                    OutlinedButton(onClick = { openAlertSettings(context, MessageConnectionService.CHANNEL) }) {
                        Text("Background messaging settings")
                    }
                }
                if (connected && !batteryAllowed) {
                    val vivo = Build.MANUFACTURER.equals("vivo", ignoreCase = true)
                    Text(
                        if (vivo) "Vivo może zatrzymać Flinta. Ustaw Flint jako aplikację bez ograniczeń baterii i włącz autostart."
                        else "Zezwól Flintowi na działanie bez ograniczeń baterii, aby powiadomienia działały po zamknięciu aplikacji.",
                        color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp
                    )
                    OutlinedButton(onClick = { openBatteryOptimizationSettings(context) }) {
                        Text("Ustawienia działania w tle")
                    }
                }
            }
            OutlinedButton(onClick = { openAlertSettings(context, MessageNotifier.CHANNEL.takeIf { allowed }) }) {
                Text("Android notification settings")
            }
        }
    }
}

@Composable
internal fun SettingsScreen(state: FlintState, model: FlintModel) {
    val colors = MaterialTheme.colorScheme
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("Settings", fontSize = 30.sp, fontWeight = FontWeight.SemiBold)
        Text("Customize the appearance and devices for Flint.", color = colors.onSurfaceVariant, fontSize = 16.sp)
        Spacer(Modifier.height(14.dp))
        MessageAlerts(model)
        Text("Appearance", fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
        SettingSegments(ThemeMode.entries.map { it.name }, state.theme.ordinal) { model.changeTheme(ThemeMode.entries[it]) }
        FlintPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    FlintIcon(R.drawable.flint_palette, modifier = Modifier.size(26.dp), tint = colors.onSurfaceVariant)
                    Column(Modifier.padding(start = 18.dp)) {
                        PanelHeading("Custom theme", "Choose an accent color for Flint.")
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    accents.forEachIndexed { index, color ->
                        FlintAction({ model.changeAccent(index) }, Modifier.size(34.dp)
                            .border(1.dp, if (state.swatches == index) colors.onSurface else colors.outlineVariant, CircleShape),
                            radius = 17, background = color) {
                            if (state.swatches == index) FlintIcon(R.drawable.flint_check, "Selected accent", Modifier.size(17.dp), Color.White)
                        }
                    }
                }
            }
        }
        Text("Screen sharing", fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
        Toggle("Capture device audio", "Share device audio with your screen.", R.drawable.flint_audio,
            state.captureAudio, model::setCaptureAudio)
        FlintPanel(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(16.dp)) {
                PanelHeading("Frame rate", "$SCREEN_SHARE_FPS FPS")
            }
        }
        Text("Audio", fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
        MicrophoneCheck(state)
        Volume("Input volume", "Microphone level sent in calls. 0% is silent.", state.inputVolume) { model.setVolume(it, true) }
        Volume("Output volume", "Adjust the volume of incoming call audio.", state.volume) { model.setVolume(it, false) }
    }
}

@Composable
private fun MicrophoneCheck(state: FlintState) {
    val context = androidx.compose.ui.platform.LocalContext.current
    var testing by remember(state.call?.id, state.connected, state.muted) { mutableStateOf(false) }
    var level by remember { mutableFloatStateOf(0f) }
    var error by remember { mutableStateOf("") }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        testing = allowed
        if (!allowed) error = "Allow microphone access to check your input."
    }
    androidx.lifecycle.compose.LifecycleEventEffect(androidx.lifecycle.Lifecycle.Event.ON_PAUSE) { testing = false }
    LaunchedEffect(testing, state.call?.id, state.connected, state.muted) {
        if (!testing) return@LaunchedEffect
        error = ""
        try {
            kotlinx.coroutines.withTimeoutOrNull(15000) {
                withLocalInput(context, state.call?.id) { read ->
                    while (true) {
                        val samples = read()
                        val rms = kotlin.math.sqrt(samples.sumOf { it.toDouble() * it } / samples.size) / 32768
                        withContext(Dispatchers.Main.immediate) {
                            level = ((20 * kotlin.math.log10(rms.coerceAtLeast(0.001)) + 60) / 60).toFloat().coerceIn(0f, 1f)
                        }
                    }
                }
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            error = "Could not read the microphone. Check its permissions."
        } finally {
            level = 0f
            testing = false
        }
    }
    FlintPanel(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Microphone check", Modifier.weight(1f), fontWeight = FontWeight.SemiBold)
                TextButton(onClick = {
                    if (testing) testing = false
                    else if (context.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) ==
                        android.content.pm.PackageManager.PERMISSION_GRANTED) testing = true
                    else permission.launch(android.Manifest.permission.RECORD_AUDIO)
                }) { Text(if (testing) "Stop test" else "Start test") }
            }
            if (testing) LinearProgressIndicator(progress = { level }, modifier = Modifier.fillMaxWidth())
            if (error.isNotEmpty()) Text(error, color = MaterialTheme.colorScheme.error)
        }
    }
}

@Composable
private fun SettingSegments(options: List<String>, selected: Int, choose: (Int) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(9.dp)
    Row(Modifier.fillMaxWidth().background(colors.surfaceVariant, shape).padding(3.dp).selectableGroup()) {
        options.forEachIndexed { index, label ->
            val active = index == selected
            val background by animateColorAsState(if (active) colors.primary else Color.Transparent,
                tween(130), label = "segment selection")
            Box(Modifier.weight(1f).height(41.dp).clip(shape).background(background)
                .selectable(active, role = Role.RadioButton, onClick = { choose(index) }),
                contentAlignment = Alignment.Center) {
                Text(label, fontSize = 13.sp, color = if (active) colors.onPrimary else colors.onSurfaceVariant,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun Toggle(title: String, description: String, icon: Int, checked: Boolean, change: (Boolean) -> Unit) {
    val colors = MaterialTheme.colorScheme
    FlintPanel(Modifier.fillMaxWidth().heightIn(min = 90.dp)) {
        Row(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            FlintIcon(icon, modifier = Modifier.size(28.dp), tint = colors.onSurfaceVariant)
            Column(Modifier.weight(1f).padding(start = 18.dp, end = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                PanelHeading(title, description)
            }
            Switch(checked, change)
        }
    }
}

@Composable
private fun Volume(title: String, description: String, level: Float, change: (Float) -> Unit) {
    var preview by remember { mutableStateOf<Float?>(null) }
    val shown = (preview ?: level).coerceIn(0f, 100f)
    val colors = MaterialTheme.colorScheme
    FlintPanel(Modifier.fillMaxWidth().heightIn(min = 128.dp)) {
        Row(Modifier.padding(16.dp)) {
            FlintIcon(R.drawable.flint_audio, modifier = Modifier.padding(top = 8.dp).size(28.dp), tint = colors.onSurfaceVariant)
            Column(Modifier.weight(1f).padding(start = 18.dp)) {
                Row {
                    Text(title, Modifier.weight(1f), fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Text("${shown.toInt()}%", color = colors.primary, fontSize = 14.sp)
                }
                Text(description, fontSize = 12.sp, color = colors.onSurfaceVariant)
                Slider(shown, { preview = it }, valueRange = 0f..100f, onValueChangeFinished = {
                    preview?.let(change)
                    preview = null
                })
            }
        }
    }
}

@Composable
internal fun DrawerProfile(user: Person, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val primary = parseAccent(user.accent) ?: colors.primary.copy(alpha = 0.20f)
    val secondary = parseAccent(user.secondary) ?: colors.surface
    val shape = RoundedCornerShape(15.dp)
    Row(Modifier.fillMaxWidth().height(64.dp).clip(shape).background(Brush.horizontalGradient(
        listOf(primary, if (user.pillStyle == 0) primary else secondary)))
        .border(1.dp, colors.outlineVariant, shape).clickable(onClickLabel = "Open your profile", onClick = onClick)
        .padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Avatar(user, 38)
        Spacer(Modifier.width(10.dp))
        Column {
            Text(user.name, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            if (user.status.isNotBlank()) Text(user.status, color = colors.onSurfaceVariant, fontSize = 11.sp, maxLines = 1)
        }
    }
}

@Composable
internal fun ProfileScreen(state: FlintState, model: FlintModel) {
    val user = state.user ?: return
    var name by rememberSaveable(user.name) { mutableStateOf(user.name) }
    var status by rememberSaveable(user.status) { mutableStateOf(user.status) }
    var visibility by rememberSaveable(user.visibility) { mutableStateOf(user.visibility) }
    var style by rememberSaveable(user.pillStyle) { mutableIntStateOf(user.pillStyle) }
    var primary by rememberSaveable(user.accent) { mutableStateOf(user.accent) }
    var secondary by rememberSaveable(user.secondary) { mutableStateOf(user.secondary) }
    var confirm by rememberSaveable { mutableStateOf(false) }
    val photo = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { it?.let { model.updatePhoto(it, false) } }
    val bannerPicker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { it?.let { model.updatePhoto(it, true) } }
    val first = parseAccent(primary) ?: MaterialTheme.colorScheme.secondaryContainer
    val second = parseAccent(secondary) ?: MaterialTheme.colorScheme.surfaceVariant
    val primaryColor by animateColorAsState(first, tween(140), label = "profile primary")
    val secondaryColor by animateColorAsState(second, tween(140), label = "profile secondary")
    val bannerPixels = with(LocalDensity.current) { 218.dp.roundToPx() }
    val banner by produceState<Bitmap?>(null, user.banner, bannerPixels) {
        value = model.avatar(user.banner, bannerPixels)
    }
    val colors = MaterialTheme.colorScheme
    val profileColors = listOf(colors.primary, Color(0xff7444e5), Color(0xfff154ca), Color(0xffff9235),
        Color(0xff06d6a0), Color(0xff00aadf), Color(0xffa140e8))
    var editColors by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = 30.dp, bottom = 22.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp)) {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Profile", fontSize = 32.sp, fontWeight = FontWeight.SemiBold)
            Text("Customize how your profile appears in Flint.", color = colors.onSurfaceVariant, fontSize = 14.sp,
                textAlign = TextAlign.Center)
        }
        ProfileCard("Profile preview") {
            Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                Box(Modifier.widthIn(max = 218.dp).fillMaxWidth().height(72.dp)
                    .clip(RoundedCornerShape(18.dp)).background(
                        Brush.horizontalGradient(listOf(primaryColor, if (style == 0) primaryColor else secondaryColor))
                    )) {
                    if (style == 2) banner?.let {
                        Image(it.asImageBitmap(), null, Modifier.matchParentSize(), contentScale = ContentScale.Crop, filterQuality = FilterQuality.High)
                        Box(Modifier.matchParentSize().background(Color.Black.copy(alpha = 0.42f)))
                    }
                    Row(Modifier.fillMaxSize().padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Avatar(user, 42)
                        Column(Modifier.padding(start = 12.dp)) {
                            Text(name.ifBlank { user.name }, fontSize = 15.sp, fontWeight = FontWeight.SemiBold,
                                color = Color.White, maxLines = 1)
                            Text(status.ifBlank { "@${user.username}" }, fontSize = 11.sp,
                                color = Color.White.copy(alpha = 0.85f), maxLines = 1)
                        }
                    }
                }
            }
        }
        ProfileCard("Profile picture", "This will be shown in your profile pill and to others.") {
            Avatar(user, 72)
            ProfileButton("Change picture") { photo.launch("image/*") }
        }
        ProfileCard("Pill background", "Choose a background style for your profile pill.") {
            SettingSegments(listOf("Solid", "Gradient", "Image"), style) { style = it }
            if (style == 2) ProfileButton("Choose background image") { bannerPicker.launch("image/*") }
            else Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                profileColors.forEach { color ->
                    val hex = "#%06X".format(color.toArgb() and 0xffffff)
                    FlintAction({ primary = hex }, Modifier.weight(1f).aspectRatio(1f)
                        .border(1.dp, if (primary.equals(hex, true)) colors.onSurface else colors.outlineVariant, CircleShape),
                        radius = 30, background = color) {
                        if (primary.equals(hex, true)) FlintIcon(R.drawable.flint_check, "Selected color", Modifier.size(15.dp), Color.White)
                    }
                }
                FlintAction({ editColors = true }, Modifier.weight(1f).aspectRatio(1f)
                    .border(1.dp, colors.onSurfaceVariant, CircleShape), radius = 30) {
                    FlintIcon(R.drawable.flint_plus, "Custom profile color", Modifier.size(18.dp), colors.onSurfaceVariant)
                }
            }
        }
        ProfileCard("Status", "Your status appears on your profile.") {
            OutlinedTextField(status, { if (it.length <= 128) status = it }, Modifier.fillMaxWidth(),
                placeholder = { Text("Status") }, singleLine = true)
            SettingSegments(listOf("Everyone", "Friends", "Hidden"), listOf("everyone", "friends", "hidden").indexOf(visibility)) {
                visibility = listOf("everyone", "friends", "hidden")[it]
            }
        }
        ProfileCard("Username", "This is how you appear to others on Flint.") {
            OutlinedTextField(name, { if (it.length <= 64) name = it }, Modifier.fillMaxWidth(), singleLine = true,
                leadingIcon = { FlintIcon(R.drawable.flint_user, modifier = Modifier.size(22.dp)) },
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words))
            val colorsValid = listOf(primary, secondary).all { it.isBlank() || parseAccent(it) != null }
            val changed = name.trim() != user.name || status != user.status || visibility != user.visibility ||
                style != user.pillStyle || primary != user.accent || secondary != user.secondary
            ProfileButton("Save", enabled = colorsValid && name.isNotBlank() && changed) {
                model.updateProfile(name, status, visibility, style, primary, secondary)
            }
        }
        ProfileCard("Account", "Manage your account information.") { ProfileButton("Sign out") { confirm = true } }
    }
    if (editColors) {
        var draftPrimary by remember { mutableStateOf(primary) }
        var draftSecondary by remember { mutableStateOf(secondary) }
        val valid = listOf(draftPrimary, draftSecondary).all { it.isBlank() || parseAccent(it) != null }
        AlertDialog(onDismissRequest = { editColors = false }, title = { Text("Profile colors") }, text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("Choose colors for your profile pill.", color = colors.onSurfaceVariant)
                OutlinedTextField(draftPrimary, { if (it.length <= 7) draftPrimary = it }, label = { Text("Primary hex") },
                    singleLine = true)
                if (style != 0) OutlinedTextField(draftSecondary, { if (it.length <= 7) draftSecondary = it },
                    label = { Text("Secondary hex") }, singleLine = true)
            }
        }, confirmButton = {
            TextButton({ primary = draftPrimary; secondary = draftSecondary; editColors = false }, enabled = valid) { Text("Apply colors") }
        }, dismissButton = { TextButton({ editColors = false }) { Text("Cancel") } })
    }
    if (confirm) AlertDialog(onDismissRequest = { confirm = false }, title = { Text("Sign out?") },
        confirmButton = { Button({ confirm = false; model.signOut() }) { Text("Sign out") } },
        dismissButton = { TextButton({ confirm = false }) { Text("Cancel") } })
}

@Composable
private fun ProfileCard(title: String, description: String = "", content: @Composable ColumnScope.() -> Unit) {
    FlintPanel(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(title, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            if (description.isNotBlank()) Text(description, fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            content()
        }
    }
}

@Composable
private fun ProfileButton(label: String, enabled: Boolean = true, click: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    FlintAction(click, Modifier.height(42.dp).border(1.dp, colors.outlineVariant, RoundedCornerShape(9.dp)),
        enabled = enabled, background = colors.primary.copy(alpha = if (enabled) 0.15f else 0.05f)) {
        Text(label, Modifier.padding(horizontal = 18.dp), color = if (enabled) colors.primary else colors.onSurfaceVariant,
            fontSize = 13.sp)
    }
}

private fun parseAccent(value: String): Color? {
    if (value.length != 7 || value.first() != '#') return null
    return value.substring(1).toIntOrNull(16)?.let { Color(it or 0xff000000.toInt()) }
}

@Composable
internal fun UpdatesScreen(updateNow: (() -> AndroidUpdater.Result)? = null) {
    val activity = LocalActivity.current
    val updater = remember(activity) { activity?.let(::AndroidUpdater) }
    val scope = rememberCoroutineScope()
    val colors = MaterialTheme.colorScheme
    var status by remember { mutableStateOf("Installed version ${BuildConfig.VERSION_NAME}.") }
    var busy by remember { mutableStateOf(false) }
    var resumeAfterGrant by remember { mutableStateOf(false) }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        if (activity?.packageManager?.canRequestPackageInstalls() == true) resumeAfterGrant = true
        else status = "Installation permission was not granted. Tap Update now to try again."
    }

    fun perform() {
        val client = updater ?: return
        if (busy) return
        busy = true
        status = "Checking and preparing the latest update…"
        scope.launch {
            try {
                val result = withContext(Dispatchers.IO) {
                    updateNow?.invoke() ?: client.updateNow()
                }
                status = result.status
                result.action?.let { intent ->
                    if (intent.action == android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES)
                        permission.launch(intent)
                    else activity?.startActivity(intent)
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                status = "Could not prepare the update. Try again when online."
            } finally {
                busy = false
            }
        }
    }

    LaunchedEffect(resumeAfterGrant) {
        if (resumeAfterGrant) {
            resumeAfterGrant = false
            perform()
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val available = maxHeight
        Column(Modifier.heightIn(min = available).verticalScroll(rememberScrollState())
            .fillMaxWidth().padding(start = 32.dp, top = 44.dp, end = 32.dp, bottom = 24.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(26.dp)) {
                UpdatesIcon(R.drawable.flint_updates)
                Column {
                    Text("Updates", fontSize = 30.sp, fontWeight = FontWeight.SemiBold)
                    Text("Keep your app up to date.", fontSize = 16.sp, color = colors.onSurfaceVariant)
                }
            }
            Spacer(Modifier.height(52.dp))
            FlintPanel(Modifier.fillMaxWidth(), corner = 16) {
                Column(Modifier.padding(24.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                        UpdatesIcon(R.drawable.flint_search)
                        Text("Latest version", fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                    }
                    FlintAction({ perform() }, Modifier.fillMaxWidth().height(58.dp),
                        enabled = !busy && updater != null, radius = 16, background = colors.primary) {
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                            FlintIcon(R.drawable.flint_refresh, modifier = Modifier.size(22.dp), tint = colors.onPrimary)
                            Text(if (busy) "Updating…" else "Update now", fontSize = 15.sp, fontWeight = FontWeight.SemiBold, color = colors.onPrimary)
                        }
                    }
                }
            }
            Text(status,
                Modifier.padding(top = 18.dp), fontSize = 14.sp, color = colors.onSurfaceVariant)
            Spacer(Modifier.weight(1f).heightIn(min = 32.dp))
            Text("Credits:", fontSize = 12.sp, fontWeight = FontWeight.SemiBold, color = colors.onSurfaceVariant)
            Spacer(Modifier.height(6.dp))
            Text("gui designer - blender\nbackend - socir\nlead developer - blender, socir\nfront end app - chatgpt\n(special thanks to astra, 6.1 sol <3 and 6 luna)",
                fontSize = 11.sp, color = colors.onSurfaceVariant)
        }
    }
}

@Composable
private fun UpdatesIcon(icon: Int) {
    val colors = MaterialTheme.colorScheme
    Box(Modifier.size(72.dp).background(colors.primary.copy(alpha = 0.18f), CircleShape), contentAlignment = Alignment.Center) {
        FlintIcon(icon, modifier = Modifier.size(36.dp), tint = colors.primary)
    }
}
