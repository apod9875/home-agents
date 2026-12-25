import Foundation
import Observation
import Security

/// Where credentials are kept, one for each server.
public protocol Vault: Sendable {
    func load(_ server: String) throws(Failure) -> String?
    func save(_ token: String, for server: String) throws(Failure)
}

public struct Keychain: Vault {
    private let service: String

    public init(service: String) { self.service = service }

    private func item(_ server: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: server]
    }

    public func load(_ server: String) throws(Failure) -> String? {
        var found: CFTypeRef?
        let status = SecItemCopyMatching(item(server).merging([kSecReturnData: true]) { $1 } as CFDictionary, &found)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = found as? Data else { throw Self.failure(status) }
        return String(decoding: data, as: UTF8.self)
    }

    public func save(_ token: String, for server: String) throws(Failure) {
        let value: [CFString: Any] = [
            kSecValueData: Data(token.utf8),
            // Never in a backup or on another device.
            kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]
        var status = SecItemUpdate(item(server) as CFDictionary, value as CFDictionary)
        if status == errSecItemNotFound { status = SecItemAdd(item(server).merging(value) { $1 } as CFDictionary, nil) }
        guard status == errSecSuccess else { throw Self.failure(status) }
    }

    private static func failure(_ status: OSStatus) -> Failure {
        let reason = SecCopyErrorMessageString(status, nil) as String? ?? "error \(status)"
        return Failure("keychain", "The keychain couldn't be used: \(reason)")
    }
}

/// Opens the app without a sign-in: the first launch makes an account, later ones use it.
@MainActor @Observable
public final class Session {
    public enum State {
        case opening
        case open(Home)
        case failed(Failure)
    }

    public static let defaultServer = "http://127.0.0.1:8787"

    public private(set) var state = State.opening
    public private(set) var server: String

    private let vault: any Vault
    private let settings: UserDefaults
    private let deviceName: String
    @ObservationIgnored private var changing = false
    @ObservationIgnored private var live: Task<Void, Never>?

    public init(vault: any Vault, settings: UserDefaults = .standard, deviceName: String) {
        self.vault = vault
        self.settings = settings
        self.deviceName = deviceName
        server = settings.string(forKey: "server") ?? Self.defaultServer
    }

    /// One change at a time, so a first launch can't make two accounts.
    private func change(_ work: () async throws(Failure) -> Void) async throws(Failure) {
        guard !changing else { throw Failure("busy", "Still working on the last change.") }
        changing = true
        defer { changing = false }
        try await work()
    }

    public func open() async {
        do {
            try await change { () throws(Failure) in try await open(server) }
        } catch {
            if error.code != "busy" { state = .failed(error) }
        }
    }

    /// A new account, after this device was removed from its old one.
    public func startOver() async throws(Failure) {
        try await change { () throws(Failure) in try await create(on: server) }
    }

    public func link(_ code: String) async throws(Failure) {
        try await change { () throws(Failure) in
            let made: NewSession = try await Client(server: server).call(.post, "devices", "link", body: ["code": code, "deviceName": deviceName])
            try keep(made, on: server)
        }
    }

    public func recover(_ key: String) async throws(Failure) {
        try await change { () throws(Failure) in
            let made: NewSession = try await Client(server: server).call(.post, "accounts", "recover", body: ["recoveryKey": key, "deviceName": deviceName])
            try keep(made, on: server)
        }
    }

    /// The credential for the old server stays saved, for a way back.
    public func use(server address: String) async throws(Failure) {
        var address = address.trimmingCharacters(in: .whitespacesAndNewlines)
        while address.hasSuffix("/") { address.removeLast() }
        try await change { () throws(Failure) in
            try await open(address)
            settings.set(address, forKey: "server")
            server = address
        }
    }

    private func open(_ server: String) async throws(Failure) {
        guard let token = try vault.load(server) else { return try await create(on: server) }
        let client = try Client(server: server, token: token)
        enter(client, try await client.person())
    }

    private func create(on server: String) async throws(Failure) {
        let made: NewSession = try await Client(server: server).call(.post, "accounts", body: ["deviceName": deviceName])
        try keep(made, on: server)
    }

    private func keep(_ made: NewSession, on server: String) throws(Failure) {
        try vault.save(made.token, for: server)
        enter(try Client(server: server, token: made.token), made.account)
    }

    private func enter(_ client: Client, _ account: Account) {
        let home = Home(client: client, account: account)
        live?.cancel()
        live = Task { [weak self] in
            await home.stayLive()
            // It ends by itself only when this device was removed from the account.
            if !Task.isCancelled { self?.state = .failed(Failure("unauthorized", "This device was removed from its account.")) }
        }
        state = .open(home)
    }
}
