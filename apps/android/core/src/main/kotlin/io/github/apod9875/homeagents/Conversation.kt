package io.github.apod9875.homeagents

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

/** One chat: its messages, who has the work, and what the group shares. */
public class Conversation internal constructor(
    public val id: String,
    private val client: Client,
    scope: CoroutineScope,
) {
    private val loaded = MutableStateFlow<List<Message>?>(null)
    private val older = MutableStateFlow(false)
    private val loadingOlder = MutableStateFlow(false)

    /** Oldest first. Null until the first page is there. */
    public val messages: StateFlow<List<Message>?> = loaded.asStateFlow()
    public val hasOlder: StateFlow<Boolean> = older.asStateFlow()
    public val isLoadingOlder: StateFlow<Boolean> = loadingOlder.asStateFlow()

    public val work: Listing<List<Ticket>> = Listing(scope) { client.call(Method.GET, "chats", id, "work") }
    public val notes: Listing<List<Note>> = Listing(scope) { client.call(Method.GET, "chats", id, "notes") }
    public val todos: Listing<List<Todo>> = Listing(scope) { client.call(Method.GET, "chats", id, "tasks") }
    public val files: Listing<List<SharedFile>> = Listing(scope) { client.call(Method.GET, "chats", id, "files") }
    private val newest = Listing(scope) { take(page()) }

    /** Why the newest messages couldn't be loaded. */
    public val failure: StateFlow<Failure?> get() = newest.failure

    /** Load the newest messages, or load them again. */
    public suspend fun refresh(): Unit = newest.refresh()

    private suspend fun page(before: Long? = null): MessagePage = client.call(
        Method.GET, "chats", id, "messages",
        query = buildMap {
            put("limit", "50")
            if (before != null) put("before", before.toString())
        },
    )

    private fun take(page: MessagePage) {
        val known = loaded.value.orEmpty()
        if (page.messages.isEmpty()) {
            loaded.value = known
            return
        }
        val first = page.messages.first().seq
        val last = page.messages.last().seq
        // More was missed than one page holds. Showing both parts would hide the gap.
        val gap = page.hasMore && (known.isEmpty() || known.last().seq < first)
        val before = if (gap) emptyList() else known.filter { it.seq < first }
        loaded.value = before + page.messages + known.filter { it.seq > last }
        if (before.isEmpty()) older.value = page.hasMore
    }

    public suspend fun loadOlder() {
        val first = loaded.value?.firstOrNull() ?: return
        if (!older.value || loadingOlder.value) return
        loadingOlder.value = true
        try {
            val page = page(before = first.seq)
            // The start may have moved while this was loading.
            if (loaded.value?.firstOrNull()?.id != first.id) return
            loaded.value = page.messages + loaded.value.orEmpty()
            older.value = page.hasMore
        } finally {
            loadingOlder.value = false
        }
    }

    /** Put a message in its place. It can come twice: as an answer and live. */
    internal fun add(message: Message) {
        val known = loaded.value ?: return newest.changed()
        if (known.any { it.id == message.id }) return
        val place = known.indexOfFirst { it.seq > message.seq }.let { if (it < 0) known.size else it }
        // Something older than what is loaded comes with its own page.
        if (place == 0 && older.value) return
        loaded.value = known.take(place) + message + known.drop(place)
    }

    internal fun recalled(messageId: String) {
        newest.changed()
        loaded.value = loaded.value?.map {
            if (it.id == messageId) it.copy(text = "", attachments = emptyList(), recalled = true) else it
        }
    }

    internal fun changed() {
        newest.changed()
        work.changed()
        spaceChanged()
    }

    internal fun spaceChanged() {
        notes.changed()
        todos.changed()
        files.changed()
    }

    // What the person does

    public suspend fun send(draft: Draft): Sent {
        val sent: Sent = client.call(Method.POST, "chats", id, "messages", body = Wire.encodeToJsonElement(draft))
        add(sent.message)
        return sent
    }

    public suspend fun recall(message: Message) {
        client.call<Unit>(Method.DELETE, "messages", message.id)
        recalled(message.id)
    }

    public suspend fun markRead(seq: Long) {
        client.call<Unit>(Method.PUT, "chats", id, "read", body = buildJsonObject { put("seq", seq) })
    }

    public suspend fun addNote(title: String, body: String, url: String? = null) {
        val input = buildJsonObject { put("title", title); put("body", body); if (url != null) put("url", url) }
        client.call<Unit>(Method.POST, "chats", id, "notes", body = input)
        notes.refresh()
    }

    /** Fails with "changed" if someone else changed the note after [note] was loaded. */
    public suspend fun change(note: Note, title: String, body: String, url: String? = null) {
        val input = buildJsonObject {
            put("version", note.version); put("title", title); put("body", body); if (url != null) put("url", url)
        }
        client.call<Unit>(Method.PATCH, "chats", id, "notes", note.id, body = input)
        notes.refresh()
    }

    public suspend fun delete(note: Note) {
        client.call<Unit>(Method.DELETE, "chats", id, "notes", note.id)
        notes.refresh()
    }

    public suspend fun addTodo(title: String, details: String = "", assignee: MemberRef? = null) {
        val input = buildJsonObject {
            put("title", title); put("details", details)
            if (assignee != null) put("assignee", Wire.encodeToJsonElement(assignee))
        }
        client.call<Unit>(Method.POST, "chats", id, "tasks", body = input)
        todos.refresh()
    }

    /** Fails with "changed" if someone else changed the task after [todo] was loaded. */
    public suspend fun change(todo: Todo, change: TodoChange) {
        val input = buildJsonObject {
            put("version", todo.version)
            change.title?.let { put("title", it) }
            change.details?.let { put("details", it) }
            change.status?.let { put("status", Wire.encodeToJsonElement(it)) }
            when (val assignee = change.assignee) {
                Assignee.Keep -> {}
                Assignee.Nobody -> put("assignee", JsonNull)
                is Assignee.To -> put("assignee", Wire.encodeToJsonElement(assignee.member))
            }
        }
        client.call<Unit>(Method.PATCH, "chats", id, "tasks", todo.id, body = input)
        todos.refresh()
    }

    public suspend fun delete(todo: Todo) {
        client.call<Unit>(Method.DELETE, "chats", id, "tasks", todo.id)
        todos.refresh()
    }

    public suspend fun share(upload: Attachment) {
        client.call<Unit>(Method.POST, "chats", id, "files", body = buildJsonObject { put("uploadId", upload.id) })
        files.refresh()
    }

    /** Deletes it for everyone, also from the message it was sent with. */
    public suspend fun delete(file: SharedFile) {
        client.call<Unit>(Method.DELETE, "chats", id, "files", file.id)
        files.refresh()
        newest.refresh()
    }
}
