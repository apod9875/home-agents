package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.apod9875.homeagents.Agent
import io.github.apod9875.homeagents.Home
import io.github.apod9875.homeagents.PairingCode
import io.github.apod9875.homeagents.kindName

@Composable
internal fun AgentsScreen(home: Home) {
    val agents = home.agents.shown()
    var connecting by remember { mutableStateOf(false) }
    var open by remember { mutableStateOf<Agent?>(null) }

    Column(Modifier.fillMaxSize()) {
        TopBar("Agents", actions = { Btn("Connect", { connecting = true }, look = Look.Main, icon = Icons.Plus) })
        when {
            agents == null -> Loading()
            agents.isEmpty() -> FirstAgent { connecting = true }
            else -> LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                items(agents, key = { it.id }) { agent -> AgentCard(agent) { open = agent } }
            }
        }
    }

    if (connecting) ConnectSheet(home) { connecting = false }
    open?.let { agent -> AgentSheet(home, agent, onClose = { open = null }) }
}

@Composable
private fun FirstAgent(onConnect: () -> Unit) {
    val c = Palette.colors
    Column(Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 48.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Connect your first agent", color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.W700)
        Text(
            "Copy one setup message to Claude Code, Codex, Gemini or any agent that can call an API, run a command, or use MCP.",
            color = c.inkSoft, style = Body,
        )
        Btn("Connect an agent", onConnect, look = Look.Main, icon = Icons.Plus)
    }
}

@Composable
private fun AgentCard(agent: Agent, onClick: () -> Unit) {
    val c = Palette.colors
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Round)).background(c.raised)
            .border(1.dp, c.line, RoundedCornerShape(Round)).clickable(onClick = onClick).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Face(agent.id, agent.name, size = 44.dp)
        Column(Modifier.weight(1f)) {
            Text(agent.name, color = c.ink, fontWeight = FontWeight.W700, fontSize = 16.sp)
            Text(agent.intro.ifBlank { kindName(agent.kind) }, color = c.inkSoft, style = Soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Column(horizontalAlignment = Alignment.End) {
            Text(kindName(agent.kind), color = c.ink, fontSize = 13.sp)
            Text(if (agent.connected) "Active now" else "Not connected", color = if (agent.connected) c.good else c.inkSoft, fontSize = 12.sp)
        }
    }
}

@Composable
private fun ConnectSheet(home: Home, onClose: () -> Unit) {
    val c = Palette.colors
    var code by remember { mutableStateOf<PairingCode?>(null) }
    val act = rememberAction()
    val copy = rememberClip()

    LaunchedEffect(Unit) { act.run { code = home.newPairingCode() } }

    Sheet("Connect an agent", onClose) {
        val made = code
        if (made == null) {
            if (act.error != null) Problem(act.error) else Text("Making a code…", color = c.inkSoft, style = Body)
        } else {
            Text("Copy this message and give it to your agent. The code works for 24 hours and up to ${made.maxAgents} agents.", color = c.inkSoft, style = Body)
            Text(
                made.message,
                Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.side).border(1.dp, c.line, RoundedCornerShape(RoundSmall)).padding(12.dp),
                color = c.ink, style = Body,
            )
            Btn("Copy message", { copy(made.message) }, look = Look.Main, icon = Icons.Copy)
        }
    }
}

@Composable
private fun AgentSheet(home: Home, agent: Agent, onClose: () -> Unit) {
    val c = Palette.colors
    var name by remember { mutableStateOf(agent.name) }
    var intro by remember { mutableStateOf(agent.intro) }
    var removing by remember { mutableStateOf(false) }
    val act = rememberAction()

    Sheet(agent.name, onClose) {
        FieldLabel("Name")
        InputField(name, { name = it })
        FieldLabel("Introduction")
        InputField(intro, { intro = it }, singleLine = false, minLines = 2)
        Text(if (agent.connected) "Active now" else "Not connected", color = if (agent.connected) c.good else c.inkSoft, style = Soft)
        Problem(act.error)
        Btn("Save", { act.run(onDone = onClose) { home.change(agent, name.trim(), intro.trim()) } }, look = Look.Main, busy = act.busy)
        if (agent.connected) {
            Btn("Disconnect", { act.run(onDone = onClose) { home.disconnect(agent) } })
        }
        Btn("Remove agent", { removing = true }, look = Look.Danger, icon = Icons.Trash)
    }

    if (removing) {
        Confirm(
            title = "Remove ${agent.name}?",
            message = "It's taken out of your agents and every chat. This can't be undone.",
            action = "Remove agent",
            busy = act.busy,
            error = act.error,
            onClose = { removing = false },
            onConfirm = { act.run(onDone = { removing = false; onClose() }) { home.remove(agent) } },
        )
    }
}
