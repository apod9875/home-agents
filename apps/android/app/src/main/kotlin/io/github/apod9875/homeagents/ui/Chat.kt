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
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.apod9875.homeagents.Attachment
import io.github.apod9875.homeagents.Chat
import io.github.apod9875.homeagents.ChatKind
import io.github.apod9875.homeagents.Draft
import io.github.apod9875.homeagents.Home
import io.github.apod9875.homeagents.MemberKind
import io.github.apod9875.homeagents.Mention
import io.github.apod9875.homeagents.Message
import io.github.apod9875.homeagents.Ticket
import io.github.apod9875.homeagents.TicketStatus
import io.github.apod9875.homeagents.clock
import io.github.apod9875.homeagents.day
import io.github.apod9875.homeagents.sizeText
import io.github.apod9875.homeagents.title
import io.github.apod9875.homeagents.whoAnswers
import kotlinx.coroutines.launch

@Composable
internal fun ChatScreen(home: Home, chatId: String, me: String, onBack: () -> Unit) {
    val c = Palette.colors
    val chat = home.chats.shown()?.find { it.id == chatId }
    val convo = remember(chatId) { home.conversation(chatId) }
    val messages by convo.messages.collectAsStateWithLifecycle()
    val problem by convo.failure.collectAsStateWithLifecycle()
    var details by remember { mutableStateOf(false) }
    var replyTo by remember(chatId) { mutableStateOf<Message?>(null) }

    LaunchedEffect(chatId) { convo.refresh(); convo.work.refresh() }
    LaunchedEffect(messages?.lastOrNull()?.id) {
        messages?.lastOrNull()?.let { runCatching { convo.markRead(it.seq) } }
    }

    Column(Modifier.fillMaxSize().imePadding()) {
        TopBar(
            title = chat?.title(me) ?: "Chat",
            subtitle = chat?.let { subtitle(it, me) },
            back = onBack,
            actions = { if (chat != null && chat.kind == ChatKind.GROUP) IconBtn(Icons.Details, "Details", { details = true }) },
        )
        if (chat != null) WorkRail(home, chatId)
        Box(Modifier.weight(1f).fillMaxWidth()) {
            when {
                messages == null && problem != null -> Problem(problem, Modifier.padding(16.dp))
                messages == null -> Loading()
                messages!!.isEmpty() -> Empty("No messages yet", chat?.whoAnswers)
                else -> Thread(messages!!, me, chat?.kind == ChatKind.GROUP, onReply = { replyTo = it }, convo = convo)
            }
        }
        if (chat != null) {
            Composer(chat, me, replyTo, onClearReply = { replyTo = null }, convo = convo, home = home)
        }
    }

    if (details && chat != null) GroupDetails(home, chat, me, onClose = { details = false }, onLeft = { details = false; onBack() })
}

private fun subtitle(chat: Chat, me: String): String {
    if (chat.kind == ChatKind.DIRECT) return chat.members.filter { it.id != me }.joinToString(", ") { it.name }
    val count = chat.members.size
    val style = when (chat.style) {
        is io.github.apod9875.homeagents.WorkStyle.Coordinator -> "Lead"
        is io.github.apod9875.homeagents.WorkStyle.MakerReviewer -> "Do and check"
        is io.github.apod9875.homeagents.WorkStyle.Relay -> "Relay"
        io.github.apod9875.homeagents.WorkStyle.RoundTable -> "Everyone"
        is io.github.apod9875.homeagents.WorkStyle.Custom -> "Custom"
        io.github.apod9875.homeagents.WorkStyle.OnCall -> "On call"
    }
    return "$style · $count members"
}

@Composable
private fun WorkRail(home: Home, chatId: String) {
    val c = Palette.colors
    val convo = remember(chatId) { home.conversation(chatId) }
    val tickets = convo.work.shown().orEmpty()
    if (tickets.isEmpty()) return
    val order = listOf(TicketStatus.WAITING, TicketStatus.WORKING, TicketStatus.DONE)
    val sorted = tickets.sortedBy { order.indexOf(it.status) }
    LazyRow(
        Modifier.fillMaxWidth().background(c.ground),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(sorted, key = { it.agent.id }) { ticket -> Slip(ticket) }
    }
}

@Composable
private fun Slip(ticket: Ticket) {
    val c = Palette.colors
    val (icon, word) = when (ticket.status) {
        TicketStatus.WAITING -> Icons.Waiting to "Waiting"
        TicketStatus.WORKING -> Icons.Working to "Working"
        TicketStatus.DONE -> Icons.Check to "Done"
    }
    Row(
        Modifier.widthIn(max = 220.dp).clip(RoundedCornerShape(RoundSmall)).background(c.side)
            .border(1.dp, c.line, RoundedCornerShape(RoundSmall)).padding(8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Face(ticket.agent, size = 28.dp)
        Column {
            Text(ticket.agent.name, color = c.ink, fontWeight = FontWeight.W600, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Icon(icon, null, Modifier.size(13.dp), tint = c.inkSoft)
                Text(word, color = c.inkSoft, fontSize = 12.sp)
            }
        }
    }
}

@Composable
private fun Thread(
    messages: List<Message>,
    me: String,
    group: Boolean,
    onReply: (Message) -> Unit,
    convo: io.github.apod9875.homeagents.Conversation,
) {
    val state = rememberLazyListState()
    LaunchedEffect(messages.size) {
        if (messages.isNotEmpty()) state.animateScrollToItem(messages.size - 1)
    }
    LazyColumn(
        Modifier.fillMaxSize(),
        state = state,
        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        items(messages.size, key = { messages[it].id }) { index ->
            val message = messages[index]
            val previous = messages.getOrNull(index - 1)
            val newDay = previous == null || day(previous.createdAt) != day(message.createdAt)
            val fresh = newDay || previous?.sender?.id != message.sender.id
            if (newDay) DayMark(day(message.createdAt))
            Bubble(message, me, group, fresh, onReply, convo)
        }
    }
}

@Composable
private fun DayMark(text: String) {
    val c = Palette.colors
    Box(Modifier.fillMaxWidth().padding(vertical = 8.dp), contentAlignment = Alignment.Center) {
        Text(text, color = c.inkSoft, fontSize = 12.sp, fontWeight = FontWeight.W600)
    }
}

@Composable
private fun Bubble(
    message: Message,
    me: String,
    group: Boolean,
    fresh: Boolean,
    onReply: (Message) -> Unit,
    convo: io.github.apod9875.homeagents.Conversation,
) {
    val c = Palette.colors
    val mine = message.sender.id == me
    var menu by remember { mutableStateOf(false) }
    var recalling by remember { mutableStateOf(false) }
    val act = rememberAction()

    Column(Modifier.fillMaxWidth().padding(top = if (fresh) 8.dp else 1.dp)) {
        if (fresh && !mine) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Face(message.sender, size = 26.dp)
                Text(message.sender.name, color = c.ink, fontWeight = FontWeight.W700, fontSize = 13.sp)
                if (message.sender.type == MemberKind.AGENT) Text("Agent", color = c.inkSoft, fontSize = 12.sp)
                Text(clock(message.createdAt), color = c.inkSoft, fontSize = 12.sp)
            }
        }
        if (fresh && mine) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                Text("You  ${clock(message.createdAt)}", color = c.inkSoft, fontSize = 12.sp)
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = if (mine) Arrangement.End else Arrangement.Start) {
            Box(
                Modifier
                    .padding(start = if (mine) 0.dp else 32.dp)
                    .widthIn(max = 300.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (mine) c.mine else c.bubble)
                    .clickable { menu = true }
                    .padding(horizontal = 11.dp, vertical = 7.dp),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (message.recalled) {
                        Text("Message recalled", color = if (mine) c.onMine.copy(alpha = 0.8f) else c.inkSoft, fontStyle = androidx.compose.ui.text.font.FontStyle.Italic, style = Body)
                    } else {
                        if (message.text.isNotBlank()) {
                            Text(message.text, color = if (mine) c.onMine else c.ink, style = Body)
                        }
                        for (file in message.attachments) FileChip(file, mine)
                    }
                }
                DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    DropdownMenuItem(text = { Text("Reply") }, onClick = { menu = false; onReply(message) })
                    if (mine && !message.recalled) {
                        DropdownMenuItem(text = { Text("Recall") }, onClick = { menu = false; recalling = true })
                    }
                }
            }
        }
    }

    if (recalling) {
        Confirm(
            title = "Recall this message?",
            message = "It disappears for everyone. An agent may have read it already.",
            action = "Recall",
            busy = act.busy,
            error = act.error,
            onClose = { recalling = false },
            onConfirm = { act.run(onDone = { recalling = false }) { convo.recall(message) } },
        )
    }
}

@Composable
private fun FileChip(file: Attachment, mine: Boolean) {
    val c = Palette.colors
    Row(
        Modifier.clip(RoundedCornerShape(RoundSmall)).background(c.raised)
            .border(1.dp, c.line, RoundedCornerShape(RoundSmall)).padding(horizontal = 9.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(Icons.File, null, Modifier.size(18.dp), tint = c.inkSoft)
        Text(file.name, color = c.ink, style = Soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(sizeText(file.size), color = c.inkSoft, fontSize = 12.sp)
    }
}

@Composable
private fun Composer(
    chat: Chat,
    me: String,
    replyTo: Message?,
    onClearReply: () -> Unit,
    convo: io.github.apod9875.homeagents.Conversation,
    home: Home,
) {
    val c = Palette.colors
    var field by remember { mutableStateOf(TextFieldValue("")) }
    val attached = remember { mutableStateListOf<Attachment>() }
    val act = rememberAction()
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current

    val picker = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.GetMultipleContents(),
    ) { uris ->
        for (uri in uris) scope.launch {
            runCatching {
                val name = fileName(context, uri)
                val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return@runCatching
                val mime = context.contentResolver.getType(uri) ?: "application/octet-stream"
                attached.add(home.client.upload(bytes, name, mime))
            }
        }
    }

    val mention = Mention.before(field.selection.start, field.text)
    val suggestions = mention?.matches(chat.members, me).orEmpty().take(6)

    fun send() {
        val text = field.text.trim()
        if (text.isEmpty() && attached.isEmpty()) return
        val mentions = chat.members.filter { m -> Regex("(^|\\s)@${Regex.escape(m.name)}(\\s|$)").containsMatchIn(" ${field.text} ") }.map { it.ref }
        act.run(onDone = {
            field = TextFieldValue("")
            attached.clear()
            onClearReply()
        }) {
            convo.send(Draft(text = text, attachments = attached.map { it.id }, replyTo = replyTo?.id, mentions = mentions))
        }
    }

    Column(Modifier.fillMaxWidth().background(c.ground).navigationBarsPadding().padding(horizontal = 10.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (suggestions.isNotEmpty()) {
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.raised).border(1.dp, c.line, RoundedCornerShape(RoundSmall))) {
                for (member in suggestions) {
                    Row(
                        Modifier.fillMaxWidth().clickable {
                            val before = field.text.take(mention!!.start)
                            val after = field.text.substring(field.selection.start)
                            val inserted = "$before@${member.name} $after"
                            field = TextFieldValue(inserted, TextRange(before.length + member.name.length + 2))
                        }.padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Face(member, size = 24.dp)
                        Text(member.name, color = c.ink, style = Body)
                    }
                }
            }
        }
        if (replyTo != null) {
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.hover).padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Replying to ${replyTo.sender.name}", Modifier.weight(1f), color = c.inkSoft, style = Soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                IconBtn(Icons.Close, "Stop replying", onClearReply, Modifier.size(28.dp))
            }
        }
        if (attached.isNotEmpty()) {
            LazyRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                items(attached, key = { it.id }) { file ->
                    Row(Modifier.clip(RoundedCornerShape(RoundSmall)).background(c.hover).padding(start = 9.dp, end = 2.dp, top = 4.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(file.name, color = c.ink, style = Soft, maxLines = 1)
                        IconBtn(Icons.Close, "Remove", { attached.remove(file) }, Modifier.size(26.dp))
                    }
                }
            }
        }
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(Round)).background(c.raised).border(1.dp, c.fieldLine, RoundedCornerShape(Round)).padding(4.dp),
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            IconBtn(Icons.Attach, "Attach a file", { picker.launch("*/*") })
            Box(Modifier.weight(1f).padding(horizontal = 4.dp, vertical = 9.dp)) {
                if (field.text.isEmpty()) Text("Write a message", color = c.inkSoft, style = Body)
                BasicTextField(
                    value = field,
                    onValueChange = { field = it },
                    textStyle = Body.copy(color = c.ink),
                    cursorBrush = SolidColor(c.accent),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
            IconBtn(Icons.Send, "Send", ::send, tint = c.accent)
        }
        Problem(act.error)
    }
}

private fun fileName(context: android.content.Context, uri: android.net.Uri): String {
    var name = "file"
    runCatching {
        context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val index = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            if (index >= 0 && cursor.moveToFirst()) name = cursor.getString(index) ?: name
        }
    }
    return name
}
