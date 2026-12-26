import SwiftUI
import Foundation
import HomeAgentsKit
import UniformTypeIdentifiers

struct ChatView: View {
    let home: Home
    let chatId: String
    let me: String
    @Environment(\.palette) private var p
    @State private var convo: Conversation?
    @State private var replyTo: Message?
    @State private var showDetails = false

    private var chat: Chat? { home.chats.value?.first { $0.id == chatId } }

    var body: some View {
        VStack(spacing: 0) {
            if let convo {
                WorkRail(convo: convo)
                Thread(convo: convo, me: me, group: chat?.kind == .group, replyTo: $replyTo)
                Composer(convo: convo, home: home, chat: chat, me: me, replyTo: $replyTo)
            } else {
                LoadingView()
            }
        }
        .background(p.ground)
        .navigationTitle(chat?.title(for: me) ?? "Chat")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .toolbar {
            if chat?.kind == .group {
                ToolbarItem(placement: .primaryAction) {
                    Button { showDetails = true } label: { Image(systemName: "info.circle") }
                }
            }
        }
        .task(id: chatId) {
            let c = home.conversation(chatId)
            convo = c
            await c.refresh()
            await c.work.refresh()
        }
        .sheet(isPresented: $showDetails) {
            if let chat { GroupDetailsView(home: home, chat: chat, me: me) }
        }
    }
}

private struct WorkRail: View {
    let convo: Conversation
    @Environment(\.palette) private var p

    var body: some View {
        let order: [TicketStatus] = [.waiting, .working, .done]
        let tickets = (convo.work.value ?? []).sorted { order.firstIndex(of: $0.status)! < order.firstIndex(of: $1.status)! }
        if !tickets.isEmpty {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(tickets) { ticket in Slip(ticket: ticket) }
                }
                .padding(.horizontal, 12).padding(.vertical, 8)
            }
            .background(p.ground)
        }
    }
}

private struct Slip: View {
    let ticket: Ticket
    @Environment(\.palette) private var p

    var body: some View {
        let (icon, word): (String, String) = switch ticket.status {
        case .waiting: ("hourglass", "Waiting")
        case .working: ("ellipsis.circle", "Working")
        case .done: ("checkmark.circle", "Done")
        }
        HStack(spacing: 8) {
            Avatar(ticket.agent, size: 28)
            VStack(alignment: .leading, spacing: 1) {
                Text(ticket.agent.name).font(.system(size: 13, weight: .semibold)).foregroundStyle(p.ink).lineLimit(1)
                HStack(spacing: 4) {
                    Image(systemName: icon).font(.system(size: 11)).foregroundStyle(p.inkSoft)
                    Text(word).font(.caption).foregroundStyle(p.inkSoft)
                }
            }
        }
        .padding(8)
        .background(p.side)
        .clipShape(RoundedRectangle(cornerRadius: Radius.small))
        .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.line, lineWidth: 1))
        .frame(maxWidth: 220)
    }
}

private struct Thread: View {
    let convo: Conversation
    let me: String
    let group: Bool
    @Binding var replyTo: Message?
    @Environment(\.palette) private var p
    @State private var act = Runner()

    var body: some View {
        let messages = convo.messages
        Group {
            if messages == nil {
                LoadingView()
            } else if (messages ?? []).isEmpty {
                EmptyState("No messages yet")
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 2) {
                            ForEach(Array((messages ?? []).enumerated()), id: \.element.id) { index, message in
                                let previous = index > 0 ? messages![index - 1] : nil
                                let newDay = previous == nil || previous!.createdAt.date.day() != message.createdAt.date.day()
                                let fresh = newDay || previous?.sender.id != message.sender.id
                                if newDay { DayMark(text: message.createdAt.date.day()) }
                                Bubble(message: message, me: me, group: group, fresh: fresh, onReply: { replyTo = message }, convo: convo)
                                    .id(message.id)
                            }
                        }
                        .padding(.horizontal, 12).padding(.vertical, 10)
                    }
                    .onChange(of: messages?.count ?? 0) {
                        if let last = messages?.last { withAnimation { proxy.scrollTo(last.id, anchor: .bottom) } }
                    }
                    .onAppear {
                        if let last = messages?.last { proxy.scrollTo(last.id, anchor: .bottom) }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .task(id: convo.messages?.last?.id) {
            if let last = convo.messages?.last { try? await convo.markRead(last.seq) }
        }
    }
}

private struct DayMark: View {
    let text: String
    @Environment(\.palette) private var p
    var body: some View {
        Text(text).font(.caption.weight(.semibold)).foregroundStyle(p.inkSoft)
            .frame(maxWidth: .infinity).padding(.vertical, 8)
    }
}

private struct Bubble: View {
    let message: Message
    let me: String
    let group: Bool
    let fresh: Bool
    let onReply: () -> Void
    let convo: Conversation
    @Environment(\.palette) private var p
    @State private var act = Runner()

    private var mine: Bool { message.sender.id == me }

    var body: some View {
        VStack(alignment: mine ? .trailing : .leading, spacing: 2) {
            if fresh {
                if mine {
                    Text("You  \(message.createdAt.date.clock)").font(.caption).foregroundStyle(p.inkSoft)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                } else {
                    HStack(spacing: 6) {
                        Avatar(message.sender, size: 26)
                        Text(message.sender.name).font(.system(size: 13, weight: .bold)).foregroundStyle(p.ink)
                        if message.sender.type == .agent { Text("Agent").font(.caption).foregroundStyle(p.inkSoft) }
                        Text(message.createdAt.date.clock).font(.caption).foregroundStyle(p.inkSoft)
                    }
                }
            }
            HStack {
                if mine { Spacer(minLength: 40) }
                VStack(alignment: .leading, spacing: 6) {
                    if message.recalled {
                        Text("Message recalled").italic().foregroundStyle(mine ? p.onMine.opacity(0.8) : p.inkSoft)
                    } else {
                        if !message.text.isEmpty {
                            Text(message.text).foregroundStyle(mine ? p.onMine : p.ink).textSelection(.enabled)
                        }
                        ForEach(message.attachments) { file in FileChip(file: file) }
                    }
                }
                .padding(.horizontal, 11).padding(.vertical, 7)
                .background(mine ? p.mine : p.bubble)
                .clipShape(RoundedRectangle(cornerRadius: 14))
                .contextMenu {
                    Button { onReply() } label: { Label("Reply", systemImage: "arrowshape.turn.up.left") }
                    if mine && !message.recalled {
                        Button(role: .destructive) {
                            act.run { try await convo.recall(message) }
                        } label: { Label("Recall", systemImage: "trash") }
                    }
                }
                if !mine { Spacer(minLength: 40) }
            }
            .padding(.leading, mine ? 0 : 32)
        }
        .padding(.top, fresh ? 8 : 1)
        .frame(maxWidth: .infinity, alignment: mine ? .trailing : .leading)
    }
}

private struct FileChip: View {
    let file: Attachment
    @Environment(\.palette) private var p
    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: "doc").foregroundStyle(p.inkSoft)
            Text(file.name).font(.subheadline).foregroundStyle(p.ink).lineLimit(1)
            Text(sizeText(file.size)).font(.caption).foregroundStyle(p.inkSoft)
        }
        .padding(.horizontal, 9).padding(.vertical, 6)
        .background(p.raised)
        .clipShape(RoundedRectangle(cornerRadius: Radius.small))
        .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.line, lineWidth: 1))
    }
}

private struct Composer: View {
    let convo: Conversation
    let home: Home
    let chat: Chat?
    let me: String
    @Binding var replyTo: Message?
    @Environment(\.palette) private var p
    @State private var text = ""
    @State private var attached: [Attachment] = []
    @State private var picking = false
    @State private var act = Runner()

    private var members: [Member] { chat?.members ?? [] }

    private var suggestions: [Member] {
        guard let mention = Mention(in: text, before: text.endIndex) else { return [] }
        return Array(mention.matches(in: members, except: me).prefix(6))
    }

    var body: some View {
        VStack(spacing: 6) {
            if !suggestions.isEmpty {
                VStack(spacing: 0) {
                    ForEach(suggestions) { member in
                        Button { insert(member) } label: {
                            HStack(spacing: 8) {
                                Avatar(member, size: 24)
                                Text(member.name).foregroundStyle(p.ink)
                                Spacer()
                            }
                            .padding(.horizontal, 10).padding(.vertical, 8)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .background(p.raised)
                .clipShape(RoundedRectangle(cornerRadius: Radius.small))
                .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.line, lineWidth: 1))
            }
            if let replyTo {
                HStack {
                    Text("Replying to \(replyTo.sender.name)").font(.subheadline).foregroundStyle(p.inkSoft).lineLimit(1)
                    Spacer()
                    Button { self.replyTo = nil } label: { Image(systemName: "xmark") }.buttonStyle(.plain).foregroundStyle(p.inkSoft)
                }
                .padding(.horizontal, 10).padding(.vertical, 6)
                .background(p.hover)
                .clipShape(RoundedRectangle(cornerRadius: Radius.small))
            }
            if !attached.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 6) {
                        ForEach(attached) { file in
                            HStack(spacing: 4) {
                                Text(file.name).font(.subheadline).foregroundStyle(p.ink).lineLimit(1)
                                Button { attached.removeAll { $0.id == file.id } } label: { Image(systemName: "xmark") }
                                    .buttonStyle(.plain).foregroundStyle(p.inkSoft)
                            }
                            .padding(.leading, 9).padding(.trailing, 6).padding(.vertical, 4)
                            .background(p.hover)
                            .clipShape(Capsule())
                        }
                    }
                }
            }
            HStack(alignment: .bottom, spacing: 4) {
                Button { picking = true } label: { Image(systemName: "paperclip").font(.system(size: 18)) }
                    .buttonStyle(.plain).foregroundStyle(p.inkSoft).padding(6)
                TextField("Write a message", text: $text, axis: .vertical)
                    .textFieldStyle(.plain)
                    .lineLimit(1...5)
                    .foregroundStyle(p.ink)
                    .padding(.horizontal, 4).padding(.vertical, 8)
                Button { send() } label: { Image(systemName: "paperplane.fill").font(.system(size: 18)) }
                    .buttonStyle(.plain).foregroundStyle(p.accent).padding(6)
                    .disabled(act.busy)
            }
            .background(p.raised)
            .clipShape(RoundedRectangle(cornerRadius: Radius.round))
            .overlay(RoundedRectangle(cornerRadius: Radius.round).stroke(p.fieldLine, lineWidth: 1))
            if let error = act.error { ProblemBanner(error) }
        }
        .padding(.horizontal, 10).padding(.vertical, 8)
        .background(p.ground)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            if case .success(let urls) = result { upload(urls) }
        }
    }

    private func insert(_ member: Member) {
        guard let mention = Mention(in: text, before: text.endIndex) else { return }
        let before = String(text[..<mention.start])
        text = before + "@\(member.name) "
    }

    private func upload(_ urls: [URL]) {
        for url in urls {
            act.run {
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                let data = (try? Data(contentsOf: url)) ?? Data()
                let mime = (UTType(filenameExtension: url.pathExtension)?.preferredMIMEType) ?? "application/octet-stream"
                let attachment = try await home.client.upload(data, name: url.lastPathComponent, mime: mime)
                attached.append(attachment)
            }
        }
    }

    private func send() {
        let body = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if body.isEmpty && attached.isEmpty { return }
        let mentions = members.filter { member in
            text.range(of: "(^|\\s)@\(NSRegularExpression.escapedPattern(for: member.name))(\\s|$)", options: .regularExpression) != nil
        }.map(\.ref)
        let draft = Draft(body, attachments: attached.map(\.id), replyTo: replyTo?.id, mentions: mentions)
        act.run(onDone: {
            text = ""
            attached = []
            replyTo = nil
        }) {
            _ = try await convo.send(draft)
        }
    }
}
