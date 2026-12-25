import Foundation
import Synchronization

/// Why something didn't work, in words that can be shown.
public struct Failure: LocalizedError, Hashable, Sendable {
    public let code: String
    public let message: String

    public init(_ code: String, _ message: String) {
        self.code = code
        self.message = message
    }

    public init(_ error: any Error) {
        self = switch error {
        case let failure as Failure: failure
        case is CancellationError: Failure("cancelled", "Cancelled.")
        case let error as URLError where error.code == .cancelled: Failure("cancelled", "Cancelled.")
        case is URLError: Failure("network", "Couldn't reach the server.")
        case is DecodingError: Failure("answer", "The server sent an answer this version doesn't understand.")
        default: Failure("unknown", error.localizedDescription)
        }
    }

    public var errorDescription: String? { message }
    /// The credential itself was refused, so trying again is pointless.
    public var isUnauthorized: Bool { code == "unauthorized" }
}

public enum Method: String, Sendable {
    case get = "GET", post = "POST", put = "PUT", patch = "PATCH", delete = "DELETE"
}

/// An answer without content.
public struct Nothing: Codable, Sendable {}

public struct Client: Sendable {
    public let server: URL
    private let token: String?

    /// Nothing is kept on disk: no cookies, no cache.
    private static let http: URLSession = {
        let settings = URLSessionConfiguration.ephemeral
        settings.urlCache = nil
        settings.httpShouldSetCookies = false
        return URLSession(configuration: settings)
    }()

    public init(server address: String, token: String? = nil) throws(Failure) {
        let address = address.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let server = URL(string: address), let host = server.host(), !host.isEmpty,
              ["http", "https"].contains(server.scheme?.lowercased())
        else { throw Failure("address", "The server address isn't valid. It starts with http:// or https://.") }
        self.server = server
        self.token = token
    }

    /// Path parts are escaped, so an id can never point at another address.
    private func request(_ method: Method, _ path: [String], _ query: [String: String] = [:]) throws -> URLRequest {
        let plain = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_~")
        let escaped = { (text: String) in text.addingPercentEncoding(withAllowedCharacters: plain) ?? "" }
        guard var parts = URLComponents(url: server, resolvingAgainstBaseURL: true) else {
            throw Failure("address", "The server address isn't valid.")
        }
        while parts.percentEncodedPath.hasSuffix("/") { parts.percentEncodedPath.removeLast() }
        parts.percentEncodedPath += (["api", "v1"] + path.map(escaped)).map { "/" + $0 }.joined()
        parts.percentEncodedQuery = query.isEmpty ? nil : query.map { "\(escaped($0))=\(escaped($1))" }.joined(separator: "&")
        guard let url = parts.url else { throw Failure("address", "The server address isn't valid.") }
        var request = URLRequest(url: url)
        request.httpMethod = method.rawValue
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        return request
    }

    private func answer(_ result: (Data, URLResponse)) throws -> Data {
        let (data, response) = result
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200 ..< 300).contains(status) else {
            struct Refusal: Decodable {
                struct Info: Decodable { let code: String, message: String }
                let error: Info
            }
            guard let refusal = try? JSONDecoder().decode(Refusal.self, from: data) else {
                throw Failure("unknown", "The server answered \(status).")
            }
            throw Failure(refusal.error.code, refusal.error.message)
        }
        return data
    }

    @discardableResult
    public func call<Answer: Decodable>(
        _ method: Method, _ path: String..., query: [String: String] = [:], body: (any Encodable)? = nil
    ) async throws(Failure) -> Answer {
        do {
            var request = try request(method, path, query)
            if let body {
                request.httpBody = try JSONEncoder().encode(body)
                request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            }
            let data = try answer(try await Self.http.data(for: request))
            return try JSONDecoder().decode(Answer.self, from: data.isEmpty ? Data("{}".utf8) : data)
        } catch {
            throw Failure(error)
        }
    }

    public func upload(_ data: Data, name: String, mime: String) async throws(Failure) -> Attachment {
        do {
            var request = try request(.post, ["uploads"], ["name": name])
            request.setValue(mime, forHTTPHeaderField: "Content-Type")
            return try JSONDecoder().decode(Attachment.self, from: try answer(try await Self.http.upload(for: request, from: data)))
        } catch {
            throw Failure(error)
        }
    }

    public func download(_ id: String) async throws(Failure) -> Data {
        do {
            return try answer(try await Self.http.data(for: try request(.get, ["uploads", id])))
        } catch {
            throw Failure(error)
        }
    }

    /// Passes on live events until the connection is gone.
    public func listen(_ onEvent: @MainActor (LiveEvent) -> Void) async {
        guard var request = try? request(.get, ["ws"]), let url = request.url,
              var parts = URLComponents(url: url, resolvingAgainstBaseURL: true) else { return }
        parts.scheme = parts.scheme?.lowercased() == "https" ? "wss" : "ws"
        request.url = parts.url
        let socket = Self.http.webSocketTask(with: request)
        let heard = Heard()
        socket.resume()
        await withTaskCancellationHandler {
            await withTaskGroup(of: Void.self) { group in
                group.addTask {
                    // A connection can die without a word, for example when a laptop sleeps.
                    while (try? await Task.sleep(for: .seconds(30))) != nil {
                        guard heard.isRecent else { return socket.cancel() }
                        socket.sendPing { error in if error == nil { heard.now() } }
                    }
                }
                while let frame = try? await socket.receive() {
                    heard.now()
                    // A newer server may send kinds this version doesn't know.
                    if case .string(let text) = frame, let event = try? JSONDecoder().decode(LiveEvent.self, from: Data(text.utf8)) {
                        await onEvent(event)
                    }
                }
                group.cancelAll()
            }
        } onCancel: {
            socket.cancel()
        }
    }
}

/// When the other side was last heard from.
private final class Heard: Sendable {
    private let last = Mutex(ContinuousClock.now)

    func now() { last.withLock { $0 = .now } }
    var isRecent: Bool { last.withLock { $0.duration(to: .now) < .seconds(75) } }
}
