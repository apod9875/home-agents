package io.github.apod9875.homeagents

import java.time.LocalDateTime
import java.time.ZoneId
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class WordsTest {
    private val me = Member(MemberKind.PERSON, "me", "Alma")
    private val ada = Member(MemberKind.AGENT, "a", "Ada")
    private val alan = Member(MemberKind.AGENT, "b", "Alan")

    private fun chat(vararg members: Member, name: String? = null, style: WorkStyle = WorkStyle.OnCall) =
        Chat("c", ChatKind.GROUP, name, "me", style, members.asList(), null, 0, 0, 0)

    @Test
    fun `initials in any script`() {
        assertEquals(listOf("BB", "CO", "سع", "?"), listOf("Build Bot", "codex", "سارة علي", "  ").map(::initials))
    }

    @Test
    fun `agent kinds the way people write them`() {
        val kinds = listOf("claude_code", "codex", "OpenClaw", "other")
        assertEquals(listOf("Claude Code", "Codex", "OpenClaw", "Agent"), kinds.map(::kindName))
    }

    @Test
    fun `a chat is named after the others in it`() {
        assertEquals("Ada and Alan", chat(me, ada, alan).title("me"))
        assertEquals("Lab", chat(me, ada, name = "Lab").title("me"))
        assertEquals("Just you", chat(me).title("me"))
    }

    @Test
    fun `the colour is worked out as the spec says (AGT-8)`() {
        // "ab" is 97 * 31 + 98 = 3105, and 3105 % 8 = 1.
        assertEquals(listOf(0, 1, 1), listOf("", "a", "ab").map(::labelIndex))
        assertEquals(5, labelIndex("0199f0c2-5b7e-7c3a-9f41-3d2c1b0a9e8f"))
    }

    @Test
    fun `who gets a message that mentions nobody`() {
        assertTrue("@" in chat(me, ada, alan).whoAnswers)
        assertEquals(
            "Ada does the work, then Alan checks it.",
            chat(me, ada, alan, style = WorkStyle.MakerReviewer("a", "b")).whoAnswers,
        )
        assertEquals("Work goes Alan, then Ada.", chat(me, ada, alan, style = WorkStyle.Relay(listOf("b", "a"))).whoAnswers)
        assertEquals("No agents here yet.", chat(me).whoAnswers)
    }

    @Test
    fun `a mention starts after a space but not inside an address`() {
        fun words(text: String) = Mention.before(text.length, text)?.words
        assertEquals("al", words("@al"))
        assertEquals("al", words("ask @al"))
        assertEquals(null, words("me@al"))
        assertEquals("سا", words("اسأل @سا"))
        assertEquals(null, words("no mention"))
        assertEquals(null, words("@al\nnext"))
    }

    @Test
    fun `a mention offers everyone but me`() {
        assertEquals(listOf(alan), Mention.before(3, "@AL")?.matches(listOf(me, ada, alan), "me"))
    }

    private val zone = ZoneId.of("Asia/Riyadh")
    private val now = LocalDateTime.of(2026, 12, 25, 9, 0).atZone(zone).toInstant().toEpochMilli()

    @Test
    fun `days are calendar days, not 24 hours`() {
        assertEquals("Yesterday", day(now - 10 * 3_600_000, now, zone))
        assertEquals("Today", day(now - 60_000, now, zone))
    }

    @Test
    fun `the time since something is short`() {
        val seconds = listOf(0, 59, 300, 3 * 3600, 50 * 3600)
        assertEquals(listOf("now", "now", "5 min", "3 h", "2 d"), seconds.map { ago(now - it * 1000L, now) })
        assertEquals("now", ago(now + 5000, now))
    }

    @Test
    fun `sizes are easy to read`() {
        assertEquals(listOf("999 B", "2 kB", "8.4 MB"), listOf<Long>(999, 1500, 8_400_000).map(::sizeText))
    }
}
