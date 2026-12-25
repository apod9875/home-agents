// Names, times and sizes, written the way people read them. The Windows app has the
// same rules in ui/src/words.ts, and both are tested with the same examples.

import Foundation

extension Chat {
    public func title(for me: String) -> String {
        if let name { return name }
        let others = members.filter { $0.id != me }.map(\.name)
        return others.isEmpty ? "Just you" : others.joined(separator: " and ")
    }

    /// Who gets a message that mentions nobody.
    public var whoAnswers: String {
        let agents = members.filter { $0.type == .agent }
        let name = { (id: String) in agents.first { $0.id == id }?.name ?? "An agent" }
        if agents.isEmpty { return "No agents here yet." }
        if kind == .direct { return "\(agents.map(\.name).joined(separator: " and ")) will get what you send." }
        return switch style {
        case .coordinator(let lead): "\(name(lead)) gets your messages and hands out the work."
        case .makerReviewer(let maker, let reviewer): "\(name(maker)) does the work, then \(name(reviewer)) checks it."
        case .relay(let order): "Work goes \(order.map(name).joined(separator: ", then "))."
        case .roundTable: "Every agent gets your messages."
        case .onCall, .custom: "Mention an agent with @ to give it work."
        }
    }
}

public func initials(_ name: String) -> String {
    let words = name.split { $0.isWhitespace || $0 == "_" || $0 == "-" }
    let letters = words.count > 1 ? [words.first, words.last].compactMap { $0?.first }.map(String.init).joined()
        : String(name.trimmingCharacters(in: .whitespaces).prefix(2))
    return letters.isEmpty ? "?" : letters.localizedUppercase
}

/// "claude_code" is "Claude Code". A name that already has capitals is left alone.
public func kindName(_ kind: String) -> String {
    if kind == "other" { return "Agent" }
    if kind != kind.lowercased() { return kind }
    return kind.split { $0 == "_" || $0.isWhitespace }.map { $0.prefix(1).uppercased() + $0.dropFirst() }.joined(separator: " ")
}

/// Each member keeps one of 8 label colours everywhere. The server picks agent ids so their colours differ (AGT-8).
public func labelIndex(_ id: String) -> Int {
    Int(id.utf8.reduce(UInt32(0)) { $0 &* 31 &+ UInt32($1) } % 8)
}

extension Int64 {
    public var date: Date { Date(timeIntervalSince1970: Double(self) / 1000) }
}

extension Date {
    public var clock: String { formatted(date: .omitted, time: .shortened) }

    public func day(now: Date = .now, calendar: Calendar = .current) -> String {
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: self), to: calendar.startOfDay(for: now)).day ?? 0
        return switch days {
        case ...0: "Today"
        case 1: "Yesterday"
        case 2 ..< 7: formatted(.dateTime.weekday(.wide))
        default: formatted(.dateTime.day().month(.abbreviated).year())
        }
    }

    /// For lists: a time today, otherwise a day.
    public func when(now: Date = .now) -> String {
        let day = day(now: now)
        return day == "Today" ? clock : day
    }

    public func ago(now: Date = .now) -> String {
        let minutes = Int(max(0, now.timeIntervalSince(self)) / 60)
        return switch minutes {
        case 0: "now"
        case 1 ..< 60: "\(minutes) min"
        case 60 ..< 1440: "\(minutes / 60) h"
        default: "\(minutes / 1440) d"
        }
    }
}

public func sizeText(_ bytes: Int64) -> String {
    switch bytes {
    case ..<1000: "\(bytes) B"
    case ..<1_000_000: "\(Int((Double(bytes) / 1000).rounded())) kB"
    default: String(format: "%.1f MB", Double(bytes) / 1_000_000)
    }
}

/// An unfinished mention just before the caret.
public struct Mention: Hashable, Sendable {
    /// Where the @ is.
    public let start: String.Index
    public let words: String

    public init?(in text: String, before caret: String.Index) {
        let written = text[..<caret]
        guard let start = written.lastIndex(of: "@") else { return nil }
        let words = written[written.index(after: start)...]
        // Not inside an address such as me@example.com.
        if start > written.startIndex, let before = written[..<start].last, before.isLetter || before.isNumber { return nil }
        guard words.count <= 40, !words.contains("\n") else { return nil }
        self.start = start
        self.words = String(words)
    }

    public func matches(in members: [Member], except me: String) -> [Member] {
        let wanted = words.lowercased()
        return members.filter { $0.id != me && $0.name.lowercased().hasPrefix(wanted) }
    }
}
