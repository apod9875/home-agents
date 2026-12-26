import SwiftUI
import Foundation
import HomeAgentsKit

struct AgentsView: View {
    let home: Home
    @Environment(\.palette) private var p
    @State private var connecting = false
    @State private var editing: Agent?

    var body: some View {
        NavigationStack {
            Group {
                if home.agents.value == nil {
                    LoadingView()
                } else if (home.agents.value ?? []).isEmpty {
                    FirstAgent { connecting = true }
                } else {
                    List {
                        ForEach(home.agents.value ?? []) { agent in
                            Button { editing = agent } label: { AgentRow(agent: agent) }
                                .buttonStyle(.plain)
                                .listRowBackground(p.ground)
                        }
                    }
                    .listStyle(.plain)
                }
            }
            .background(p.ground)
            .navigationTitle("Agents")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button { connecting = true } label: { Label("Connect", systemImage: "plus") }
                }
            }
            .task { await home.agents.refresh() }
        }
        .sheet(isPresented: $connecting) { ConnectSheet(home: home) }
        .sheet(item: $editing) { agent in AgentSheet(home: home, agent: agent) }
    }
}

private struct FirstAgent: View {
    let onConnect: () -> Void
    @Environment(\.palette) private var p
    var body: some View {
        VStack(spacing: 12) {
            Text("Connect your first agent").font(.title3.bold()).foregroundStyle(p.ink)
            Text("Copy one setup message to Claude Code, Codex, Gemini or any agent that can call an API, run a command, or use MCP.")
                .foregroundStyle(p.inkSoft).multilineTextAlignment(.center)
            Btn("Connect an agent", icon: "plus", kind: .main, action: onConnect)
        }
        .padding(28)
        .frame(maxHeight: .infinity, alignment: .center)
    }
}

private struct AgentRow: View {
    let agent: Agent
    @Environment(\.palette) private var p
    var body: some View {
        HStack(spacing: 12) {
            Avatar(id: agent.id, name: agent.name, size: 44)
            VStack(alignment: .leading, spacing: 2) {
                Text(agent.name).font(.system(size: 16, weight: .bold)).foregroundStyle(p.ink)
                Text(agent.intro.isEmpty ? kindName(agent.kind) : agent.intro).font(.subheadline).foregroundStyle(p.inkSoft).lineLimit(1)
            }
            Spacer()
            VStack(alignment: .trailing, spacing: 2) {
                Text(kindName(agent.kind)).font(.footnote).foregroundStyle(p.ink)
                Text(agent.connected ? "Active now" : "Not connected").font(.caption).foregroundStyle(agent.connected ? p.good : p.inkSoft)
            }
        }
        .padding(.vertical, 4)
        .contentShape(Rectangle())
    }
}

private struct ConnectSheet: View {
    let home: Home
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var code: PairingCode?
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let made = code {
                        Text("Copy this message and give it to your agent. The code works for 24 hours and up to \(made.maxAgents) agents.")
                            .foregroundStyle(p.inkSoft)
                        Text(made.message)
                            .font(.callout).foregroundStyle(p.ink).textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(12).background(p.side)
                            .clipShape(RoundedRectangle(cornerRadius: Radius.small))
                            .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.line, lineWidth: 1))
                        Btn("Copy message", icon: "doc.on.doc", kind: .main, wide: true) { copyToPasteboard(made.message) }
                    } else if let error = act.error {
                        ProblemBanner(error)
                    } else {
                        Text("Making a code…").foregroundStyle(p.inkSoft)
                    }
                }
                .padding(20)
            }
            .background(p.ground)
            .navigationTitle("Connect an agent")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task { act.run { code = try await home.newPairingCode() } }
        }
    }
}

private struct AgentSheet: View {
    let home: Home
    let agent: Agent
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var name: String
    @State private var intro: String
    @State private var removing = false
    @State private var act = Runner()

    init(home: Home, agent: Agent) {
        self.home = home
        self.agent = agent
        _name = State(initialValue: agent.name)
        _intro = State(initialValue: agent.intro)
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    LabeledField("Name", text: $name)
                    FieldLabel("Introduction")
                    Field(text: $intro, multiline: true)
                    Text(agent.connected ? "Active now" : "Not connected").font(.subheadline).foregroundStyle(agent.connected ? p.good : p.inkSoft)
                    if let error = act.error { ProblemBanner(error) }
                    Btn("Save", kind: .main, wide: true, busy: act.busy) {
                        act.run(onDone: { dismiss() }) {
                            try await home.change(agent, name: name.trimmingCharacters(in: .whitespaces), intro: intro.trimmingCharacters(in: .whitespaces))
                        }
                    }
                    if agent.connected {
                        Btn("Disconnect", kind: .plain, wide: true) {
                            act.run(onDone: { dismiss() }) { try await home.disconnect(agent) }
                        }
                    }
                    Btn("Remove agent", icon: "trash", kind: .danger, wide: true) { removing = true }
                }
                .padding(20)
            }
            .background(p.ground)
            .navigationTitle(agent.name)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { dismiss() } } }
            .confirmationDialog("Remove \(agent.name)?", isPresented: $removing, titleVisibility: .visible) {
                Button("Remove agent", role: .destructive) {
                    act.run(onDone: { dismiss() }) { try await home.remove(agent) }
                }
            } message: {
                Text("It's taken out of your agents and every chat. This can't be undone.")
            }
        }
    }
}
