package io.github.apod9875.homeagents

import kotlin.time.Duration.Companion.seconds
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

/** Everything one account sees on one server. */
public class Home internal constructor(
    public val client: Client,
    account: Account,
    private val scope: CoroutineScope,
) {
    private val person = MutableStateFlow(account)
    private val connected = MutableStateFlow(true)
    private val conversations = mutableMapOf<String, Conversation>()

    public val account: StateFlow<Account> = person.asStateFlow()

    /** False while the live connection is gone. */
    public val online: StateFlow<Boolean> = connected.asStateFlow()

    public val chats: Listing<List<Chat>> = Listing(scope) { client.call(Method.GET, "chats") }
    public val agents: Listing<List<Agent>> = Listing(scope) { client.call(Method.GET, "agents") }
    public val friends: Listing<List<Friend>> = Listing(scope) { client.call(Method.GET, "friends") }
    public val friendRequests: Listing<FriendRequests> = Listing(scope) { client.call(Method.GET, "friend-requests") }
    public val invites: Listing<List<Invite>> = Listing(scope) { client.call(Method.GET, "invites") }
    public val blocks: Listing<List<Blocked>> = Listing(scope) { client.call(Method.GET, "blocks") }
    public val devices: Listing<List<Device>> = Listing(scope) { client.call(Method.GET, "devices") }
    public val apiKeys: Listing<List<ApiKey>> = Listing(scope) { client.call(Method.GET, "api-keys") }

    public fun conversation(chatId: String): Conversation =
        conversations.getOrPut(chatId) { Conversation(chatId, client, scope) }

    /**
     * Follow live events and connect again when the connection is lost. Returns when the
     * server refuses the credential.
     */
    internal suspend fun stayLive() {
        var wait = 1
        while (true) {
            client.listen { event ->
                connected.value = true
                wait = 1
                receive(event)
            }
            try {
                person.value = client.person()
            } catch (failure: Failure) {
                if (failure.isUnauthorized) return
                connected.value = false
            }
            delay(wait.seconds)
            wait = minOf(wait * 2, 30)
        }
    }

    private fun receive(event: LiveEvent) {
        when (event) {
            is LiveEvent.NewMessage -> {
                conversations[event.message.chatId]?.run {
                    add(event.message)
                    work.changed()
                    if (event.message.attachments.isNotEmpty()) files.changed()
                }
                chats.changed()
            }
            is LiveEvent.Recalled -> {
                conversations[event.chatId]?.run {
                    recalled(event.messageId)
                    work.changed()
                    files.changed()
                }
                chats.changed()
            }
            is LiveEvent.ChatChanged -> workChanged(event.chatId)
            is LiveEvent.Work -> workChanged(event.chatId)
            is LiveEvent.Space -> conversations[event.chatId]?.spaceChanged()
            is LiveEvent.Read -> chats.changed()
            LiveEvent.Agents -> {
                agents.changed()
                chats.changed()
            }
            LiveEvent.Friends -> listOf(friends, friendRequests, invites, blocks).forEach { it.changed() }
            // Everything on screen may be old.
            LiveEvent.Ready, LiveEvent.Resync -> {
                listOf(chats, agents, friends, friendRequests, invites, blocks, devices, apiKeys).forEach { it.changed() }
                conversations.values.forEach { it.changed() }
            }
            LiveEvent.Unknown -> {}
        }
    }

    private fun workChanged(chatId: String) {
        conversations[chatId]?.work?.changed()
        chats.changed()
    }

    // The account

    public suspend fun rename(name: String) {
        person.value = client.call(Method.PATCH, "me", body = buildJsonObject { put("name", name) })
    }

    /** Stops an older key from working. */
    public suspend fun newRecoveryKey(): String {
        val made: Map<String, String> = client.call(Method.POST, "me", "recovery-key")
        person.value = person.value.copy(hasRecoveryKey = true)
        return made.getValue("recoveryKey")
    }

    public suspend fun newLinkCode(): LinkCode = client.call(Method.POST, "devices", "link-codes")

    public suspend fun remove(device: Device) {
        client.call<Unit>(Method.DELETE, "devices", device.id)
        devices.refresh()
    }

    public suspend fun createApiKey(name: String, scopes: List<String>): CreatedApiKey {
        val input = buildJsonObject { put("name", name); put("scopes", Wire.encodeToJsonElement(scopes)) }
        val made: CreatedApiKey = client.call(Method.POST, "api-keys", body = input)
        apiKeys.refresh()
        return made
    }

    public suspend fun revoke(key: ApiKey) {
        client.call<Unit>(Method.DELETE, "api-keys", key.id)
        apiKeys.refresh()
    }

    // Agents

    public suspend fun newPairingCode(): PairingCode = client.call(Method.POST, "pairing-codes")

    public suspend fun change(agent: Agent, name: String, intro: String) {
        val input = buildJsonObject { put("name", name); put("intro", intro) }
        client.call<Unit>(Method.PATCH, "agents", agent.id, body = input)
        agents.refresh()
    }

    /** It stops working at once, and can be connected again later. */
    public suspend fun disconnect(agent: Agent) {
        client.call<Unit>(Method.DELETE, "agents", agent.id, "token")
        agents.refresh()
    }

    public suspend fun remove(agent: Agent) {
        client.call<Unit>(Method.DELETE, "agents", agent.id)
        agents.refresh()
    }

    public suspend fun wake(agent: Agent): Wake? = try {
        client.call<Wake>(Method.GET, "agents", agent.id, "wake")
    } catch (failure: Failure) {
        if (failure.code == "not_found") null else throw failure
    }

    public suspend fun setWake(agent: Agent, settings: WakeSettings): SavedWake =
        client.call(Method.PUT, "agents", agent.id, "wake", body = Wire.encodeToJsonElement(settings))

    public suspend fun removeWake(agent: Agent): Unit = client.call(Method.DELETE, "agents", agent.id, "wake")

    public suspend fun testWake(agent: Agent): WakeTest = client.call(Method.POST, "agents", agent.id, "wake", "test")

    // Chats

    /** A chat with one member has no name. One that exists already is given back as it is. */
    public suspend fun startChat(members: List<MemberRef>, name: String? = null): Chat {
        val input = buildJsonObject {
            put("kind", Wire.encodeToJsonElement(if (name == null) ChatKind.DIRECT else ChatKind.GROUP))
            if (name != null) put("name", name)
            put("members", Wire.encodeToJsonElement(members))
        }
        val chat: Chat = client.call(Method.POST, "chats", body = input)
        chats.refresh()
        return chat
    }

    public suspend fun change(chat: Chat, name: String? = null, style: WorkStyle? = null) {
        val input = buildJsonObject {
            if (name != null) put("name", name)
            if (style != null) put("style", Wire.encodeToJsonElement(style))
        }
        client.call<Unit>(Method.PATCH, "chats", chat.id, body = input)
        chats.refresh()
    }

    public suspend fun add(members: List<MemberRef>, to: Chat) {
        val input = buildJsonObject { put("members", Wire.encodeToJsonElement(members)) }
        client.call<Unit>(Method.POST, "chats", to.id, "members", body = input)
        chats.refresh()
    }

    /** Leaves the group when the member is the person themselves. */
    public suspend fun remove(member: MemberRef, from: Chat) {
        client.call<Unit>(Method.DELETE, "chats", from.id, "members", member.type.wire, member.id)
        chats.refresh()
    }

    // Friends

    public suspend fun invite(): CreatedInvite {
        val made: CreatedInvite = client.call(Method.POST, "invites")
        invites.refresh()
        return made
    }

    public suspend fun acceptInvite(code: String): Friend {
        val friend: Friend = client.call(Method.POST, "invites", "accept", body = buildJsonObject { put("code", code) })
        friends.refresh()
        return friend
    }

    public suspend fun cancel(invite: Invite) {
        client.call<Unit>(Method.DELETE, "invites", invite.id)
        invites.refresh()
    }

    public suspend fun requestFriend(accountId: String, note: String) {
        val input = buildJsonObject { put("accountId", accountId); put("note", note) }
        client.call<Unit>(Method.POST, "friend-requests", body = input)
        friendRequests.refresh()
    }

    public suspend fun accept(request: FriendRequest) {
        client.call<Unit>(Method.POST, "friend-requests", request.id, "accept")
        friendRequests.refresh()
        friends.refresh()
    }

    /** Declines an incoming request, or takes back an outgoing one. */
    public suspend fun delete(request: FriendRequest) {
        client.call<Unit>(Method.DELETE, "friend-requests", request.id)
        friendRequests.refresh()
    }

    public suspend fun remove(friend: Friend) {
        client.call<Unit>(Method.DELETE, "friends", friend.id)
        friends.refresh()
    }

    public suspend fun block(member: MemberRef) {
        client.call<Unit>(Method.POST, "blocks", body = Wire.encodeToJsonElement(member))
        blocks.refresh()
        friends.refresh()
    }

    public suspend fun unblock(blocked: Blocked) {
        client.call<Unit>(Method.DELETE, "blocks", blocked.member.type.wire, blocked.member.id)
        blocks.refresh()
    }

    public suspend fun report(member: MemberRef, reason: String, message: Message? = null) {
        val input = buildJsonObject {
            put("member", Wire.encodeToJsonElement(member))
            if (message != null) put("messageId", message.id)
            put("reason", reason)
        }
        client.call<Unit>(Method.POST, "reports", body = input)
    }
}
