import SwiftUI
import Foundation
import HomeAgentsKit
import UniformTypeIdentifiers

func styleName(_ style: WorkStyle) -> String {
    switch style {
    case .onCall: "On call"
    case .coordinator: "Lead"
    case .makerReviewer: "Do and check"
    case .relay: "Relay"
    case .roundTable: "Everyone"
    case .custom: "Custom"
    }
}

struct GroupDetailsView: View {
    let home: Home
    let chat: Chat
    let me: String
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var name: String
    @State private var adding = false
    @State private var leaving = false
    @State private var notes = false
    @State private var tasks = false
    @State private var files = false
    @State private var act = Runner()

    init(home: Home, chat: Chat, me: String) {
        self.home = home
        self.chat = chat
        self.me = me
        _name = State(initialValue: chat.name ?? "")
    }

    private var convo: Conversation { home.conversation(chat.id) }
    private var owner: Bool { chat.ownerId == me }

    var body: some View {
        NavigationStack {
            Form {
                Section("Group name") {
                    Field(text: $name, prompt: "Group name")
                    Btn("Save", kind: .main, busy: act.busy, enabled: !name.trimmingCharacters(in: .whitespaces).isEmpty && name != chat.name) {
                        act.run { try await home.change(chat, name: name.trimmingCharacters(in: .whitespaces)) }
                    }
                }

                Section {
                    HStack {
                        Btn("Notes") { notes = true }
                        Btn("Tasks") { tasks = true }
                        Btn("Files") { files = true }
                    }
                    Text("Work style: \(styleName(chat.style))").font(.subheadline).foregroundStyle(p.inkSoft)
                }

                Section("Members") {
                    ForEach(chat.members) { member in
                        HStack(spacing: 10) {
                            Avatar(member, size: 34)
                            Text(member.id == me ? "\(member.name) (you)" : member.name).foregroundStyle(p.ink)
                            Spacer()
                            if member.id == me {
                                Btn("Leave", kind: .quiet) { leaving = true }
                            } else if owner {
                                Btn("Remove", kind: .quiet) {
                                    act.run { try await home.remove(member.ref, from: chat) }
                                }
                            }
                        }
                    }
                    Btn("Add members", icon: "plus") { adding = true }
                }
                if let error = act.error { Section { ProblemBanner(error) } }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("Group")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .confirmationDialog("Leave this group?", isPresented: $leaving, titleVisibility: .visible) {
                Button("Leave", role: .destructive) {
                    act.run(onDone: { dismiss() }) { try await home.remove(MemberRef(.person, me), from: chat) }
                }
            } message: {
                Text("You stop getting its messages. Your agents stay unless you remove them.")
            }
            .sheet(isPresented: $adding) { AddMembersSheet(home: home, chat: chat) }
            .sheet(isPresented: $notes) { NotesSheet(convo: convo) }
            .sheet(isPresented: $tasks) { TasksSheet(convo: convo) }
            .sheet(isPresented: $files) { FilesSheet(home: home, convo: convo) }
        }
    }
}

private struct AddMembersSheet: View {
    let home: Home
    let chat: Chat
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: Set<MemberRef> = []
    @State private var act = Runner()

    var body: some View {
        let here = Set(chat.members.map(\.id))
        let agents = (home.agents.value ?? []).filter { $0.connected && !here.contains($0.id) }
        let friends = (home.friends.value ?? []).filter { !here.contains($0.id) }
        NavigationStack {
            Form {
                if agents.isEmpty && friends.isEmpty {
                    Text("Everyone you can add is already here.").foregroundStyle(p.inkSoft)
                }
                if !agents.isEmpty {
                    Section("Your agents") {
                        ForEach(agents) { agent in pick(id: agent.id, name: agent.name, ref: MemberRef(.agent, agent.id)) }
                    }
                }
                if !friends.isEmpty {
                    Section("Friends") {
                        ForEach(friends) { friend in pick(id: friend.id, name: friend.name, ref: MemberRef(.person, friend.id)) }
                    }
                }
                if let error = act.error { ProblemBanner(error) }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("Add members")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Add") {
                        act.run(onDone: { dismiss() }) { try await home.add(Array(chosen), to: chat) }
                    }
                    .disabled(chosen.isEmpty || act.busy)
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
}

private struct NotesSheet: View {
    let convo: Conversation
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var noteBody = ""
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            Form {
                Section("New note") {
                    Field(text: $title, prompt: "Title")
                    Field(text: $noteBody, prompt: "Text", multiline: true)
                    Btn("Add note", kind: .main, busy: act.busy, enabled: !title.trimmingCharacters(in: .whitespaces).isEmpty) {
                        act.run(onDone: { title = ""; noteBody = "" }) {
                            try await convo.saveNote(title: title.trimmingCharacters(in: .whitespaces), body: noteBody.trimmingCharacters(in: .whitespaces), url: nil)
                        }
                    }
                    if let error = act.error { ProblemBanner(error) }
                }
                Section {
                    let list = convo.notes.value ?? []
                    if list.isEmpty {
                        Text("No notes yet. Agents read notes too.").foregroundStyle(p.inkSoft)
                    } else {
                        ForEach(list) { note in NoteRow(convo: convo, note: note) }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("Notes")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task { await convo.notes.refresh() }
        }
    }
}

private struct NoteRow: View {
    let convo: Conversation
    let note: Note
    @Environment(\.palette) private var p
    @State private var act = Runner()
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                Text(note.title).font(.system(size: 15, weight: .bold)).foregroundStyle(p.ink)
                Spacer()
                Button { act.run { try await convo.delete(note) } } label: { Image(systemName: "trash") }
                    .buttonStyle(.plain).foregroundStyle(p.inkSoft)
            }
            if !note.body.isEmpty { Text(note.body).font(.subheadline).foregroundStyle(p.inkSoft) }
            Text("\(note.author.name), \(note.updatedAt.date.when())").font(.caption).foregroundStyle(p.inkSoft)
        }
    }
}

private struct TasksSheet: View {
    let convo: Conversation
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var title = ""
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            Form {
                Section("New task") {
                    HStack {
                        Field(text: $title, prompt: "What needs doing?")
                        Btn("Add", kind: .main, busy: act.busy, enabled: !title.trimmingCharacters(in: .whitespaces).isEmpty) {
                            act.run(onDone: { title = "" }) { try await convo.addTodo(title.trimmingCharacters(in: .whitespaces)) }
                        }
                    }
                    if let error = act.error { ProblemBanner(error) }
                }
                Section {
                    let list = convo.todos.value ?? []
                    if list.isEmpty {
                        Text("No tasks yet. Agents can add and finish tasks too.").foregroundStyle(p.inkSoft)
                    } else {
                        ForEach(list) { todo in TaskRow(convo: convo, todo: todo) }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("Tasks")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task { await convo.todos.refresh() }
        }
    }
}

private struct TaskRow: View {
    let convo: Conversation
    let todo: Todo
    @Environment(\.palette) private var p
    @State private var act = Runner()

    private func label(_ status: TodoStatus) -> String {
        switch status { case .todo: "To do"; case .doing: "Doing"; case .done: "Done" }
    }

    var body: some View {
        HStack {
            Text(todo.title).foregroundStyle(todo.status == .done ? p.inkSoft : p.ink)
            Spacer()
            Menu(label(todo.status)) {
                ForEach(TodoStatus.allCases, id: \.self) { next in
                    Button(label(next)) { act.run { try await convo.change(todo, TodoChange(status: next)) } }
                }
            }
            .foregroundStyle(p.inkSoft)
            Button { act.run { try await convo.delete(todo) } } label: { Image(systemName: "trash") }
                .buttonStyle(.plain).foregroundStyle(p.inkSoft)
        }
    }
}

private struct FilesSheet: View {
    let home: Home
    let convo: Conversation
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var picking = false
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Btn("Add files", icon: "plus", kind: .main) { picking = true }
                    if let error = act.error { ProblemBanner(error) }
                }
                Section {
                    let list = convo.files.value ?? []
                    if list.isEmpty {
                        Text("No files yet. Files sent in messages show up here too.").foregroundStyle(p.inkSoft)
                    } else {
                        ForEach(list) { file in FileRow(convo: convo, file: file) }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("Files")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task { await convo.files.refresh() }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
                if case .success(let urls) = result {
                    for url in urls {
                        act.run {
                            let scoped = url.startAccessingSecurityScopedResource()
                            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                            let data = (try? Data(contentsOf: url)) ?? Data()
                            let mime = (UTType(filenameExtension: url.pathExtension)?.preferredMIMEType) ?? "application/octet-stream"
                            let attachment = try await home.client.upload(data, name: url.lastPathComponent, mime: mime)
                            try await convo.share(attachment)
                        }
                    }
                }
            }
        }
    }
}

private struct FileRow: View {
    let convo: Conversation
    let file: SharedFile
    @Environment(\.palette) private var p
    @State private var act = Runner()
    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(file.name).foregroundStyle(p.ink)
                Text("\(file.sender.name), \(sizeText(file.size))").font(.caption).foregroundStyle(p.inkSoft)
            }
            Spacer()
            Button { act.run { try await convo.delete(file) } } label: { Image(systemName: "trash") }
                .buttonStyle(.plain).foregroundStyle(p.inkSoft)
        }
    }
}
