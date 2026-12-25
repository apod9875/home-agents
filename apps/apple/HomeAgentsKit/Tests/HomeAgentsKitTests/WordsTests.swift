import Foundation
import Testing
@testable import HomeAgentsKit

private func chat(_ members: [Member], name: String? = nil, style: WorkStyle = .onCall) -> Chat {
    Chat(id: "c", kind: .group, name: name, ownerId: "me", style: style, members: members, lastMessage: nil, unread: 0, openRequests: 0, createdAt: 0)
}

private let me = Member(.person, "me", name: "Alma")
private let ada = Member(.agent, "a", name: "Ada")
private let alan = Member(.agent, "b", name: "Alan")

@Suite struct Names {
    @Test func initialsInAnyScript() {
        #expect(["Build Bot", "codex", "سارة علي", "  "].map(initials) == ["BB", "CO", "سع", "?"])
    }

    @Test func agentKindsTheWayPeopleWriteThem() {
        #expect(["claude_code", "codex", "OpenClaw", "other"].map(kindName) == ["Claude Code", "Codex", "OpenClaw", "Agent"])
    }

    @Test func aChatIsNamedAfterTheOthersInIt() {
        #expect(chat([me, ada, alan]).title(for: "me") == "Ada and Alan")
        #expect(chat([me, ada], name: "Lab").title(for: "me") == "Lab")
        #expect(chat([me]).title(for: "me") == "Just you")
    }

    @Test("The colour is worked out as the spec says (AGT-8)") func label() {
        // "ab" is 97 * 31 + 98 = 3105, and 3105 % 8 = 1.
        #expect(["", "a", "ab"].map(labelIndex) == [0, 1, 1])
        #expect(labelIndex("0199f0c2-5b7e-7c3a-9f41-3d2c1b0a9e8f") < 8)
    }

    @Test func whoGetsAMessageThatMentionsNobody() {
        #expect(chat([me, ada, alan]).whoAnswers.contains("@"))
        #expect(chat([me, ada, alan], style: .makerReviewer(maker: "a", reviewer: "b")).whoAnswers == "Ada does the work, then Alan checks it.")
        #expect(chat([me, ada, alan], style: .relay(order: ["b", "a"])).whoAnswers == "Work goes Alan, then Ada.")
        #expect(chat([me]).whoAnswers == "No agents here yet.")
    }
}

@Suite struct Mentions {
    private func words(_ text: String) -> String? { Mention(in: text, before: text.endIndex)?.words }

    @Test func startsAfterASpaceButNotInsideAnAddress() {
        #expect(words("@al") == "al")
        #expect(words("ask @al") == "al")
        #expect(words("me@al") == nil)
        #expect(words("اسأل @سا") == "سا")
        #expect(words("no mention") == nil)
        #expect(words("@al\nnext") == nil)
    }

    @Test func offersEveryoneButMe() {
        #expect(Mention(in: "@AL", before: "@AL".endIndex)?.matches(in: [me, ada, alan], except: "me") == [alan])
    }
}

@Suite struct TimesAndSizes {
    private let now = Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: 25, hour: 9))!

    @Test func countsCalendarDaysNot24Hours() {
        #expect(now.addingTimeInterval(-10 * 3600).day(now: now) == "Yesterday")
        #expect(now.addingTimeInterval(-60).day(now: now) == "Today")
    }

    @Test func shortensTheTimeSinceSomething() {
        #expect([0, 59, 300, 3 * 3600, 50 * 3600].map { now.addingTimeInterval(-$0).ago(now: now) } == ["now", "now", "5 min", "3 h", "2 d"])
        #expect(now.addingTimeInterval(5).ago(now: now) == "now")
    }

    @Test func writesSizes() {
        #expect([999, 1500, 8_400_000].map(sizeText) == ["999 B", "2 kB", "8.4 MB"])
    }
}
