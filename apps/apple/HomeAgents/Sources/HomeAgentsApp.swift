import SwiftUI
import Foundation
import HomeAgentsKit
#if os(iOS)
import UIKit
#endif

@main
struct HomeAgentsApp: App {
    @State private var session = HomeAgentsApp.makeSession()

    var body: some Scene {
        WindowGroup {
            RootView(session: session)
        }
        #if os(macOS)
        .defaultSize(width: 440, height: 780)
        #endif
    }

    @MainActor static func makeSession() -> Session {
        let vault = Keychain(service: "io.github.apod9875.homeagents")
        return Session(vault: vault, deviceName: deviceName())
    }

    static func deviceName() -> String {
        #if os(iOS)
        return UIDevice.current.name
        #elseif os(macOS)
        return Host.current().localizedName ?? "Mac"
        #else
        return "Device"
        #endif
    }
}

struct RootView: View {
    let session: Session
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let palette = Palette.of(scheme)
        Group {
            switch session.state {
            case .opening:
                LoadingView()
            case .open(let home):
                MainView(session: session, home: home)
            case .failed(let failure):
                CannotOpenView(session: session, failure: failure)
            }
        }
        .environment(\.palette, palette)
        .background(palette.ground)
        .task { await session.open() }
    }
}

private enum Tab: Hashable {
    case chats, agents, friends, settings
}

struct MainView: View {
    let session: Session
    let home: Home
    @Environment(\.palette) private var p
    @State private var tab: Tab = .chats

    private var me: String { home.account.id }
    private var requests: Int { home.friendRequests.value?.incoming.count ?? 0 }

    var body: some View {
        TabView(selection: $tab) {
            ChatsView(home: home, me: me)
                .tabItem { Label("Chats", systemImage: "bubble.left.and.bubble.right") }
                .tag(Tab.chats)

            AgentsView(home: home)
                .tabItem { Label("Agents", systemImage: "cpu") }
                .tag(Tab.agents)

            FriendsView(home: home, me: me)
                .tabItem { Label("Friends", systemImage: "person.2") }
                .badge(requests)
                .tag(Tab.friends)

            SettingsView(session: session, home: home)
                .tabItem { Label("Settings", systemImage: "gearshape") }
                .tag(Tab.settings)
        }
        .tint(p.accent)
    }
}

struct CannotOpenView: View {
    let session: Session
    let failure: Failure
    @Environment(\.palette) private var p
    @State private var address: String = ""
    @State private var key = ""
    @State private var code = ""
    @State private var act = Runner()

    private var removed: Bool { failure.isUnauthorized }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text(removed ? "This device was removed" : "Can't reach your server")
                    .font(.title.bold()).foregroundStyle(p.ink)
                Text(removed
                     ? "It no longer has access to its account. Bring the account back, or start again with an empty one."
                     : "Home Agents needs its server to be running. Check the address, or try again.")
                    .foregroundStyle(p.inkSoft)
                ProblemBanner(act.error ?? failure)

                if removed {
                    LabeledField("Recovery key", text: $key, prompt: "Paste your recovery key")
                    Btn("Bring the account back", kind: .main, wide: true, busy: act.busy, enabled: !key.isEmpty) {
                        act.run { try await session.recover(key.trimmingCharacters(in: .whitespaces)) }
                    }
                    FieldLabel("Or a link code from another device")
                    LabeledField(nil, text: $code, prompt: "XXXX-XXXX")
                    Btn("Link this device", kind: .plain, wide: true, enabled: !code.isEmpty) {
                        act.run { try await session.link(code.trimmingCharacters(in: .whitespaces)) }
                    }
                    Btn("Start with an empty account", kind: .quiet, wide: true) {
                        act.run { try await session.startOver() }
                    }
                } else {
                    LabeledField("Server address", text: $address, prompt: Session.defaultServer)
                    Btn("Use this server", kind: .main, wide: true, busy: act.busy) {
                        act.run { try await session.use(server: address) }
                    }
                    Btn("Try again", kind: .plain, wide: true) { Task { await session.open() } }
                }
            }
            .padding(20)
        }
        .background(p.ground)
        .onAppear { if address.isEmpty { address = session.server } }
    }
}
