// The package against the real server program. Build it first: cargo build -p ha-server

import Foundation
import Testing
@testable import HomeAgentsKit

/// A server of its own for each test, on a free port, with an empty database.
private final class Server: Sendable {
    let address: String
    private let process: Process
    private let folder: URL

    init() async throws {
        var root = URL(filePath: #filePath)
        for _ in 0 ..< 6 { root.deleteLastPathComponent() }
        folder = FileManager.default.temporaryDirectory.appending(path: "home-agents-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let log = folder.appending(path: "log")
        FileManager.default.createFile(atPath: log.path, contents: nil)
        process = Process()
        process.executableURL = root.appending(path: "target/debug/ha-server")
        process.environment = ["HA_ADDR": "127.0.0.1:0", "HA_DB": folder.appending(path: "test.sqlite").path, "NO_COLOR": "1"]
        process.standardOutput = try FileHandle(forWritingTo: log)
        try process.run()
        // It writes the port it got in its first line.
        for _ in 0 ..< 200 {
            if let found = try String(contentsOf: log, encoding: .utf8).firstMatch(of: /http:\/\/127\.0\.0\.1:\d+/) {
                address = String(found.output)
                return
            }
            try await Task.sleep(for: .milliseconds(50))
        }
        address = ""
        throw Failure("test", "The server didn't start.")
    }

    deinit {
        process.terminate()
        try? FileManager.default.removeItem(at: folder)
    }
}

private final class MemoryVault: Vault, @unchecked Sendable {
    private let lock = NSLock()
    private var tokens: [String: String] = [:]
    func load(_ server: String) -> String? { lock.withLock { tokens[server] } }
    func save(_ token: String, for server: String) { lock.withLock { tokens[server] = token } }
}

/// Settings that never reach the disk.
private final class MemorySettings: UserDefaults {
    private var values: [String: Any] = [:]
    override func string(forKey key: String) -> String? { values[key] as? String }
    override func set(_ value: Any?, forKey key: String) { values[key] = value }
}

/// An agent that connects with the copied message, as a real one would.
private struct StageAgent {
    let id: String
    let client: Client

    init(_ message: String, name: String, on server: String) async throws {
        struct Paired: Decodable { let agent: Agent, token: String }
        let code = try #require(message.firstMatch(of: /[0-9A-Z]{4}-[0-9A-Z]{4}/)?.output)
        let paired: Paired = try await Client(server: server).call(.post, "pair", body: ["code": String(code), "name": name, "kind": "codex"])
        id = paired.agent.id
        client = try Client(server: server, token: paired.token)
    }

    func receive() async throws -> Message {
        struct Inbox: Decodable {
            struct Item: Decodable { let message: Message }
            let items: [Item]
        }
        let inbox: Inbox = try await client.call(.get, "inbox", query: ["wait": "10"])
        return try #require(inbox.items.last).message
    }

    @discardableResult
    func say(_ text: String, in chat: String, attachments: [String] = []) async throws -> Sent {
        try await client.call(.post, "chats", chat, "messages", body: Draft(text, attachments: attachments))
    }
}

@MainActor private func launch(_ server: String, _ vault: MemoryVault = MemoryVault()) async throws -> (Session, Home) {
    let settings = MemorySettings()
    settings.set(server, forKey: "server")
    let session = Session(vault: vault, settings: settings, deviceName: "Test")
    await session.open()
    guard case .open(let home) = session.state else { throw Failure("test", "It didn't open: \(session.state)") }
    return (session, home)
}

/// Waits for something that arrives live.
@MainActor private func eventually(_ what: Comment, _ holds: () -> Bool) async throws {
    for _ in 0 ..< 200 {
        if holds() { return }
        try await Task.sleep(for: .milliseconds(25))
    }
    Issue.record(what)
    throw CancellationError()
}

@MainActor @Suite(.timeLimit(.minutes(1))) struct Story {
    @Test func aFirstLaunchACopiedMessageAndAnAnswer() async throws {
        let server = try await Server()
        let vault = MemoryVault()
        let (_, home) = try await launch(server.address, vault)
        await home.agents.refresh()
        await home.chats.refresh()

        let agent = try await StageAgent(try await home.newPairingCode().message, name: "Builder", on: server.address)
        try await eventually("the agent appears live") { home.agents.value?.map(\.name) == ["Builder"] }

        let chat = try await home.startChat([MemberRef(.agent, agent.id)])
        #expect(home.chats.value?.map(\.id) == [chat.id])
        let conversation = home.conversation(chat.id)
        await conversation.refresh()
        await conversation.work.refresh()
        #expect(conversation.messages == [])

        try await conversation.send(Draft("Is the build green?"))
        #expect(try await agent.receive().text == "Is the build green?")
        try await eventually("the ticket shows it is working") { conversation.work.value?.first?.status == .working }
        try await agent.say("**Yes**", in: chat.id)
        try await eventually("the answer arrives live") { conversation.messages?.map(\.text) == ["Is the build green?", "**Yes**"] }
        try await eventually("the ticket is done") { conversation.work.value?.first?.status == .done }
        try await eventually("the chat list has the answer") { home.chats.value?.first?.lastMessage?.text == "**Yes**" }

        let (_, again) = try await launch(server.address, vault)
        #expect(again.account.id == home.account.id, "a second launch uses the same account")
    }

    @Test func olderMessagesLoadInPagesAndNothingIsLostWhileTheyDo() async throws {
        let server = try await Server()
        let (_, home) = try await launch(server.address)
        let agent = try await StageAgent(try await home.newPairingCode().message, name: "Builder", on: server.address)
        let chat = try await home.startChat([MemberRef(.agent, agent.id)])
        for number in 1 ... 55 { try await agent.say("\(number)", in: chat.id) }

        let conversation = home.conversation(chat.id)
        await conversation.refresh()
        #expect(conversation.messages?.count == 50)
        #expect(conversation.hasOlder)
        async let older: Void = conversation.loadOlder()
        try await agent.say("56", in: chat.id)
        try await older
        try await eventually("everything is there once, in order") { conversation.messages?.map(\.text) == (1 ... 56).map(String.init) }
        #expect(!conversation.hasOlder)
        await conversation.refresh()
        #expect(conversation.messages?.count == 56, "loading the newest again keeps the older ones")
    }

    @Test func whatAGroupSharesAndRecalledMessages() async throws {
        let server = try await Server()
        let (_, home) = try await launch(server.address)
        let code = try await home.newPairingCode().message
        let maker = try await StageAgent(code, name: "Maker", on: server.address)
        let reviewer = try await StageAgent(code, name: "Reviewer", on: server.address)
        let group = try await home.startChat([MemberRef(.agent, maker.id), MemberRef(.agent, reviewer.id)], name: "Release")
        try await home.change(group, style: .makerReviewer(maker: maker.id, reviewer: reviewer.id))
        #expect(home.chats.value?.first?.style == .makerReviewer(maker: maker.id, reviewer: reviewer.id))

        let conversation = home.conversation(group.id)
        await conversation.refresh()
        try await conversation.saveNote(title: "Plan", body: "Ship it", url: nil)
        let note = try #require(conversation.notes.value?.first)
        try await conversation.saveNote(note, title: "Plan B", body: "Wait", url: nil)
        await #expect(throws: Failure.self, "an older version can't replace a newer one") {
            try await conversation.saveNote(note, title: "Plan C", body: "", url: nil)
        }
        #expect(conversation.notes.value?.map(\.title) == ["Plan B"])

        try await conversation.addTodo("Write notes", assignee: MemberRef(.agent, maker.id))
        let todo = try #require(conversation.todos.value?.first)
        #expect(todo.assignee?.name == "Maker")
        try await conversation.change(todo, TodoChange(status: .doing))
        let doing = try #require(conversation.todos.value?.first)
        #expect(doing.assignee?.name == "Maker", "a change keeps what it doesn't name")
        try await conversation.change(doing, TodoChange(assignee: .nobody))
        #expect(conversation.todos.value?.first?.assignee == nil)

        let file = try await home.client.upload(Data("hello".utf8), name: "a b&c.txt", mime: "text/plain")
        #expect(file.name == "a b&c.txt")
        let sent = try await conversation.send(Draft("Here", attachments: [file.id]))
        #expect(try await home.client.download(file.id) == Data("hello".utf8))
        await conversation.files.refresh()
        #expect(conversation.files.value?.map(\.name) == ["a b&c.txt"])

        try await conversation.recall(sent.message)
        #expect(conversation.messages?.last?.recalled == true)
        #expect(conversation.messages?.last?.text == "")
    }

    @Test func aSecondDeviceAFriendAndAWayBack() async throws {
        let server = try await Server()
        let (session, home) = try await launch(server.address)
        try await home.rename("Sara")
        #expect(!home.account.hasRecoveryKey)
        let key = try await home.newRecoveryKey()
        #expect(home.account.hasRecoveryKey)

        let (other, _) = try await launch(server.address)
        try await other.link(try await home.newLinkCode().code)
        guard case .open(let second) = other.state else { throw Failure("test", "not open") }
        #expect(second.account.id == home.account.id)
        await home.devices.refresh()
        #expect(home.devices.value?.count == 2)

        let (_, omar) = try await launch(server.address)
        await home.friends.refresh()
        #expect(try await omar.accept(inviteCode: try await home.invite().code).name == "Sara")
        try await eventually("the new friend appears live") { home.friends.value?.map(\.id) == [omar.account.id] }

        // Removed on the second device, the first one says so and can come back with the key.
        await second.devices.refresh()
        let first = try #require(second.devices.value?.first { !$0.current })
        try await second.remove(first)
        try await eventually("the removed device closes") { if case .failed(let failure) = session.state { failure.isUnauthorized } else { false } }
        try await session.recover(key)
        guard case .open(let back) = session.state else { throw Failure("test", "not open") }
        #expect(back.account.name == "Sara")
    }

    @Test func keysAndMistakesInPlainWords() async throws {
        let server = try await Server()
        let (session, home) = try await launch(server.address)
        let made = try await home.createAPIKey("CI", scopes: ["chats:read"])
        let withKey = try Client(server: server.address, token: made.secret)
        let chats: [Chat] = try await withKey.call(.get, "chats")
        #expect(chats.isEmpty)
        try await home.revoke(made.key)
        await #expect(throws: Failure.self) { let _: [Chat] = try await withKey.call(.get, "chats") }

        await #expect(throws: Failure("address", "The server address isn't valid. It starts with http:// or https://.")) {
            try await session.use(server: "localhost")
        }
        await #expect(throws: Failure("network", "Couldn't reach the server.")) { try await session.use(server: "http://127.0.0.1:9") }
        guard case .open = session.state else { throw Failure("test", "a wrong address must not close the app") }
    }
}
