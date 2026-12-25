import Observation

/// Something loaded from the server and kept fresh by live events.
@MainActor @Observable
public final class Listing<Value: Sendable> {
    public private(set) var value: Value?
    /// Why the last attempt failed. An older value stays.
    public private(set) var failure: Failure?

    @ObservationIgnored private let ask: @MainActor () async throws(Failure) -> Value
    @ObservationIgnored private var running: Task<Void, Never>?
    @ObservationIgnored private var again = false
    @ObservationIgnored private var used = false

    init(_ ask: @escaping @MainActor () async throws(Failure) -> Value) {
        self.ask = ask
    }

    /// Ask the server. An answer already on its way may be older than what changed, so then
    /// this asks once more after it, however many changes came in between.
    public func refresh() async {
        used = true
        again = true
        let task = running ?? Task {
            while again {
                again = false
                do throws(Failure) {
                    value = try await ask()
                    failure = nil
                } catch {
                    failure = error
                }
            }
            running = nil
        }
        running = task
        await task.value
    }

    /// For live events: only what a screen has asked for is worth loading again.
    func changed() {
        if used { Task { await refresh() } }
    }
}
