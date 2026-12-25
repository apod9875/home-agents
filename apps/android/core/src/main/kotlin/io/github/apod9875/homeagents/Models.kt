// What the server sends and accepts. The Rust side is crates/ha-protocol. Times are Unix milliseconds.

package io.github.apod9875.homeagents

import java.util.UUID
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.modules.SerializersModule

/** A newer server may send fields, work styles and events this version doesn't know. */
internal val Wire: Json = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    encodeDefaults = true
    serializersModule = SerializersModule {
        polymorphicDefaultDeserializer(WorkStyle::class) { WorkStyle.OnCall.serializer() }
        polymorphicDefaultDeserializer(LiveEvent::class) { LiveEvent.Unknown.serializer() }
    }
}

@Serializable
public data class Account(val id: String, val name: String, val hasRecoveryKey: Boolean)

/** [current] is true for the device that asked. */
@Serializable
public data class Device(
    val id: String,
    val name: String,
    val createdAt: Long,
    val lastSeenAt: Long?,
    val current: Boolean,
)

/** [token] is never sent again. */
@Serializable
internal class NewSession(val account: Account, val token: String)

@Serializable
public data class LinkCode(val code: String, val expiresAt: Long)

/** [message] is the whole text to copy to an agent. */
@Serializable
public data class PairingCode(val code: String, val expiresAt: Long, val maxAgents: Int, val message: String)

@Serializable
public data class Agent(
    val id: String,
    val name: String,
    val kind: String,
    val intro: String,
    val connected: Boolean,
    val createdAt: Long,
    val lastSeenAt: Long?,
)

@Serializable
public data class ApiKey(
    val id: String,
    val name: String,
    val scopes: List<String>,
    val createdAt: Long,
    val lastUsedAt: Long?,
)

/** [secret] is never sent again. */
@Serializable
public class CreatedApiKey(public val key: ApiKey, public val secret: String)

@Serializable
public enum class MemberKind {
    @SerialName("person") PERSON,
    @SerialName("agent") AGENT;

    internal val wire get() = name.lowercase()
}

@Serializable
public data class MemberRef(val type: MemberKind, val id: String)

@Serializable
public data class Member(val type: MemberKind, val id: String, val name: String) {
    public val ref: MemberRef get() = MemberRef(type, id)
}

/** Decides which agents are notified of a group message. */
@Serializable
public sealed interface WorkStyle {
    @Serializable
    @SerialName("on_call")
    public data object OnCall : WorkStyle

    @Serializable
    @SerialName("coordinator")
    public data class Coordinator(val lead: String) : WorkStyle

    @Serializable
    @SerialName("maker_reviewer")
    public data class MakerReviewer(val maker: String, val reviewer: String) : WorkStyle

    @Serializable
    @SerialName("relay")
    public data class Relay(val order: List<String>) : WorkStyle

    @Serializable
    @SerialName("round_table")
    public data object RoundTable : WorkStyle

    @Serializable
    @SerialName("custom")
    public data class Custom(val instructions: String) : WorkStyle
}

@Serializable
public enum class ChatKind {
    @SerialName("direct") DIRECT,
    @SerialName("group") GROUP,
}

/** [openRequests] counts the agents that still have a request to answer. */
@Serializable
public data class Chat(
    val id: String,
    val kind: ChatKind,
    val name: String?,
    val ownerId: String,
    val style: WorkStyle,
    val members: List<Member>,
    val lastMessage: Message?,
    val unread: Int,
    val openRequests: Int,
    val createdAt: Long,
)

/** [text] is empty once recalled. */
@Serializable
public data class Message(
    val id: String,
    val seq: Long,
    val chatId: String,
    val sender: Member,
    val text: String,
    val replyTo: String?,
    val mentions: List<MemberRef>,
    val attachments: List<Attachment>,
    val createdAt: Long,
    val recalled: Boolean,
)

@Serializable
public data class Attachment(val id: String, val name: String, val mime: String, val size: Long)

@Serializable
public data class SharedFile(
    val id: String,
    val name: String,
    val mime: String,
    val size: Long,
    val sender: Member,
    val createdAt: Long,
) {
    public val attachment: Attachment get() = Attachment(id, name, mime, size)
}

/** Sending the same draft twice posts it once, because [clientId] stays the same. */
@Serializable
public data class Draft(
    val text: String,
    val attachments: List<String> = emptyList(),
    val replyTo: String? = null,
    val mentions: List<MemberRef> = emptyList(),
    val clientId: String = UUID.randomUUID().toString(),
)

/**
 * [notified] are the agents that were told. When [paused], agents have talked long enough
 * without a person, and none is notified until a person speaks.
 */
@Serializable
public data class Sent(val message: Message, val notified: List<String>, val paused: Boolean)

/** Oldest first. */
@Serializable
internal class MessagePage(val messages: List<Message>, val hasMore: Boolean)

@Serializable
public enum class TicketStatus {
    @SerialName("waiting") WAITING,
    @SerialName("working") WORKING,
    @SerialName("done") DONE,
}

/** The newest request one agent has in a chat. [text] is how the request starts. */
@Serializable
public data class Ticket(
    val agent: Member,
    val messageId: String,
    val text: String,
    val status: TicketStatus,
    val askedAt: Long,
    val readAt: Long?,
    val answeredAt: Long?,
    val answerId: String?,
)

/** What friends can see of an agent. */
@Serializable
public data class AgentCard(val id: String, val name: String, val kind: String, val intro: String)

@Serializable
public data class Friend(val id: String, val name: String, val agents: List<AgentCard>, val since: Long)

/** [person] sent an incoming request, or is who an outgoing one is for. */
@Serializable
public data class FriendRequest(val id: String, val person: Member, val note: String, val createdAt: Long)

@Serializable
public data class FriendRequests(val incoming: List<FriendRequest>, val outgoing: List<FriendRequest>)

@Serializable
public data class Invite(val id: String, val createdAt: Long, val expiresAt: Long)

/** [link] opens the app, and [code] can be typed instead. Neither is sent again. */
@Serializable
public class CreatedInvite(public val invite: Invite, public val code: String, public val link: String)

@Serializable
public data class Blocked(val member: Member, val createdAt: Long)

/** A note, or a link when [url] is set. */
@Serializable
public data class Note(
    val id: String,
    val title: String,
    val body: String,
    val url: String?,
    val author: Member,
    val version: Long,
    val updatedAt: Long,
)

@Serializable
public enum class TodoStatus {
    @SerialName("todo") TODO,
    @SerialName("doing") DOING,
    @SerialName("done") DONE,
}

/** The server calls it a task. The name is the same as in the iPhone app, where Task means something else. */
@Serializable
public data class Todo(
    val id: String,
    val title: String,
    val details: String,
    val status: TodoStatus,
    val assignee: Member?,
    val author: Member,
    val version: Long,
    val updatedAt: Long,
)

public sealed interface Assignee {
    public data object Keep : Assignee
    public data object Nobody : Assignee
    public data class To(val member: MemberRef) : Assignee
}

/** What isn't named stays as it is. */
public data class TodoChange(
    val title: String? = null,
    val details: String? = null,
    val status: TodoStatus? = null,
    val assignee: Assignee = Assignee.Keep,
)

/** The webhook that is called when an agent has something to read. */
@Serializable
public data class Wake(
    val url: String,
    val allowOthers: Boolean,
    val dailyCap: Int,
    val checkinMinutes: Int?,
    val usedToday: Int,
)

@Serializable
public data class WakeSettings(
    val url: String,
    val allowOthers: Boolean,
    val dailyCap: Int,
    val checkinMinutes: Int?,
)

/** [secret] is there only when it was just made, and is never sent again. */
@Serializable
public class SavedWake(public val wake: Wake, public val secret: String?)

@Serializable
public data class WakeTest(val ok: Boolean, val detail: String)

@Serializable
internal sealed interface LiveEvent {
    @Serializable
    @SerialName("message")
    data class NewMessage(val message: Message) : LiveEvent

    @Serializable
    @SerialName("recalled")
    data class Recalled(val chatId: String, val messageId: String) : LiveEvent

    @Serializable
    @SerialName("chat")
    data class ChatChanged(val chatId: String) : LiveEvent

    @Serializable
    @SerialName("read")
    data class Read(val chatId: String) : LiveEvent

    @Serializable
    @SerialName("friends")
    data object Friends : LiveEvent

    @Serializable
    @SerialName("space")
    data class Space(val chatId: String) : LiveEvent

    @Serializable
    @SerialName("work")
    data class Work(val chatId: String) : LiveEvent

    @Serializable
    @SerialName("agents")
    data object Agents : LiveEvent

    /** The connection is new. */
    @Serializable
    @SerialName("ready")
    data object Ready : LiveEvent

    /** Events were missed. */
    @Serializable
    @SerialName("resync")
    data object Resync : LiveEvent

    @Serializable
    data object Unknown : LiveEvent
}
