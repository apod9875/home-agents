// What the server sends and accepts. The Rust side is crates/ha-protocol. Times are Unix milliseconds.

import Foundation

public struct Account: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public var name: String
    public var hasRecoveryKey: Bool
}

public struct Device: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let createdAt: Int64
    public let lastSeenAt: Int64?
    /// True for the device that asked.
    public let current: Bool
}

/// `token` is never sent again.
public struct NewSession: Codable, Sendable {
    public let account: Account
    public let token: String
}

public struct LinkCode: Codable, Hashable, Sendable {
    public let code: String
    public let expiresAt: Int64
}

public struct RecoveryKey: Codable, Hashable, Sendable {
    public let recoveryKey: String
}

/// `message` is the whole text to copy to an agent.
public struct PairingCode: Codable, Hashable, Sendable {
    public let code: String
    public let expiresAt: Int64
    public let maxAgents: Int
    public let message: String
}

public struct Agent: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let kind: String
    public let intro: String
    public let connected: Bool
    public let createdAt: Int64
    public let lastSeenAt: Int64?
}

public struct APIKey: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let scopes: [String]
    public let createdAt: Int64
    public let lastUsedAt: Int64?
}

/// `secret` is never sent again.
public struct CreatedAPIKey: Codable, Sendable {
    public let key: APIKey
    public let secret: String
}

public enum MemberKind: String, Codable, Hashable, Sendable {
    case person, agent
}

public struct MemberRef: Codable, Hashable, Sendable {
    public let type: MemberKind
    public let id: String

    public init(_ type: MemberKind, _ id: String) {
        self.type = type
        self.id = id
    }
}

public struct Member: Codable, Hashable, Sendable, Identifiable {
    public let type: MemberKind
    public let id: String
    public let name: String

    public init(_ type: MemberKind, _ id: String, name: String) {
        self.type = type
        self.id = id
        self.name = name
    }

    public var ref: MemberRef { MemberRef(type, id) }
}

/// Decides which agents are notified of a group message.
public enum WorkStyle: Hashable, Sendable {
    case onCall
    case coordinator(lead: String)
    case makerReviewer(maker: String, reviewer: String)
    case relay(order: [String])
    case roundTable
    case custom(instructions: String)
}

extension WorkStyle: Codable {
    private struct Wire: Codable {
        var type: String
        var lead: String?
        var maker: String?
        var reviewer: String?
        var order: [String]?
        var instructions: String?
    }

    public init(from decoder: any Decoder) throws {
        let wire = try Wire(from: decoder)
        self = switch wire.type {
        case "coordinator": .coordinator(lead: wire.lead ?? "")
        case "maker_reviewer": .makerReviewer(maker: wire.maker ?? "", reviewer: wire.reviewer ?? "")
        case "relay": .relay(order: wire.order ?? [])
        case "round_table": .roundTable
        case "custom": .custom(instructions: wire.instructions ?? "")
        // A newer server may have styles this version doesn't know.
        default: .onCall
        }
    }

    public func encode(to encoder: any Encoder) throws {
        let wire = switch self {
        case .onCall: Wire(type: "on_call")
        case .coordinator(let lead): Wire(type: "coordinator", lead: lead)
        case .makerReviewer(let maker, let reviewer): Wire(type: "maker_reviewer", maker: maker, reviewer: reviewer)
        case .relay(let order): Wire(type: "relay", order: order)
        case .roundTable: Wire(type: "round_table")
        case .custom(let instructions): Wire(type: "custom", instructions: instructions)
        }
        try wire.encode(to: encoder)
    }
}

public enum ChatKind: String, Codable, Hashable, Sendable {
    case direct, group
}

public struct Chat: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let kind: ChatKind
    public let name: String?
    public let ownerId: String
    public let style: WorkStyle
    public let members: [Member]
    public let lastMessage: Message?
    public let unread: Int
    /// Agents that still have a request to answer.
    public let openRequests: Int
    public let createdAt: Int64
}

public struct Message: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let seq: Int64
    public let chatId: String
    public let sender: Member
    /// Empty once recalled.
    public var text: String
    public let replyTo: String?
    public let mentions: [MemberRef]
    public var attachments: [Attachment]
    public let createdAt: Int64
    public var recalled: Bool
}

public struct Attachment: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let mime: String
    public let size: Int64
}

public struct SharedFile: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let mime: String
    public let size: Int64
    public let sender: Member
    public let createdAt: Int64

    public var attachment: Attachment { Attachment(id: id, name: name, mime: mime, size: size) }
}

public struct Draft: Codable, Hashable, Sendable {
    public var text: String
    public var attachments: [String]
    public var replyTo: String?
    public var mentions: [MemberRef]
    /// Sending the same draft twice posts it once.
    public let clientId: String

    public init(_ text: String, attachments: [String] = [], replyTo: String? = nil, mentions: [MemberRef] = []) {
        self.text = text
        self.attachments = attachments
        self.replyTo = replyTo
        self.mentions = mentions
        clientId = UUID().uuidString
    }
}

public struct Sent: Codable, Sendable {
    public let message: Message
    /// Agents that were notified.
    public let notified: [String]
    /// Agents have talked long enough without a person. None is notified until a person speaks.
    public let paused: Bool
}

/// Oldest first.
public struct MessagePage: Codable, Sendable {
    public let messages: [Message]
    public let hasMore: Bool
}

public enum TicketStatus: String, Codable, Hashable, Sendable {
    case waiting, working, done
}

/// The newest request one agent has in a chat.
public struct Ticket: Codable, Hashable, Sendable, Identifiable {
    public let agent: Member
    public let messageId: String
    /// How the request starts.
    public let text: String
    public let status: TicketStatus
    public let askedAt: Int64
    public let readAt: Int64?
    public let answeredAt: Int64?
    public let answerId: String?

    public var id: String { agent.id }
}

/// What friends can see of an agent.
public struct AgentCard: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let kind: String
    public let intro: String
}

public struct Friend: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let name: String
    public let agents: [AgentCard]
    public let since: Int64
}

public struct FriendRequest: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    /// Who sent an incoming request, or who an outgoing one is for.
    public let person: Member
    public let note: String
    public let createdAt: Int64
}

public struct FriendRequests: Codable, Hashable, Sendable {
    public let incoming: [FriendRequest]
    public let outgoing: [FriendRequest]
}

public struct Invite: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let createdAt: Int64
    public let expiresAt: Int64
}

/// `link` opens the app, and `code` can be typed instead. Neither is sent again.
public struct CreatedInvite: Codable, Sendable {
    public let invite: Invite
    public let code: String
    public let link: String
}

public struct Blocked: Codable, Hashable, Sendable, Identifiable {
    public let member: Member
    public let createdAt: Int64

    public var id: String { member.id }
}

/// A note, or a link when `url` is set.
public struct Note: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let title: String
    public let body: String
    public let url: String?
    public let author: Member
    public let version: Int64
    public let updatedAt: Int64
}

public enum TodoStatus: String, Codable, Hashable, Sendable, CaseIterable {
    case todo, doing, done
}

/// The server calls it a task. Swift already has a `Task`.
public struct Todo: Codable, Hashable, Sendable, Identifiable {
    public let id: String
    public let title: String
    public let details: String
    public let status: TodoStatus
    public let assignee: Member?
    public let author: Member
    public let version: Int64
    public let updatedAt: Int64
}

public struct TodoChange: Encodable, Sendable {
    public enum Assignee: Sendable {
        case keep, nobody, member(MemberRef)
    }

    public var title: String?
    public var details: String?
    public var status: TodoStatus?
    public var assignee: Assignee

    public init(title: String? = nil, details: String? = nil, status: TodoStatus? = nil, assignee: Assignee = .keep) {
        self.title = title
        self.details = details
        self.status = status
        self.assignee = assignee
    }

    /// The version that was on screen. A newer one on the server means a conflict.
    var version: Int64 = 0

    private enum CodingKeys: CodingKey {
        case version, title, details, status, assignee
    }

    public func encode(to encoder: any Encoder) throws {
        var values = encoder.container(keyedBy: CodingKeys.self)
        try values.encode(version, forKey: .version)
        try values.encodeIfPresent(title, forKey: .title)
        try values.encodeIfPresent(details, forKey: .details)
        try values.encodeIfPresent(status, forKey: .status)
        switch assignee {
        case .keep: break
        case .nobody: try values.encodeNil(forKey: .assignee)
        case .member(let member): try values.encode(member, forKey: .assignee)
        }
    }
}

/// The webhook that is called when an agent has something to read.
public struct Wake: Codable, Hashable, Sendable {
    public let url: String
    public let allowOthers: Bool
    public let dailyCap: Int
    public let checkinMinutes: Int?
    public let usedToday: Int
}

public struct WakeSettings: Encodable, Sendable {
    public var url: String
    public var allowOthers: Bool
    public var dailyCap: Int
    public var checkinMinutes: Int?

    public init(url: String, allowOthers: Bool, dailyCap: Int, checkinMinutes: Int?) {
        self.url = url
        self.allowOthers = allowOthers
        self.dailyCap = dailyCap
        self.checkinMinutes = checkinMinutes
    }
}

/// `secret` is there only when it was just made, and is never sent again.
public struct SavedWake: Codable, Sendable {
    public let wake: Wake
    public let secret: String?
}

public struct WakeTest: Codable, Hashable, Sendable {
    public let ok: Bool
    public let detail: String
}

public enum LiveEvent: Hashable, Sendable {
    case message(Message)
    case recalled(chatId: String, messageId: String)
    case chat(chatId: String)
    case read(chatId: String)
    case friends
    case space(chatId: String)
    case work(chatId: String)
    case agents
    /// The connection is new, or events were missed. Everything on screen may be old.
    case resync
}

extension LiveEvent: Decodable {
    private enum CodingKeys: CodingKey {
        case type, message, chatId, messageId
    }

    public init(from decoder: any Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        let chatId = { try values.decode(String.self, forKey: .chatId) }
        let type = try values.decode(String.self, forKey: .type)
        self = switch type {
        case "message": .message(try values.decode(Message.self, forKey: .message))
        case "recalled": .recalled(chatId: try chatId(), messageId: try values.decode(String.self, forKey: .messageId))
        case "chat": .chat(chatId: try chatId())
        case "read": .read(chatId: try chatId())
        case "friends": .friends
        case "space": .space(chatId: try chatId())
        case "work": .work(chatId: try chatId())
        case "agents": .agents
        case "ready", "resync": .resync
        default: throw DecodingError.dataCorruptedError(forKey: .type, in: values, debugDescription: "unknown event \(type)")
        }
    }
}
