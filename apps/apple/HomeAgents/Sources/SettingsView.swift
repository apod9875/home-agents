import SwiftUI
import Foundation
import HomeAgentsKit

private let keyScopes: [(String, String)] = [
    ("chats:read", "Read chats"),
    ("chats:write", "Send messages and change chats"),
    ("agents:read", "See your agents"),
    ("agents:write", "Connect and change agents"),
]

struct SettingsView: View {
    let session: Session
    let home: Home
    @Environment(\.palette) private var p
    @State private var name = ""
    @State private var address = ""
    @State private var nameAct = Runner()
    @State private var serverAct = Runner()
    @State private var linking = false
    @State private var newKey = false
    @State private var newRecovery = false

    var body: some View {
        NavigationStack {
            Form {
                Section("Your name") {
                    Field(text: $name, prompt: home.account.name)
                    Btn("Save", kind: .main, busy: nameAct.busy, enabled: !name.trimmingCharacters(in: .whitespaces).isEmpty && name != home.account.name) {
                        nameAct.run { try await home.rename(name.trimmingCharacters(in: .whitespaces)) }
                    }
                    if let error = nameAct.error { ProblemBanner(error) }
                }

                Section("Devices") {
                    if let devices = home.devices.value {
                        ForEach(devices) { device in DeviceRow(home: home, device: device) }
                    } else {
                        Text("Loading…").foregroundStyle(p.inkSoft)
                    }
                    Btn("Link another device", icon: "plus") { linking = true }
                }

                Section("Recovery key") {
                    Text(home.account.hasRecoveryKey
                         ? "You have a recovery key. It's the only way back if every device is lost."
                         : "You have no recovery key yet. It's the only way back if every device is lost.")
                        .font(.subheadline).foregroundStyle(p.inkSoft)
                    Btn("Show a new recovery key") { newRecovery = true }
                }

                Section("API keys") {
                    if let keys = home.apiKeys.value {
                        if keys.isEmpty {
                            Text("No keys yet. Keys let scripts and integrations reach your account.").foregroundStyle(p.inkSoft)
                        } else {
                            ForEach(keys) { key in KeyRow(home: home, key: key) }
                        }
                    } else {
                        Text("Loading…").foregroundStyle(p.inkSoft)
                    }
                    Btn("New key", icon: "plus") { newKey = true }
                }

                Section("Server address") {
                    Field(text: $address, prompt: Session.defaultServer)
                    Btn("Use this server", busy: serverAct.busy, enabled: address.trimmingCharacters(in: .whitespaces) != session.server) {
                        serverAct.run { try await session.use(server: address.trimmingCharacters(in: .whitespaces)) }
                    }
                    if let error = serverAct.error { ProblemBanner(error) }
                }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("Settings")
            .task {
                await home.devices.refresh()
                await home.apiKeys.refresh()
                if name.isEmpty { name = home.account.name }
                if address.isEmpty { address = session.server }
            }
        }
        .sheet(isPresented: $linking) { LinkSheet(home: home) }
        .sheet(isPresented: $newKey) { KeySheet(home: home) }
        .sheet(isPresented: $newRecovery) { RecoverySheet(home: home) }
    }
}

private struct DeviceRow: View {
    let home: Home
    let device: Device
    @Environment(\.palette) private var p
    @State private var removing = false
    @State private var act = Runner()

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(device.name).font(.system(size: 15, weight: .semibold)).foregroundStyle(p.ink)
                Text(device.current ? "This device" : (device.lastSeenAt.map { "Last seen \($0.date.when())" } ?? "New"))
                    .font(.subheadline).foregroundStyle(p.inkSoft)
            }
            Spacer()
            if !device.current {
                Btn("Remove", kind: .quiet) { removing = true }
            }
        }
        .confirmationDialog("Remove \(device.name)?", isPresented: $removing, titleVisibility: .visible) {
            Button("Remove", role: .destructive) { act.run { try await home.remove(device) } }
        } message: {
            Text("That device loses access to this account.")
        }
    }
}

private struct KeyRow: View {
    let home: Home
    let key: APIKey
    @Environment(\.palette) private var p
    @State private var revoking = false
    @State private var act = Runner()

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(key.name).font(.system(size: 15, weight: .semibold)).foregroundStyle(p.ink)
                Text(key.scopes.joined(separator: ", ")).font(.subheadline).foregroundStyle(p.inkSoft)
            }
            Spacer()
            Btn("Revoke", kind: .quiet) { revoking = true }
        }
        .confirmationDialog("Revoke \(key.name)?", isPresented: $revoking, titleVisibility: .visible) {
            Button("Revoke", role: .destructive) { act.run { try await home.revoke(key) } }
        } message: {
            Text("Anything using this key stops working at once.")
        }
    }
}

private struct LinkSheet: View {
    let home: Home
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var code: String?
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 14) {
                if let made = code {
                    Text("Enter this code on the other device within 10 minutes.").foregroundStyle(p.inkSoft)
                    Text(made).font(.system(size: 28, weight: .bold)).foregroundStyle(p.ink).textSelection(.enabled)
                } else if let error = act.error {
                    ProblemBanner(error)
                } else {
                    Text("Making a code…").foregroundStyle(p.inkSoft)
                }
                Spacer()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(20)
            .background(p.ground)
            .navigationTitle("Link another device")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task { act.run { code = try await home.newLinkCode().code } }
        }
    }
}

private struct RecoverySheet: View {
    let home: Home
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var key: String?
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let secret = key {
                        Text("Save this. It's the only way back if every device is lost.").foregroundStyle(p.inkSoft)
                        Text(secret)
                            .font(.system(.body, design: .monospaced)).foregroundStyle(p.ink).textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(12).background(p.side)
                            .clipShape(RoundedRectangle(cornerRadius: Radius.small))
                            .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.line, lineWidth: 1))
                        Btn("Copy", icon: "doc.on.doc", kind: .main, wide: true) { copyToPasteboard(secret) }
                    } else {
                        Text("A new recovery key replaces any earlier one. Save it somewhere safe — it's shown only once.").foregroundStyle(p.inkSoft)
                        if let error = act.error { ProblemBanner(error) }
                        Btn("Show a new recovery key", kind: .main, wide: true, busy: act.busy) {
                            act.run { key = try await home.newRecoveryKey() }
                        }
                    }
                }
                .padding(20)
            }
            .background(p.ground)
            .navigationTitle("Recovery key")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
    }
}

private struct KeySheet: View {
    let home: Home
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var scopes: Set<String> = ["chats:read"]
    @State private var made: CreatedAPIKey?
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            Form {
                if let result = made {
                    Section {
                        Text("Copy this secret now. It's shown only once.").foregroundStyle(p.inkSoft)
                        Text(result.secret).font(.system(.body, design: .monospaced)).foregroundStyle(p.ink).textSelection(.enabled)
                        Btn("Copy", icon: "doc.on.doc", kind: .main) { copyToPasteboard(result.secret) }
                    }
                } else {
                    Section("Name") { Field(text: $name, prompt: "What's it for?") }
                    Section("What it can do") {
                        ForEach(keyScopes, id: \.0) { value, label in
                            Button {
                                if scopes.contains(value) { scopes.remove(value) } else { scopes.insert(value) }
                            } label: {
                                HStack {
                                    Image(systemName: scopes.contains(value) ? "checkmark.square.fill" : "square")
                                        .foregroundStyle(scopes.contains(value) ? p.accent : p.inkSoft)
                                    Text(label).foregroundStyle(p.ink)
                                    Spacer()
                                }
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    if let error = act.error { Section { ProblemBanner(error) } }
                }
            }
            .scrollContentBackground(.hidden)
            .background(p.ground)
            .navigationTitle("New API key")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() } }
                if made == nil {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Create") {
                            act.run { made = try await home.createAPIKey(name.trimmingCharacters(in: .whitespaces), scopes: Array(scopes)) }
                        }
                        .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty || scopes.isEmpty || act.busy)
                    }
                }
            }
        }
    }
}
