package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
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
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.apod9875.homeagents.Chat
import io.github.apod9875.homeagents.ChatKind
import io.github.apod9875.homeagents.Home
import io.github.apod9875.homeagents.MemberKind
import io.github.apod9875.homeagents.MemberRef
import io.github.apod9875.homeagents.Message
import io.github.apod9875.homeagents.title
import io.github.apod9875.homeagents.whenIn

private fun preview(message: Message, me: String, group: Boolean): String {
    if (message.recalled) return "Message recalled"
    val words = message.text
        .replace(Regex("[#*_`>~]+"), "")
        .replace(Regex("\\s+"), " ")
        .trim()
        .ifEmpty { message.attachments.joinToString(", ") { it.name } }
    return when {
        message.sender.id == me -> "You: $words"
        group -> "${message.sender.name}: $words"
        else -> words
    }
}

@Composable
internal fun ChatsScreen(home: Home, me: String, onOpen: (String) -> Unit) {
    val chats = home.chats.shown()
    var query by remember { mutableStateOf("") }
    var adding by remember { mutableStateOf(false) }

    Column(Modifier.fillMaxSize()) {
        TopBar("Chats", actions = { IconBtn(Icons.Plus, "New chat", { adding = true }) })
        if (chats != null && chats.isNotEmpty()) {
            Box(Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
                InputField(query, { query = it }, placeholder = "Search chats")
            }
        }
        if (chats == null) {
            Loading()
        } else {
            val term = query.trim()
            val shown = if (term.isEmpty()) chats else chats.filter { it.title(me).contains(term, ignoreCase = true) }
            if (chats.isEmpty()) {
                Empty("No chats yet", "Connect an agent or add a friend, then start a chat.")
            } else if (shown.isEmpty()) {
                Empty("No chats match", "Nothing here is called “$term”.")
            } else {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(bottom = 8.dp)) {
                    items(shown, key = { it.id }) { chat -> ChatRow(chat, me, onOpen) }
                }
            }
        }
    }

    if (adding) NewChat(home, onClose = { adding = false }, onStarted = { adding = false; onOpen(it) })
}

@Composable
private fun ChatRow(chat: Chat, me: String, onOpen: (String) -> Unit) {
    val c = Palette.colors
    val others = chat.members.filter { it.id != me }
    val last = chat.lastMessage
    Row(
        Modifier.fillMaxWidth().clickable { onOpen(chat.id) }.padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Faces(others, size = 44.dp)
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(chat.title(me), Modifier.weight(1f), color = c.ink, fontSize = 16.sp, fontWeight = FontWeight.W700, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (last != null) Text(whenIn(last.createdAt), color = c.inkSoft, fontSize = 12.sp)
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    last?.let { preview(it, me, chat.kind == ChatKind.GROUP) } ?: "No messages yet",
                    Modifier.weight(1f), color = c.inkSoft, style = Soft, maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
                if (chat.openRequests > 0) Pending(chat.openRequests)
                Count(chat.unread)
            }
        }
    }
}

@Composable
private fun Pending(n: Int) {
    val c = Palette.colors
    Text(
        "$n pending",
        Modifier.clip(RoundedCornerShape(RoundSmall)).background(c.chosen).padding(horizontal = 7.dp, vertical = 2.dp),
        color = c.accentDeep, fontSize = 12.sp, fontWeight = FontWeight.W600,
    )
}

@Composable
private fun NewChat(home: Home, onClose: () -> Unit, onStarted: (String) -> Unit) {
    val agents = home.agents.shown().orEmpty().filter { it.connected }
    val friends = home.friends.shown().orEmpty()
    val chosen = remember { mutableStateListOf<MemberRef>() }
    var name by remember { mutableStateOf("") }
    val act = rememberAction()

    Sheet("New chat", onClose) {
        if (agents.isEmpty() && friends.isEmpty()) {
            Empty("Nobody to chat with yet", "Connect an agent or add a friend first.")
            return@Sheet
        }
        if (agents.isNotEmpty()) FieldLabel("Your agents")
        for (agent in agents) {
            val ref = MemberRef(MemberKind.AGENT, agent.id)
            Pick(agent.id, agent.name, chosen.contains(ref)) { on -> if (on) chosen.add(ref) else chosen.remove(ref) }
        }
        if (friends.isNotEmpty()) FieldLabel("Friends")
        for (friend in friends) {
            val ref = MemberRef(MemberKind.PERSON, friend.id)
            Pick(friend.id, friend.name, chosen.contains(ref)) { on -> if (on) chosen.add(ref) else chosen.remove(ref) }
        }
        if (chosen.size > 1) {
            FieldLabel("Group name")
            InputField(name, { name = it }, placeholder = "What's this group about?")
        }
        Problem(act.error)
        Btn(
            "Start chat",
            {
                act.run(onDone = {}) {
                    val group = chosen.size > 1
                    val chat = home.startChat(chosen.toList(), if (group) name.trim().ifEmpty { "New group" } else null)
                    onStarted(chat.id)
                }
            },
            look = Look.Main,
            busy = act.busy,
            enabled = chosen.isNotEmpty(),
        )
    }
}

@Composable
private fun Pick(id: String, name: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    val c = Palette.colors
    Row(
        Modifier.fillMaxWidth().clickable { onChange(!checked) }.padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Checkbox(checked = checked, onCheckedChange = onChange)
        Face(id, name, size = 30.dp)
        Text(name, color = c.ink, style = Body)
    }
}
