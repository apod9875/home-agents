import Testing
@testable import HomeAgentsKit

/// A server whose answers are sent by hand.
@MainActor private final class SlowServer {
    private(set) var asked = 0
    private var waiting: [CheckedContinuation<[String], Never>] = []

    func ask() async -> [String] {
        asked += 1
        return await withCheckedContinuation { waiting.append($0) }
    }

    func answer(_ value: [String]) async {
        while waiting.isEmpty { await Task.yield() }
        waiting.removeFirst().resume(returning: value)
    }
}

@MainActor @Test(.timeLimit(.minutes(1))) func aChangeDuringALoadIsAskedForAgainOnce() async {
    let server = SlowServer()
    let list = Listing { await server.ask() }
    let first = Task { await list.refresh() }
    while server.asked == 0 { await Task.yield() }
    list.changed()
    list.changed()
    for _ in 0 ..< 20 { await Task.yield() }
    await server.answer(["Maker"])
    await server.answer(["Maker", "Reviewer"])
    await first.value
    #expect(list.value == ["Maker", "Reviewer"])
    #expect(server.asked == 2)
}

@MainActor @Test func whatNoScreenAskedForIsNotLoaded() async {
    let server = SlowServer()
    let list = Listing { await server.ask() }
    list.changed()
    for _ in 0 ..< 20 { await Task.yield() }
    #expect(server.asked == 0)
}
