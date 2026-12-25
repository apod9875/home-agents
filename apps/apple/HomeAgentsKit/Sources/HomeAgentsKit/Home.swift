import Foundation
import Observation

/// Everything one account sees on one server.
@MainActor @Observable
public final class Home: Identifiable {
    public nonisolated let client: Client
    public private(set) var account: Account
    /// False while the live connection is gone.
    public private(set) var online = true

    public let chats: Listing<[Chat]>
    public let agents: Listing<[Agent]>
    public let friends: Listing<[Friend]>
    public let friendRequests: Listing<FriendRequests>
    public let invites: Listing<[Invite]>
    public let blocks: Listing<[Blocked]>
    public let devices: Listing<[Device]>
    public let apiKeys: Listing<[APIKey]>

    @ObservationIgnored private var conversations: [String: Conversation] = [:]

    init(client: Client, account: Account) {
        self.client = client
        self.account = account
        chats = Listing { () throws(Failure) in try await client.call(.get, "chats") }
        agents = Listing { () throws(Failure) in try await client.call(.get, "agents") }
        friends = Listing { () throws(Failure) in try await client.call(.get, "friends") }
        friendRequests = Listing { () throws(Failure) in try await client.call(.get, "friend-requests") }
        invites = Listing { () throws(Failure) in try await client.call(.get, "invites") }
        blocks = Listing { () throws(Failure) in try await client.call(.get, "blocks") }
        devices = Listing { () throws(Failure) in try await client.call(.get, "devices") }
        apiKeys = Listing { () throws(Failure) in try await client.call(.get, "api-keys") }
    }

    public func conversation(_ chatId: String) -> Conversation {
        if let known = conversations[chatId] { return known }
        let new = Conversation(id: chatId, client: client)
        conversations[chatId] = new
        return new
    }

    /// Follow live events and connect again when the connection is lost. Returns when the
    /// server refuses the credential, or when cancelled.
    func stayLive() async {
        var wait = 1
        while !Task.isCancelled {
            await client.listen { event in
                online = true
                wait = 1
                receive(event)
            }
            if Task.isCancelled { return }
            do {
                account = try await client.person()
            } catch {
                if error.isUnauthorized { return }
                online = false
            }
            try? await Task.sleep(for: .seconds(wait))
            wait = min(wait * 2, 30)
        }
    }

    private func receive(_ event: LiveEvent) {
        switch event {
        case .message(let message):
            let conversation = conversations[message.chatId]
            conversation?.add(message)
            conversation?.work.changed()
            if !message.attachments.isEmpty { conversation?.files.changed() }
            chats.changed()
        case .recalled(let chatId, let messageId):
            conversations[chatId]?.recalled(messageId)
            conversations[chatId]?.work.changed()
            conversations[chatId]?.files.changed()
            chats.changed()
        case .chat(let chatId), .work(let chatId):
            conversations[chatId]?.work.changed()
            chats.changed()
        case .space(let chatId):
            conversations[chatId]?.spaceChanged()
        case .read:
            chats.changed()
        case .agents:
            agents.changed()
            chats.changed()
        case .friends:
            [friends.changed, friendRequests.changed, invites.changed, blocks.changed].forEach { $0() }
        case .resync:
            [chats.changed, agents.changed, friends.changed, friendRequests.changed, invites.changed, blocks.changed,
             devices.changed, apiKeys.changed].forEach { $0() }
            conversations.values.forEach { $0.changed() }
        }
    }

    // MARK: The account

    public func rename(_ name: String) async throws(Failure) {
        account = try await client.call(.patch, "me", body: ["name": name])
    }

    /// Stops an older key from working.
    public func newRecoveryKey() async throws(Failure) -> String {
        let made: RecoveryKey = try await client.call(.post, "me", "recovery-key")
        account.hasRecoveryKey = true
        return made.recoveryKey
    }

    public func newLinkCode() async throws(Failure) -> LinkCode {
        try await client.call(.post, "devices", "link-codes")
    }

    public func remove(_ device: Device) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "devices", device.id)
        await devices.refresh()
    }

    public func createAPIKey(_ name: String, scopes: [String]) async throws(Failure) -> CreatedAPIKey {
        struct Input: Encodable { let name: String, scopes: [String] }
        let made: CreatedAPIKey = try await client.call(.post, "api-keys", body: Input(name: name, scopes: scopes))
        await apiKeys.refresh()
        return made
    }

    public func revoke(_ key: APIKey) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "api-keys", key.id)
        await apiKeys.refresh()
    }

    // MARK: Agents

    public func newPairingCode() async throws(Failure) -> PairingCode {
        try await client.call(.post, "pairing-codes")
    }

    public func change(_ agent: Agent, name: String, intro: String) async throws(Failure) {
        let _: Agent = try await client.call(.patch, "agents", agent.id, body: ["name": name, "intro": intro])
        await agents.refresh()
    }

    /// It stops working at once, and can be connected again later.
    public func disconnect(_ agent: Agent) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "agents", agent.id, "token")
        await agents.refresh()
    }

    public func remove(_ agent: Agent) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "agents", agent.id)
        await agents.refresh()
    }

    public func wake(_ agent: Agent) async throws(Failure) -> Wake? {
        do {
            let wake: Wake = try await client.call(.get, "agents", agent.id, "wake")
            return wake
        } catch {
            if error.code == "not_found" { return nil }
            throw error
        }
    }

    public func setWake(_ agent: Agent, _ settings: WakeSettings) async throws(Failure) -> SavedWake {
        try await client.call(.put, "agents", agent.id, "wake", body: settings)
    }

    public func removeWake(_ agent: Agent) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "agents", agent.id, "wake")
    }

    public func testWake(_ agent: Agent) async throws(Failure) -> WakeTest {
        try await client.call(.post, "agents", agent.id, "wake", "test")
    }

    // MARK: Chats

    /// A direct chat that exists already is given back as it is.
    public func startChat(_ members: [MemberRef], name: String? = nil) async throws(Failure) -> Chat {
        struct Input: Encodable { let kind: ChatKind, name: String?, members: [MemberRef] }
        let input = Input(kind: name == nil ? .direct : .group, name: name, members: members)
        let chat: Chat = try await client.call(.post, "chats", body: input)
        await chats.refresh()
        return chat
    }

    public func change(_ chat: Chat, name: String? = nil, style: WorkStyle? = nil) async throws(Failure) {
        struct Input: Encodable { let name: String?, style: WorkStyle? }
        let _: Chat = try await client.call(.patch, "chats", chat.id, body: Input(name: name, style: style))
        await chats.refresh()
    }

    public func add(_ members: [MemberRef], to chat: Chat) async throws(Failure) {
        let _: Nothing = try await client.call(.post, "chats", chat.id, "members", body: ["members": members])
        await chats.refresh()
    }

    /// Leaves the group when the member is the person themselves.
    public func remove(_ member: MemberRef, from chat: Chat) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "chats", chat.id, "members", member.type.rawValue, member.id)
        await chats.refresh()
    }

    // MARK: Friends

    public func invite() async throws(Failure) -> CreatedInvite {
        let made: CreatedInvite = try await client.call(.post, "invites")
        await invites.refresh()
        return made
    }

    public func accept(inviteCode: String) async throws(Failure) -> Friend {
        let friend: Friend = try await client.call(.post, "invites", "accept", body: ["code": inviteCode])
        await friends.refresh()
        return friend
    }

    public func cancel(_ invite: Invite) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "invites", invite.id)
        await invites.refresh()
    }

    public func requestFriend(_ accountId: String, note: String) async throws(Failure) {
        let _: Nothing = try await client.call(.post, "friend-requests", body: ["accountId": accountId, "note": note])
        await friendRequests.refresh()
    }

    public func accept(_ request: FriendRequest) async throws(Failure) {
        let _: Nothing = try await client.call(.post, "friend-requests", request.id, "accept")
        await friendRequests.refresh()
        await friends.refresh()
    }

    /// Declines an incoming request, or takes back an outgoing one.
    public func delete(_ request: FriendRequest) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "friend-requests", request.id)
        await friendRequests.refresh()
    }

    public func remove(_ friend: Friend) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "friends", friend.id)
        await friends.refresh()
    }

    public func block(_ member: MemberRef) async throws(Failure) {
        let _: Nothing = try await client.call(.post, "blocks", body: member)
        await blocks.refresh()
        await friends.refresh()
    }

    public func unblock(_ blocked: Blocked) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "blocks", blocked.member.type.rawValue, blocked.member.id)
        await blocks.refresh()
    }

    public func report(_ member: MemberRef, message: Message? = nil, reason: String) async throws(Failure) {
        struct Input: Encodable { let member: MemberRef, messageId: String?, reason: String }
        let _: Nothing = try await client.call(.post, "reports", body: Input(member: member, messageId: message?.id, reason: reason))
    }
}

extension Client {
    /// The person this credential belongs to.
    func person() async throws(Failure) -> Account {
        struct Me: Decodable { let account: Account? }
        let me: Me = try await call(.get, "me")
        guard let account = me.account else { throw Failure("unauthorized", "This credential belongs to an agent.") }
        return account
    }
}
