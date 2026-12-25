package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.apod9875.homeagents.ApiKey
import io.github.apod9875.homeagents.CreatedApiKey
import io.github.apod9875.homeagents.Device
import io.github.apod9875.homeagents.Home
import io.github.apod9875.homeagents.Session
import io.github.apod9875.homeagents.whenIn

private val KEY_SCOPES = listOf(
    "chats:read" to "Read chats",
    "chats:write" to "Send messages and change chats",
    "agents:read" to "See your agents",
    "agents:write" to "Connect and change agents",
)

@Composable
internal fun SettingsScreen(home: Home, session: Session) {
    val c = Palette.colors
    val account by home.account.collectAsStateWithLifecycle()
    val server by session.server.collectAsStateWithLifecycle()
    var name by remember(account.name) { mutableStateOf(account.name) }
    var address by remember(server) { mutableStateOf(server) }
    val nameAct = rememberAction()
    val serverAct = rememberAction()
    var linking by remember { mutableStateOf(false) }
    var newKey by remember { mutableStateOf(false) }
    var newRecovery by remember { mutableStateOf(false) }

    Column(Modifier.fillMaxSize()) {
        TopBar("Settings")
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            FieldLabel("Your name")
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { InputField(name, { name = it }) }
                Btn("Save", { nameAct.run { home.rename(name.trim()) } }, look = Look.Main, busy = nameAct.busy, enabled = name.isNotBlank() && name != account.name)
            }
            Problem(nameAct.error)

            Divider()
            FieldLabel("Devices")
            val devices = home.devices.shown()
            if (devices == null) Text("Loading…", color = c.inkSoft, style = Soft)
            else for (device in devices) DeviceRow(home, device)
            Btn("Link another device", { linking = true }, icon = Icons.Plus)

            Divider()
            FieldLabel("Recovery key")
            Text(
                if (account.hasRecoveryKey) "You have a recovery key. It's the only way back if every device is lost."
                else "You have no recovery key yet. It's the only way back if every device is lost.",
                color = c.inkSoft, style = Soft,
            )
            Btn("Show a new recovery key", { newRecovery = true })

            Divider()
            FieldLabel("API keys")
            val keys = home.apiKeys.shown()
            if (keys == null) Text("Loading…", color = c.inkSoft, style = Soft)
            else if (keys.isEmpty()) Text("No keys yet. Keys let scripts and integrations reach your account.", color = c.inkSoft, style = Soft)
            else for (key in keys) KeyRow(home, key)
            Btn("New key", { newKey = true }, icon = Icons.Plus)

            Divider()
            FieldLabel("Server address")
            InputField(address, { address = it }, placeholder = Session.DEFAULT_SERVER)
            Btn("Use this server", { serverAct.run { session.use(address) } }, busy = serverAct.busy, enabled = address.trim() != server)
            Problem(serverAct.error)
        }
    }

    if (linking) LinkSheet(home) { linking = false }
    if (newKey) KeySheet(home) { newKey = false }
    if (newRecovery) RecoverySheet(home) { newRecovery = false }
}

@Composable
private fun Divider() {
    HorizontalDivider(Modifier.padding(vertical = 4.dp), color = Palette.colors.line)
}

@Composable
private fun DeviceRow(home: Home, device: Device) {
    val c = Palette.colors
    var removing by remember { mutableStateOf(false) }
    val act = rememberAction()
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(device.name, color = c.ink, fontWeight = FontWeight.W600)
            Text(
                if (device.current) "This device" else device.lastSeenAt?.let { "Last seen ${whenIn(it)}" } ?: "New",
                color = c.inkSoft, style = Soft,
            )
        }
        if (!device.current) Btn("Remove", { removing = true }, look = Look.Quiet)
    }
    if (removing) {
        Confirm(
            title = "Remove ${device.name}?",
            message = "That device loses access to this account.",
            action = "Remove",
            busy = act.busy,
            error = act.error,
            onClose = { removing = false },
            onConfirm = { act.run(onDone = { removing = false }) { home.remove(device) } },
        )
    }
}

@Composable
private fun KeyRow(home: Home, key: ApiKey) {
    val c = Palette.colors
    var revoking by remember { mutableStateOf(false) }
    val act = rememberAction()
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(key.name, color = c.ink, fontWeight = FontWeight.W600)
            Text(key.scopes.joinToString(", "), color = c.inkSoft, style = Soft)
        }
        Btn("Revoke", { revoking = true }, look = Look.Quiet)
    }
    if (revoking) {
        Confirm(
            title = "Revoke ${key.name}?",
            message = "Anything using this key stops working at once.",
            action = "Revoke",
            busy = act.busy,
            error = act.error,
            onClose = { revoking = false },
            onConfirm = { act.run(onDone = { revoking = false }) { home.revoke(key) } },
        )
    }
}

@Composable
private fun LinkSheet(home: Home, onClose: () -> Unit) {
    val c = Palette.colors
    var code by remember { mutableStateOf<String?>(null) }
    val act = rememberAction()
    androidx.compose.runtime.LaunchedEffect(Unit) { act.run { code = home.newLinkCode().code } }
    Sheet("Link another device", onClose) {
        val made = code
        if (made == null) {
            if (act.error != null) Problem(act.error) else Text("Making a code…", color = c.inkSoft, style = Body)
        } else {
            Text("Enter this code on the other device within 10 minutes.", color = c.inkSoft, style = Body)
            Text(made, color = c.ink, fontSize = 26.sp, fontWeight = FontWeight.W700)
        }
    }
}

@Composable
private fun RecoverySheet(home: Home, onClose: () -> Unit) {
    val c = Palette.colors
    var key by remember { mutableStateOf<String?>(null) }
    var made by remember { mutableStateOf(false) }
    val act = rememberAction()
    val copy = rememberClip()

    Sheet("Recovery key", onClose) {
        val secret = key
        if (secret == null) {
            Text("A new recovery key replaces any earlier one. Save it somewhere safe — it's shown only once.", color = c.inkSoft, style = Body)
            Problem(act.error)
            Btn("Show a new recovery key", { if (!made) { made = true; act.run { key = home.newRecoveryKey() } } }, look = Look.Main, busy = act.busy)
        } else {
            Text("Save this. It's the only way back if every device is lost.", color = c.inkSoft, style = Body)
            Text(
                secret,
                Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.side).border(1.dp, c.line, RoundedCornerShape(RoundSmall)).padding(12.dp),
                color = c.ink, fontWeight = FontWeight.W600,
            )
            Btn("Copy", { copy(secret) }, look = Look.Main, icon = Icons.Copy)
        }
    }
}

@Composable
private fun KeySheet(home: Home, onClose: () -> Unit) {
    val c = Palette.colors
    var name by remember { mutableStateOf("") }
    val scopes = remember { mutableStateListOf("chats:read") }
    var made by remember { mutableStateOf<CreatedApiKey?>(null) }
    val act = rememberAction()
    val copy = rememberClip()

    Sheet("New API key", onClose) {
        val result = made
        if (result == null) {
            FieldLabel("Name")
            InputField(name, { name = it }, placeholder = "What's it for?")
            FieldLabel("What it can do")
            for ((value, label) in KEY_SCOPES) {
                Row(
                    Modifier.fillMaxWidth().clickable { if (scopes.contains(value)) scopes.remove(value) else scopes.add(value) }.padding(vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Checkbox(checked = scopes.contains(value), onCheckedChange = { on -> if (on) scopes.add(value) else scopes.remove(value) })
                    Text(label, color = c.ink, style = Body)
                }
            }
            Problem(act.error)
            Btn("Create key", { act.run { made = home.createApiKey(name.trim(), scopes.toList()) } }, look = Look.Main, busy = act.busy, enabled = name.isNotBlank() && scopes.isNotEmpty())
        } else {
            Text("Copy this secret now. It's shown only once.", color = c.inkSoft, style = Body)
            Text(
                result.secret,
                Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.side).border(1.dp, c.line, RoundedCornerShape(RoundSmall)).padding(12.dp),
                color = c.ink, fontWeight = FontWeight.W600,
            )
            Btn("Copy", { copy(result.secret) }, look = Look.Main, icon = Icons.Copy)
        }
    }
}
