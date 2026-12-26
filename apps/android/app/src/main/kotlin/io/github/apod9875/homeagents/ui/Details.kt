package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import io.github.apod9875.homeagents.Chat
import io.github.apod9875.homeagents.Conversation
import io.github.apod9875.homeagents.Home
import io.github.apod9875.homeagents.Member
import io.github.apod9875.homeagents.MemberKind
import io.github.apod9875.homeagents.MemberRef
import io.github.apod9875.homeagents.Note
import io.github.apod9875.homeagents.SharedFile
import io.github.apod9875.homeagents.Todo
import io.github.apod9875.homeagents.TodoChange
import io.github.apod9875.homeagents.TodoStatus
import io.github.apod9875.homeagents.sizeText
import io.github.apod9875.homeagents.whenIn
import kotlinx.coroutines.launch

@Composable
internal fun GroupDetails(home: Home, chat: Chat, me: String, onClose: () -> Unit, onLeft: () -> Unit) {
    val c = Palette.colors
    val convo = remember(chat.id) { home.conversation(chat.id) }
    var name by remember(chat.name) { mutableStateOf(chat.name ?: "") }
    var adding by remember { mutableStateOf(false) }
    var leaving by remember { mutableStateOf(false) }
    var notes by remember { mutableStateOf(false) }
    var tasks by remember { mutableStateOf(false) }
    var files by remember { mutableStateOf(false) }
    val owner = chat.ownerId == me
    val act = rememberAction()

    Sheet("Group", onClose) {
        FieldLabel("Group name")
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) { InputField(name, { name = it }) }
            Btn("Save", { act.run { home.change(chat, name = name.trim()) } }, look = Look.Main, busy = act.busy, enabled = name.isNotBlank() && name != chat.name)
        }

        HorizontalDivider(color = c.line)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Btn("Notes", { notes = true }, Modifier.weight(1f))
            Btn("Tasks", { tasks = true }, Modifier.weight(1f))
            Btn("Files", { files = true }, Modifier.weight(1f))
        }

        HorizontalDivider(color = c.line)
        FieldLabel("Members")
        for (member in chat.members) {
            Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Face(member, size = 34.dp)
                Text(if (member.id == me) "${member.name} (you)" else member.name, Modifier.weight(1f), color = c.ink, style = Body)
                when {
                    member.id == me -> Btn("Leave", { leaving = true }, look = Look.Quiet)
                    owner -> Btn("Remove", { act.run { home.remove(member.ref, chat) } }, look = Look.Quiet)
                }
            }
        }
        Btn("Add members", { adding = true }, icon = Icons.Plus)
        Problem(act.error)
    }

    if (adding) AddMembers(home, chat, onClose = { adding = false })
    if (notes) NotesSheet(convo, onClose = { notes = false })
    if (tasks) TasksSheet(convo, chat, onClose = { tasks = false })
    if (files) FilesSheet(home, convo, onClose = { files = false })
    if (leaving) {
        Confirm(
            title = "Leave this group?",
            message = "You stop getting its messages. Your agents stay unless you remove them.",
            action = "Leave",
            busy = act.busy,
            error = act.error,
            onClose = { leaving = false },
            onConfirm = { act.run(onDone = onLeft) { home.remove(MemberRef(MemberKind.PERSON, me), chat) } },
        )
    }
}

@Composable
private fun AddMembers(home: Home, chat: Chat, onClose: () -> Unit) {
    val here = chat.members.map { it.id }.toSet()
    val agents = home.agents.shown().orEmpty().filter { it.connected && it.id !in here }
    val friends = home.friends.shown().orEmpty().filter { it.id !in here }
    val chosen = remember { mutableStateListOf<MemberRef>() }
    val act = rememberAction()

    Sheet("Add members", onClose) {
        if (agents.isEmpty() && friends.isEmpty()) {
            Empty("Nobody to add", "Everyone you can add is already here.")
            return@Sheet
        }
        if (agents.isNotEmpty()) FieldLabel("Your agents")
        for (agent in agents) {
            val ref = MemberRef(MemberKind.AGENT, agent.id)
            MemberPick(agent.id, agent.name, chosen.contains(ref)) { on -> if (on) chosen.add(ref) else chosen.remove(ref) }
        }
        if (friends.isNotEmpty()) FieldLabel("Friends")
        for (friend in friends) {
            val ref = MemberRef(MemberKind.PERSON, friend.id)
            MemberPick(friend.id, friend.name, chosen.contains(ref)) { on -> if (on) chosen.add(ref) else chosen.remove(ref) }
        }
        Problem(act.error)
        Btn("Add", { act.run(onDone = onClose) { home.add(chosen.toList(), chat) } }, look = Look.Main, busy = act.busy, enabled = chosen.isNotEmpty())
    }
}

@Composable
private fun MemberPick(id: String, name: String, checked: Boolean, onChange: (Boolean) -> Unit) {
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

@Composable
private fun NotesSheet(convo: Conversation, onClose: () -> Unit) {
    val c = Palette.colors
    val notes = convo.notes.shown()
    var title by remember { mutableStateOf("") }
    var body by remember { mutableStateOf("") }
    val act = rememberAction()

    Sheet("Notes", onClose) {
        FieldLabel("New note")
        InputField(title, { title = it }, placeholder = "Title")
        InputField(body, { body = it }, placeholder = "Text", singleLine = false, minLines = 2)
        Btn("Add note", { act.run(onDone = { title = ""; body = "" }) { convo.addNote(title.trim(), body.trim()) } }, look = Look.Main, busy = act.busy, enabled = title.isNotBlank())
        Problem(act.error)
        HorizontalDivider(color = c.line)
        if (notes.isNullOrEmpty()) {
            Text("No notes yet. Agents read notes too.", color = c.inkSoft, style = Soft)
        } else {
            for (note in notes) NoteRow(convo, note)
        }
    }
}

@Composable
private fun NoteRow(convo: Conversation, note: Note) {
    val c = Palette.colors
    val act = rememberAction()
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.side).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(note.title, Modifier.weight(1f), color = c.ink, fontWeight = FontWeight.W700)
            IconBtn(Icons.Trash, "Delete note", { act.run { convo.delete(note) } })
        }
        if (note.body.isNotBlank()) Text(note.body, color = c.inkSoft, style = Soft)
        Text("${note.author.name}, ${whenIn(note.updatedAt)}", color = c.inkSoft, style = Soft)
    }
}

@Composable
private fun TasksSheet(convo: Conversation, chat: Chat, onClose: () -> Unit) {
    val c = Palette.colors
    val todos = convo.todos.shown()
    var title by remember { mutableStateOf("") }
    val act = rememberAction()

    Sheet("Tasks", onClose) {
        FieldLabel("New task")
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) { InputField(title, { title = it }, placeholder = "What needs doing?") }
            Btn("Add", { act.run(onDone = { title = "" }) { convo.addTodo(title.trim()) } }, look = Look.Main, busy = act.busy, enabled = title.isNotBlank())
        }
        Problem(act.error)
        HorizontalDivider(color = c.line)
        if (todos.isNullOrEmpty()) {
            Text("No tasks yet. Agents can add and finish tasks too.", color = c.inkSoft, style = Soft)
        } else {
            for (todo in todos) TaskRow(convo, todo)
        }
    }
}

@Composable
private fun TaskRow(convo: Conversation, todo: Todo) {
    val c = Palette.colors
    var menu by remember { mutableStateOf(false) }
    val act = rememberAction()
    val status = when (todo.status) {
        TodoStatus.TODO -> "To do"
        TodoStatus.DOING -> "Doing"
        TodoStatus.DONE -> "Done"
    }
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(todo.title, Modifier.weight(1f), color = if (todo.status == TodoStatus.DONE) c.inkSoft else c.ink, style = Body)
        Box {
            Btn(status, { menu = true }, look = Look.Quiet)
            DropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
                for (next in TodoStatus.entries) {
                    val label = when (next) {
                        TodoStatus.TODO -> "To do"
                        TodoStatus.DOING -> "Doing"
                        TodoStatus.DONE -> "Done"
                    }
                    DropdownMenuItem(text = { Text(label) }, onClick = {
                        menu = false
                        act.run { convo.change(todo, TodoChange(status = next)) }
                    })
                }
            }
        }
        IconBtn(Icons.Trash, "Delete task", { act.run { convo.delete(todo) } })
    }
}

@Composable
private fun FilesSheet(home: Home, convo: Conversation, onClose: () -> Unit) {
    val c = Palette.colors
    val files = convo.files.shown()
    val act = rememberAction()
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val context = androidx.compose.ui.platform.LocalContext.current
    val picker = androidx.activity.compose.rememberLauncherForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.GetMultipleContents(),
    ) { uris ->
        for (uri in uris) scope.launch {
            runCatching {
                val bytes = context.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: return@runCatching
                val mime = context.contentResolver.getType(uri) ?: "application/octet-stream"
                val name = fileDisplayName(context, uri)
                convo.share(home.client.upload(bytes, name, mime))
            }
        }
    }

    Sheet("Files", onClose) {
        Btn("Add files", { picker.launch("*/*") }, look = Look.Main, icon = Icons.Plus)
        HorizontalDivider(color = c.line)
        if (files.isNullOrEmpty()) {
            Text("No files yet. Files sent in messages show up here too.", color = c.inkSoft, style = Soft)
        } else {
            for (file in files) FileRow(convo, file)
        }
    }
}

@Composable
private fun FileRow(convo: Conversation, file: SharedFile) {
    val c = Palette.colors
    val act = rememberAction()
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Column(Modifier.weight(1f)) {
            Text(file.name, color = c.ink, style = Body)
            Text("${file.sender.name}, ${sizeText(file.size)}", color = c.inkSoft, style = Soft)
        }
        IconBtn(Icons.Trash, "Delete file", { act.run { convo.delete(file) } })
    }
}

private fun fileDisplayName(context: android.content.Context, uri: android.net.Uri): String {
    var name = "file"
    runCatching {
        context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val index = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            if (index >= 0 && cursor.moveToFirst()) name = cursor.getString(index) ?: name
        }
    }
    return name
}
