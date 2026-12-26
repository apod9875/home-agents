package io.github.apod9875.homeagents.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.apod9875.homeagents.Session

internal enum class Tab(val label: String, val icon: ImageVector) {
    CHATS("Chats", Icons.Chats),
    AGENTS("Agents", Icons.Agents),
    FRIENDS("Friends", Icons.Friends),
    SETTINGS("Settings", Icons.Settings),
}

@Composable
internal fun App(session: Session) {
    val state by session.state.collectAsStateWithLifecycle()
    Box(Modifier.fillMaxSize().background(Palette.colors.ground)) {
        when (val now = state) {
            is Session.State.Opening -> Loading()
            is Session.State.Failed -> CannotOpen(now.failure, session)
            is Session.State.Open -> MainScaffold(now.home, session)
        }
    }
}

@Composable
private fun MainScaffold(home: io.github.apod9875.homeagents.Home, session: Session) {
    var tab by rememberSaveable { mutableStateOf(Tab.CHATS) }
    var openChat by rememberSaveable { mutableStateOf<String?>(null) }
    val me = home.account.collectAsStateWithLifecycle().value.id
    val requests = home.friendRequests.shown()?.incoming?.size ?: 0
    val inChat = tab == Tab.CHATS && openChat != null

    if (inChat) BackHandler { openChat = null }

    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f).fillMaxWidth()) {
            when {
                inChat -> ChatScreen(home, openChat!!, me, onBack = { openChat = null })
                tab == Tab.CHATS -> ChatsScreen(home, me, onOpen = { openChat = it })
                tab == Tab.AGENTS -> AgentsScreen(home)
                tab == Tab.FRIENDS -> FriendsScreen(home, me)
                tab == Tab.SETTINGS -> SettingsScreen(home, session)
            }
        }
        if (!inChat) BottomBar(tab, requests) { tab = it }
    }
}

@Composable
private fun BottomBar(current: Tab, requests: Int, onSelect: (Tab) -> Unit) {
    val c = Palette.colors
    HorizontalDivider(color = c.line)
    Row(Modifier.fillMaxWidth().background(c.bar).navigationBarsPadding().height(58.dp)) {
        for (tab in Tab.entries) {
            val selected = tab == current
            val tint = if (selected) c.onBar else c.onBar.copy(alpha = 0.6f)
            Column(
                Modifier.weight(1f).fillMaxHeight().clickable { onSelect(tab) },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Box {
                    Icon(tab.icon, tab.label, Modifier.size(22.dp), tint = tint)
                    if (tab == Tab.FRIENDS && requests > 0) {
                        Box(Modifier.align(Alignment.TopEnd).padding(start = 12.dp)) { Count(requests) }
                    }
                }
                Spacer(Modifier.height(2.dp))
                Text(tab.label, color = tint, fontSize = 11.sp, fontWeight = if (selected) FontWeight.W700 else FontWeight.W500)
            }
        }
    }
}

/** A plain top bar: a title, an optional back arrow, a leading picture, and trailing actions. */
@Composable
internal fun TopBar(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    back: (() -> Unit)? = null,
    leading: @Composable (() -> Unit)? = null,
    actions: @Composable RowScope.() -> Unit = {},
) {
    val c = Palette.colors
    Column(modifier.fillMaxWidth().background(c.ground)) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 58.dp).padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (back != null) IconBtn(Icons.Back, "Back", back)
            if (leading != null) {
                Spacer(Modifier.width(4.dp))
                leading()
            }
            Column(Modifier.weight(1f).padding(horizontal = 10.dp)) {
                Text(title, color = c.ink, fontSize = 20.sp, fontWeight = FontWeight.W700, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (subtitle != null) {
                    Text(subtitle, color = c.inkSoft, style = Soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
            actions()
        }
        HorizontalDivider(color = c.line)
    }
}

@Composable
private fun CannotOpen(failure: io.github.apod9875.homeagents.Failure, session: Session) {
    val c = Palette.colors
    val server by session.server.collectAsStateWithLifecycle()
    var address by remember(server) { mutableStateOf(server) }
    var key by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    val act = rememberAction()
    val removed = failure.isUnauthorized

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Spacer(Modifier.height(24.dp))
        Text(
            if (removed) "This device was removed" else "Can't reach your server",
            color = c.ink, fontSize = 22.sp, fontWeight = FontWeight.W700,
        )
        Text(
            if (removed) "It no longer has access to its account. Bring the account back, or start again with an empty one."
            else "Home Agents needs its server to be running. Check the address, or try again.",
            color = c.inkSoft, style = Body,
        )
        Problem(act.error ?: failure)

        if (removed) {
            FieldLabel("Recovery key")
            InputField(key, { key = it }, placeholder = "Paste your recovery key")
            Btn("Bring the account back", { act.run { session.recover(key.trim()) } }, look = Look.Main, busy = act.busy, enabled = key.isNotBlank())
            FieldLabel("Or a link code from another device")
            InputField(code, { code = it }, placeholder = "XXXX-XXXX")
            Btn("Link this device", { act.run { session.link(code.trim()) } }, enabled = code.isNotBlank())
            Btn("Start with an empty account", { act.run { session.startOver() } }, look = Look.Quiet, busy = act.busy)
        } else {
            FieldLabel("Server address")
            InputField(address, { address = it }, placeholder = Session.DEFAULT_SERVER)
            Btn("Use this server", { act.run { session.use(address) } }, look = Look.Main, busy = act.busy)
            Btn("Try again", { act.run { session.open() } })
        }
    }
}
