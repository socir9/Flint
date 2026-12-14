package dev.flint

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.selection.selectable
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.animation.animateColorAsState
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.sp
import androidx.annotation.DrawableRes
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.core.view.WindowCompat
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

internal val LocalFlintModel = staticCompositionLocalOf<FlintModel> { error("Flint model unavailable") }

internal val accents = listOf(Color(0xff3066b8), Color(0xff698ae4), Color(0xffa87ad8), Color(0xff4fac9d), Color(0xffd18a60))
private val night = darkColorScheme(
    primary = accents.first(), onPrimary = Color.White, background = Color(0xff121417),
    onBackground = Color(0xffd8deea), surface = Color(0xff191b1f), onSurface = Color(0xffd8deea),
    surfaceVariant = Color(0xff252931), onSurfaceVariant = Color(0xff919baa),
    surfaceContainerLowest = Color(0xff121417), surfaceContainerLow = Color(0xff191b1f),
    surfaceContainer = Color(0xff191b1f), surfaceContainerHigh = Color(0xff1e2126),
    surfaceContainerHighest = Color(0xff252931),
    outline = Color(0xff272c34), outlineVariant = Color(0xff272c34),
    secondaryContainer = Color(0xff263853), onSecondaryContainer = Color(0xffd9e7ff)
)

private fun contrast(first: Color, second: Color): Float {
    val a = first.luminance()
    val b = second.luminance()
    return (maxOf(a, b) + 0.05f) / (minOf(a, b) + 0.05f)
}

private fun readableAccent(accent: Color, surface: Color, light: Boolean): Color {
    val target = if (light) Color.Black else Color.White
    for (step in 0..10) {
        val candidate = lerp(accent, target, step / 10f)
        if (contrast(candidate, surface) >= 4.5f) return candidate
    }
    return target
}

@Composable
internal fun FlintApp(model: FlintModel, setDrawerEdge: (Boolean) -> Unit) {
    val state by model.state.collectAsStateWithLifecycle()
    val imported = remember(state.legacyPalette) { state.legacyPalette?.map { Color(it) } }
    val light = imported?.get(1)?.let { contrast(it, Color.Black) > contrast(it, Color.White) } ?: when (state.theme) {
        ThemeMode.System -> !isSystemInDarkTheme()
        ThemeMode.Light -> true
        ThemeMode.Dark -> false
    }
    val scheme = remember(light, state.swatches, imported) {
        val surface = imported?.get(2) ?: if (light) Color(0xfff5f6f8) else Color(0xff252931)
        val accent = readableAccent(imported?.get(0) ?: accents[state.swatches.coerceIn(accents.indices)], surface, light)
        val onAccent = if (contrast(accent, Color.White) >= 4.5f) Color.White else Color.Black
        val standard = if (light) lightColorScheme(primary = accent, onPrimary = onAccent, primaryContainer = accent.copy(alpha = 0.26f),
        background = Color(0xfff5f6f8), surface = Color.White, onBackground = Color(0xff202733),
        onSurface = Color(0xff202733), onSurfaceVariant = Color(0xff606c7d),
        surfaceContainerLowest = Color.White, surfaceContainerLow = Color.White,
        surfaceContainer = Color.White, surfaceContainerHigh = Color(0xfff5f6f8),
        surfaceContainerHighest = Color(0xffe9edf3),
        outline = Color(0xffe0e4ea), outlineVariant = Color(0xffe0e4ea))
        else night.copy(primary = accent, onPrimary = onAccent, primaryContainer = accent.copy(alpha = 0.26f))
        if (imported == null) standard else {
            val background = imported[1]
            val text = imported[3]
            val selected = imported[4].copy(alpha = 0.26f)
            standard.copy(background = background, surface = surface, surfaceVariant = surface,
                surfaceContainerLowest = background, surfaceContainerLow = surface, surfaceContainer = surface,
                surfaceContainerHigh = surface, surfaceContainerHighest = surface, onSurface = text,
                onBackground = text, onSurfaceVariant = text.copy(alpha = 0.65f),
                outline = text.copy(alpha = 0.18f), outlineVariant = text.copy(alpha = 0.18f),
                primaryContainer = selected)
        }
    }
    val activity = LocalContext.current as? FlintActivity
    LaunchedEffect(activity, state.user?.id) {
        if (state.user != null) activity?.offerIncomingCallAlerts()
    }
    SideEffect {
        activity?.window?.let { window ->
            WindowCompat.getInsetsController(window, window.decorView).apply {
                isAppearanceLightStatusBars = light
                isAppearanceLightNavigationBars = light
            }
        }
    }
    CompositionLocalProvider(LocalFlintModel provides model) {
        MaterialTheme(colorScheme = scheme) {
            Surface(Modifier.fillMaxSize(), color = scheme.background) {
                Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
                    if (state.restoring) CircularProgressIndicator(Modifier.align(Alignment.Center))
                    else if (state.user == null) {
                        Credentials(state, model)
                        BackHandler(state.share != null) { model.cancelShare() }
                    }
                    else SignedIn(state, model, setDrawerEdge)
                }
            }
        }
    }
}

@Composable
internal fun FlintIcon(
    @DrawableRes icon: Int, description: String? = null, modifier: Modifier = Modifier,
    tint: Color = LocalContentColor.current
) = Icon(painterResource(icon), description, modifier, tint)

@Composable
internal fun FlintAction(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true,
    radius: Int = 9, background: Color = Color.Transparent, content: @Composable BoxScope.() -> Unit
) {
    Box(modifier.clip(RoundedCornerShape(radius.dp)).background(background)
        .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center, content = content)
}

private data class Destination(val page: Page, @param:DrawableRes val icon: Int)

private val destinations = listOf(
    Destination(Page.Home, R.drawable.flint_home), Destination(Page.Chats, R.drawable.flint_meetings),
    Destination(Page.Settings, R.drawable.flint_settings), Destination(Page.Updates, R.drawable.flint_updates)
)

@Composable
private fun Toolbar(
    state: FlintState, drawerOpen: Boolean, toggle: () -> Unit, navigate: (Page) -> Unit
) {
    val page = state.page
    val colors = MaterialTheme.colorScheme
    val chatPerson = state.active?.person?.takeIf { page == Page.Chats && !drawerOpen }
    val returnToCall = state.call != null && page != Page.Home && !drawerOpen
    Box(Modifier.fillMaxWidth().height(56.dp).background(colors.surface)) {
        Row(Modifier.fillMaxSize().padding(start = 4.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            FlintAction({ if (page.isChatDetail && !drawerOpen) navigate(Page.Chats) else toggle() }, Modifier.size(48.dp)) {
                if (page.isChatDetail && !drawerOpen) FlintIcon(R.drawable.flint_arrow_right,
                    "Back to chats", Modifier.size(24.dp).rotate(180f), colors.onSurface)
                else FlintIcon(if (drawerOpen) R.drawable.flint_close else R.drawable.flint_menu,
                    if (drawerOpen) "Close navigation" else "Open navigation", Modifier.size(24.dp), colors.onSurface)
            }
            Row(Modifier.weight(1f).padding(start = 8.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                if (chatPerson != null) Avatar(chatPerson, 34)
                Text(chatPerson?.name ?: page.title, color = colors.onSurface,
                    fontSize = 19.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (chatPerson != null) {
                FlintAction({ navigate(Page.SearchMessages) }, Modifier.size(44.dp)) {
                    FlintIcon(R.drawable.flint_search, "Search messages", Modifier.size(22.dp), colors.primary)
                }
                FlintAction({ navigate(Page.SharedMedia) }, Modifier.size(44.dp)) {
                    FlintIcon(R.drawable.flint_picture, "Shared media", Modifier.size(22.dp), colors.primary)
                }
            }
            if (returnToCall) FlintAction({ navigate(Page.Home) }, Modifier.size(46.dp),
                background = colors.primary.copy(alpha = 0.18f)) {
                FlintIcon(R.drawable.flint_phone, "Return to call", Modifier.size(21.dp), colors.primary)
            }
        }
        HorizontalDivider(Modifier.align(Alignment.BottomCenter), color = colors.outlineVariant)
    }
}

@Composable
private fun DrawerSheet(state: FlintState, width: Dp, navigate: (Page) -> Unit, openChat: (Person) -> Unit) {
    val colors = MaterialTheme.colorScheme
    val friends = remember(state.contacts, state.conversations) {
        (state.contacts + state.conversations.map(Conversation::person)).distinctBy(Person::id).sortedBy { it.name.lowercase() }
    }
    BoxWithConstraints(Modifier.width(width).fillMaxHeight()) {
        val compact = maxHeight < 400.dp
        Surface(Modifier.fillMaxSize(), color = colors.surface) {
            Box(Modifier.fillMaxSize()) {
                Column(Modifier.fillMaxSize().padding(start = 12.dp, end = 12.dp, bottom = 16.dp)) {
                    Row(Modifier.padding(start = 14.dp, top = if (compact) 14.dp else 30.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        FlintIcon(R.drawable.flint_mark, modifier = Modifier.size(30.dp), tint = colors.primary)
                        Text("Flint", color = colors.onSurface, fontSize = 21.sp, fontWeight = FontWeight.SemiBold)
                    }
                    Spacer(Modifier.height(if (compact) 16.dp else 34.dp))
                    LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        destinations.forEach { destination ->
                            val page = destination.page
                            item(key = page.name) {
                                DrawerDestination(destination, state.page == page || page == Page.Chats && state.page.isChatDetail) {
                                    navigate(page)
                                }
                            }
                            if (page == Page.Chats) {
                                items(friends, key = { "friend/${it.id}" }) { friend ->
                                    val selected = (state.page == Page.Chats || state.page.isChatDetail) && state.active?.person?.id == friend.id
                                    DrawerFriend(friend, selected) { openChat(friend) }
                                }
                                item(key = "add-friend") {
                                    FlintAction({ navigate(Page.AddFriend) }, Modifier.fillMaxWidth()
                                        .padding(start = 40.dp, top = 4.dp, bottom = 5.dp).height(44.dp),
                                        background = if (state.page == Page.AddFriend) colors.surfaceVariant else Color.Transparent) {
                                        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                            FlintIcon(R.drawable.flint_plus, modifier = Modifier.size(18.dp), tint = colors.primary)
                                            Text("Add friend", color = colors.onSurface, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                    state.user?.let { user -> DrawerProfile(user, onClick = { navigate(Page.Profile) }) }
                }
                Box(Modifier.align(Alignment.CenterEnd).width(1.dp).fillMaxHeight().background(colors.outlineVariant))
            }
        }
    }
}

@Composable
private fun DrawerDestination(destination: Destination, active: Boolean, onClick: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val tint by animateColorAsState(if (active) colors.onSurface else colors.onSurfaceVariant,
        tween(120), label = "navigation tint")
    val background by animateColorAsState(if (active) colors.primary.copy(alpha = 0.26f) else Color.Transparent,
        tween(120), label = "navigation background")
    Row(Modifier.fillMaxWidth().height(54.dp).clip(RoundedCornerShape(9.dp)).background(background)
        .selectable(active, role = Role.Tab, onClick = onClick).padding(start = 20.dp),
        verticalAlignment = Alignment.CenterVertically) {
        FlintIcon(destination.icon, modifier = Modifier.size(22.dp), tint = tint)
        Spacer(Modifier.width(20.dp))
        Text(if (destination.page == Page.Home) "Home" else destination.page.title, color = tint, fontSize = 16.sp)
    }
}

@Composable
private fun DrawerFriend(friend: Person, selected: Boolean, open: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().padding(start = 40.dp).height(45.dp).clip(RoundedCornerShape(9.dp))
        .background(if (selected) colors.onSurface.copy(alpha = 0.07f) else Color.Transparent)
        .selectable(selected, role = Role.Tab, onClick = open).padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Avatar(friend, 28)
        Text(friend.name, color = if (selected) colors.onSurface else colors.onSurfaceVariant,
            fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun SignedIn(state: FlintState, model: FlintModel, setDrawerEdge: (Boolean) -> Unit) {
    val scope = rememberCoroutineScope()
    val drawer = remember(scope) { FlintDrawerState(scope) }
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val hideKeyboard = remember(focus, keyboard) {
        {
            focus.clearFocus()
            keyboard?.hide()
            Unit
        }
    }
    var start by rememberSaveable { mutableStateOf(false) }
    var callFullscreen by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(state.call) { if (state.call == null) callFullscreen = false }
    val pageState = rememberSaveableStateHolder()
    val snackbar = remember { SnackbarHostState() }
    val share = state.share
    LaunchedEffect(share) {
        if (share != null) {
            start = false
            drawer.settle(false)
            hideKeyboard()
        }
    }
    SideEffect { setDrawerEdge(share == null && !drawer.open && state.media == null) }
    DisposableEffect(Unit) { onDispose { setDrawerEdge(false) } }
    LaunchedEffect(state.notice) {
        if (state.notice.isNotBlank()) {
            snackbar.showSnackbar(state.notice)
            model.clearNotice()
        }
    }
    BackHandler(drawer.open || state.page != Page.Home || state.media != null || state.call != null) {
        when {
            drawer.open -> drawer.settle(false)
            state.media != null -> model.closeMedia()
            state.page.isChatDetail -> model.page(Page.Chats)
            state.page != Page.Home -> model.page(Page.Home)
            // Back inside a call must not finish the activity and silently drop it.
        }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val drawerWidth = minOf(288.dp, (maxWidth - 48.dp).coerceAtLeast(0.dp))
        val drawerPixels = with(LocalDensity.current) { drawerWidth.toPx() }
        Column(Modifier.fillMaxSize().drawerSwipe(drawer, drawerPixels, hideKeyboard)) {
            if (!callFullscreen) Toolbar(state, drawer.open, toggle = {
                if (!drawer.open) hideKeyboard()
                drawer.settle(!drawer.open)
            }, navigate = model::page)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                FlintDrawer(drawer, drawerPixels, drawer = {
                    DrawerSheet(state, drawerWidth, navigate = { page ->
                        model.page(page)
                        drawer.settle(false)
                    }, openChat = { friend ->
                        drawer.settle(false)
                        model.openConversation(friend)
                    })
                }) {
                    Scaffold(
                        modifier = Modifier.imePadding(),
                        containerColor = MaterialTheme.colorScheme.background,
                        contentWindowInsets = WindowInsets(0, 0, 0, 0),
                        snackbarHost = { SnackbarHost(snackbar) }
                    ) { padding ->
                        AnimatedContent(state.page, Modifier.fillMaxSize().padding(padding),
                            transitionSpec = { fadeIn(tween(110)) togetherWith fadeOut(tween(75)) },
                            label = "page") { page ->
                            pageState.SaveableStateProvider(page) {
                                when (page) {
                                    Page.Home -> HomeScreen(state, model, { start = true }, callFullscreen) { callFullscreen = it }
                                    Page.Chats -> ChatScreen(state, model)
                                    Page.Settings -> SettingsScreen(state, model)
                                    Page.Updates -> UpdatesScreen()
                                    Page.Profile -> ProfileScreen(state, model)
                                    Page.AddFriend -> AddFriendScreen(state, model)
                                    Page.SearchMessages -> MessageSearchScreen(state, model)
                                    Page.SharedMedia -> SharedMediaScreen(state, model)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if (share != null) key(share) {
        SharePicker(share, state, model)
    }
    if (start && share == null) CallPicker(state, { start = false }) {
        start = false
        model.startCall(it)
    }
    state.incoming?.let { invite ->
        LaunchedEffect(invite.id, invite.expiresAt) {
            val deadline = runCatching { java.time.Instant.parse(invite.expiresAt) }.getOrNull() ?: return@LaunchedEffect
            val wait = deadline.toEpochMilli() - System.currentTimeMillis()
            if (wait > 0) delay(wait)
            model.expireInvitation(invite.id)
        }
        val caller = state.conversations.firstOrNull { it.id == invite.conversation }?.person?.name ?: "Incoming call"
        AlertDialog(onDismissRequest = { model.answer(false) }, title = { Text(caller) },
            text = { Text("Voice or video call") },
            confirmButton = { Button({ model.answer(true) }) { Text("Answer") } },
            dismissButton = { TextButton({ model.answer(false) }) { Text("Decline") } })
    }
    state.media?.let { MediaViewer(it, model) }
}
