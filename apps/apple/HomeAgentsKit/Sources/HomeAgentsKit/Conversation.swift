import Foundation
import Observation

/// One chat: its messages, who has the work, and what the group shares.
@MainActor @Observable
public final class Conversation: Identifiable {
    public let id: String
    /// Oldest first. Nil until the first page is there.
    public private(set) var messages: [Message]?
    public private(set) var hasOlder = false
    public private(set) var isLoadingOlder = false

    public let work: Listing<[Ticket]>
    public let notes: Listing<[Note]>
    public let todos: Listing<[Todo]>
    public let files: Listing<[SharedFile]>

    private let client: Client
    @ObservationIgnored private var newest: Listing<Nothing>!
    private static let page = "50"

    init(id: String, client: Client) {
        self.id = id
        self.client = client
        work = Listing { () throws(Failure) in try await client.call(.get, "chats", id, "work") }
        notes = Listing { () throws(Failure) in try await client.call(.get, "chats", id, "notes") }
        todos = Listing { () throws(Failure) in try await client.call(.get, "chats", id, "tasks") }
        files = Listing { () throws(Failure) in try await client.call(.get, "chats", id, "files") }
        newest = Listing { [weak self] () throws(Failure) in
            self?.take(try await client.call(.get, "chats", id, "messages", query: ["limit": Self.page]))
            return Nothing()
        }
    }

    /// Why the newest messages couldn't be loaded.
    public var failure: Failure? { newest.failure }

    /// Load the newest messages, or load them again.
    public func refresh() async { await newest.refresh() }

    private func take(_ page: MessagePage) {
        guard let first = page.messages.first, let last = page.messages.last else {
            messages = messages ?? []
            return
        }
        let known = messages ?? []
        // More was missed than one page holds. Showing both parts would hide the gap.
        let gap = page.hasMore && known.last.map { $0.seq < first.seq } ?? true
        let older = gap ? [] : known.filter { $0.seq < first.seq }
        messages = older + page.messages + known.filter { $0.seq > last.seq }
        if older.isEmpty { hasOlder = page.hasMore }
    }

    public func loadOlder() async throws(Failure) {
        guard hasOlder, !isLoadingOlder, let first = messages?.first else { return }
        isLoadingOlder = true
        defer { isLoadingOlder = false }
        let page: MessagePage = try await client.call(.get, "chats", id, "messages", query: ["limit": Self.page, "before": String(first.seq)])
        // The start may have moved while this was loading.
        guard messages?.first?.id == first.id else { return }
        messages = page.messages + (messages ?? [])
        hasOlder = page.hasMore
    }

    /// Put a message in its place. It can come twice: as an answer and live.
    func add(_ message: Message) {
        guard var messages else { return newest.changed() }
        guard !messages.contains(where: { $0.id == message.id }) else { return }
        let place = messages.firstIndex { $0.seq > message.seq } ?? messages.endIndex
        // Something older than what is loaded comes with its own page.
        if place == messages.startIndex, hasOlder { return }
        messages.insert(message, at: place)
        self.messages = messages
    }

    func recalled(_ messageId: String) {
        newest.changed()
        guard let place = messages?.firstIndex(where: { $0.id == messageId }) else { return }
        messages?[place].text = ""
        messages?[place].attachments = []
        messages?[place].recalled = true
    }

    func changed() {
        newest.changed()
        work.changed()
        spaceChanged()
    }

    func spaceChanged() {
        notes.changed()
        todos.changed()
        files.changed()
    }

    // MARK: What the person does

    @discardableResult
    public func send(_ draft: Draft) async throws(Failure) -> Sent {
        let sent: Sent = try await client.call(.post, "chats", id, "messages", body: draft)
        add(sent.message)
        return sent
    }

    public func recall(_ message: Message) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "messages", message.id)
        recalled(message.id)
    }

    public func markRead(_ seq: Int64) async throws(Failure) {
        let _: Nothing = try await client.call(.put, "chats", id, "read", body: ["seq": seq])
    }

    public func saveNote(_ note: Note? = nil, title: String, body: String, url: String?) async throws(Failure) {
        struct Input: Encodable { let version: Int64?, title: String, body: String, url: String? }
        let input = Input(version: note?.version, title: title, body: body, url: url)
        let _: Note = if let note {
            try await client.call(.patch, "chats", id, "notes", note.id, body: input)
        } else {
            try await client.call(.post, "chats", id, "notes", body: input)
        }
        await notes.refresh()
    }

    public func delete(_ note: Note) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "chats", id, "notes", note.id)
        await notes.refresh()
    }

    public func addTodo(_ title: String, details: String = "", assignee: MemberRef? = nil) async throws(Failure) {
        struct Input: Encodable { let title: String, details: String, assignee: MemberRef? }
        let _: Todo = try await client.call(.post, "chats", id, "tasks", body: Input(title: title, details: details, assignee: assignee))
        await todos.refresh()
    }

    public func change(_ todo: Todo, _ change: TodoChange) async throws(Failure) {
        var change = change
        change.version = todo.version
        let _: Todo = try await client.call(.patch, "chats", id, "tasks", todo.id, body: change)
        await todos.refresh()
    }

    public func delete(_ todo: Todo) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "chats", id, "tasks", todo.id)
        await todos.refresh()
    }

    public func share(_ upload: Attachment) async throws(Failure) {
        let _: Nothing = try await client.call(.post, "chats", id, "files", body: ["uploadId": upload.id])
        await files.refresh()
    }

    /// Deletes it for everyone, also from the message it was sent with.
    public func delete(_ file: SharedFile) async throws(Failure) {
        let _: Nothing = try await client.call(.delete, "chats", id, "files", file.id)
        await files.refresh()
        await newest.refresh()
    }
}
