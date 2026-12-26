import SwiftUI
import Foundation
import HomeAgentsKit

func preview(_ message: Message, me: String, group: Bool) -> String {
    if message.recalled { return "Message recalled" }
    var words = message.text
        .replacingOccurrences(of: "[#*_`>~]+", with: "", options: .regularExpression)
        .replacingOccurrences(of: "\\s+", with: " ", options: .regularExpression)
        .trimmingCharacters(in: .whitespacesAndNewlines)
    if words.isEmpty { words = message.attachments.map(\.name).joined(separator: ", ") }
    if message.sender.id == me { return "You: \(words)" }
    if group { return "\(message.sender.name): \(words)" }
    return words
}

struct ChatsView: View {
    let home: Home
    let me: String
    @Environment(\.palette) private var p
    @State private var path = NavigationPath()
    @State private var query = ""
    @State private var showNew = false

    private var shown: [Chat] {
        let chats = home.chats.value ?? []
        let term = query.trimmingCharacters(in: .whitespaces)
        guard !term.isEmpty else { return chats }
        return chats.filter { $0.title(for: me).localizedCaseInsensitiveContains(term) }
    }

    var body: some View {
        NavigationStack(path: $path) {
            Group {
                if home.chats.value == nil {
                    LoadingView()
                } else if (home.chats.value ?? []).isEmpty {
                    EmptyState("No chats yet", "Connect an agent or add a friend, then start a chat.")
                } else {
                    List {
                        ForEach(shown) { chat in
                            Button { path.append(chat.id) } label: { ChatRow(chat: chat, me: me) }
                                .buttonStyle(.plain)
                                .listRowBackground(p.ground)
                                .listRowSeparatorTint(p.line)
                        }
                    }
                    .listStyle(.plain)
                    .searchable(text: $query, prompt: "Search chats")
                }
            }
            .background(p.ground)
            .navigationTitle("Chats")
            .navigationDestination(for: String.self) { id in
                ChatView(home: home, chatId: id, me: me)
            }
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button { showNew = true } label: { Image(systemName: "plus") }
                }
            }
            .task { await home.chats.refresh() }
        }
        .sheet(isPresented: $showNew) {
            NewChatSheet(home: home) { id in
                showNew = false
                path.append(id)
            }
        }
    }
}

private struct ChatRow: View {
    let chat: Chat
    let me: String
    @Environment(\.palette) private var p

    var body: some View {
        let others = chat.members.filter { $0.id != me }
        HStack(spacing: 12) {
            FaceStack(members: others, size: 44)
            VStack(alignment: .leading, spacing: 2) {
                HStack {
                    Text(chat.title(for: me)).font(.system(size: 16, weight: .bold)).foregroundStyle(p.ink).lineLimit(1)
                    Spacer()
                    if let last = chat.lastMessage {
                        Text(last.createdAt.date.when()).font(.caption).foregroundStyle(p.inkSoft)
                    }
                }
                HStack(spacing: 6) {
                    Text(chat.lastMessage.map { preview($0, me: me, group: chat.kind == .group) } ?? "No messages yet")
                        .font(.subheadline).foregroundStyle(p.inkSoft).lineLimit(1)
                    Spacer()
                    if chat.openRequests > 0 {
                        Text("\(chat.openRequests) pending")
                            .font(.caption.weight(.semibold)).foregroundStyle(p.accentDeep)
                            .padding(.horizontal, 7).padding(.vertical, 2)
                            .background(Capsule().fill(p.chosen))
                    }
                    CountBadge(n: chat.unread)
                }
            }
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
    }
}

struct NewChatSheet: View {
    let home: Home
    let onStarted: (String) -> Void
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: Set<MemberRef> = []
    @State private var name = ""
    @State private var act = Runner()

    private var agents: [Agent] { (home.agents.value ?? []).filter(\.connected) }
    private var friends: [Friend] { home.friends.value ?? [] }

    var body: some View {
        NavigationStack {
            Form {
                if agents.isEmpty && friends.isEmpty {
                    Text("Connect an agent or add a friend first.").foregroundStyle(p.inkSoft)
                }
                if !agents.isEmpty {
                    Section("Your agents") {
                        ForEach(agents) { agent in
                            pick(id: agent.id, name: agent.name, ref: MemberRef(.agent, agent.id))
                        }
                    }
                }
                if !friends.isEmpty {
                    Section("Friends") {
                        ForEach(friends) { friend in
                            pick(id: friend.id, name: friend.name, ref: MemberRef(.person, friend.id))
                        }
                    }
                }
                if chosen.count > 1 {
                    Section("Group name") {
                        Field(text: $name, prompt: "What's this group about?")
                    }
                }
                if let error = act.error { ProblemBanner(error) }
            }
            .navigationTitle("New chat")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Start") { start() }.disabled(chosen.isEmpty || act.busy)
                }
            }
            .task { await home.agents.refresh(); await home.friends.refresh() }
        }
    }

    private func pick(id: String, name: String, ref: MemberRef) -> some View {
        Button {
            if chosen.contains(ref) { chosen.remove(ref) } else { chosen.insert(ref) }
        } label: {
            HStack(spacing: 10) {
                Image(systemName: chosen.contains(ref) ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(chosen.contains(ref) ? p.accent : p.inkSoft)
                Avatar(id: id, name: name, size: 30)
                Text(name).foregroundStyle(p.ink)
                Spacer()
            }
        }
        .buttonStyle(.plain)
    }

    private func start() {
        let group = chosen.count > 1
        let members = Array(chosen)
        let title = group ? (name.trimmingCharacters(in: .whitespaces).isEmpty ? "New group" : name.trimmingCharacters(in: .whitespaces)) : nil
        act.run(onDone: {}) {
            let chat = try await home.startChat(members, name: title)
            onStarted(chat.id)
        }
    }
}
