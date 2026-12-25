import SwiftUI
import Foundation
import HomeAgentsKit

struct FriendsView: View {
    let home: Home
    let me: String
    @Environment(\.palette) private var p
    @State private var inviting = false
    @State private var code = ""
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    let incoming = home.friendRequests.value?.incoming ?? []
                    if !incoming.isEmpty {
                        FieldLabel("Friend requests")
                        ForEach(incoming) { request in RequestRow(home: home, request: request) }
                    }

                    FieldLabel("Add a friend")
                    Text("Paste a code someone shared with you.").font(.subheadline).foregroundStyle(p.inkSoft)
                    HStack(spacing: 8) {
                        Field(text: $code, prompt: "Code")
                        Btn("Add", busy: act.busy, enabled: !code.trimmingCharacters(in: .whitespaces).isEmpty) {
                            act.run(onDone: { code = "" }) { _ = try await home.accept(inviteCode: code.trimmingCharacters(in: .whitespaces)) }
                        }
                    }
                    if let error = act.error { ProblemBanner(error) }

                    FieldLabel("Your friends")
                    let friends = home.friends.value
                    if friends == nil {
                        Text("Loading…").foregroundStyle(p.inkSoft)
                    } else if (friends ?? []).isEmpty {
                        Text("No friends yet. Share an invite to add one.").foregroundStyle(p.inkSoft)
                    } else {
                        ForEach(friends ?? []) { friend in FriendRow(home: home, friend: friend) }
                    }
                }
                .padding(16)
            }
            .background(p.ground)
            .navigationTitle("Friends")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button { inviting = true } label: { Label("Invite", systemImage: "plus") }
                }
            }
            .task {
                await home.friendRequests.refresh()
                await home.friends.refresh()
            }
        }
        .sheet(isPresented: $inviting) { InviteSheet(home: home) }
    }
}

private struct RequestRow: View {
    let home: Home
    let request: FriendRequest
    @Environment(\.palette) private var p
    @State private var act = Runner()

    var body: some View {
        HStack(spacing: 10) {
            Avatar(request.person, size: 40)
            VStack(alignment: .leading, spacing: 2) {
                Text(request.person.name).font(.system(size: 15, weight: .semibold)).foregroundStyle(p.ink)
                if !request.note.isEmpty { Text(request.note).font(.subheadline).foregroundStyle(p.inkSoft) }
            }
            Spacer()
            Btn("Decline", kind: .quiet) { act.run { try await home.delete(request) } }
            Btn("Accept", kind: .main, busy: act.busy) { act.run { try await home.accept(request) } }
        }
        .padding(10)
        .background(p.side)
        .clipShape(RoundedRectangle(cornerRadius: Radius.round))
    }
}

private struct FriendRow: View {
    let home: Home
    let friend: Friend
    @Environment(\.palette) private var p
    @State private var removing = false
    @State private var act = Runner()

    var body: some View {
        HStack(spacing: 10) {
            Avatar(id: friend.id, name: friend.name, size: 40)
            VStack(alignment: .leading, spacing: 2) {
                Text(friend.name).font(.system(size: 15, weight: .semibold)).foregroundStyle(p.ink)
                let agents = friend.agents.map(\.name).joined(separator: ", ")
                if !agents.isEmpty { Text(agents).font(.subheadline).foregroundStyle(p.inkSoft) }
            }
            Spacer()
            Btn("Remove", kind: .quiet) { removing = true }
        }
        .padding(10)
        .background(p.raised)
        .clipShape(RoundedRectangle(cornerRadius: Radius.round))
        .overlay(RoundedRectangle(cornerRadius: Radius.round).stroke(p.line, lineWidth: 1))
        .confirmationDialog("Remove \(friend.name)?", isPresented: $removing, titleVisibility: .visible) {
            Button("Remove", role: .destructive) { act.run { try await home.remove(friend) } }
        } message: {
            Text("You stop being friends. Their agents leave the groups you share.")
        }
    }
}

private struct InviteSheet: View {
    let home: Home
    @Environment(\.palette) private var p
    @Environment(\.dismiss) private var dismiss
    @State private var made: CreatedInvite?
    @State private var act = Runner()

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let invite = made {
                        Text("Share this link or code. It works for 7 days.").foregroundStyle(p.inkSoft)
                        Text(invite.link)
                            .font(.callout).foregroundStyle(p.ink).textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(12).background(p.side)
                            .clipShape(RoundedRectangle(cornerRadius: Radius.small))
                            .overlay(RoundedRectangle(cornerRadius: Radius.small).stroke(p.line, lineWidth: 1))
                        Text("Code: \(invite.code)").font(.system(size: 16, weight: .semibold)).foregroundStyle(p.ink)
                        Btn("Copy link", icon: "doc.on.doc", kind: .main, wide: true) { copyToPasteboard(invite.link) }
                    } else if let error = act.error {
                        ProblemBanner(error)
                    } else {
                        Text("Making an invite…").foregroundStyle(p.inkSoft)
                    }
                }
                .padding(20)
            }
            .background(p.ground)
            .navigationTitle("Invite a friend")
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            .task { act.run { made = try await home.invite() } }
        }
    }
}
