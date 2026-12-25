// Names, times and sizes, written the way people read them. The Windows and iPhone apps have
// the same rules, and all are tested with the same examples.

package io.github.apod9875.homeagents

import java.text.BreakIterator
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.time.temporal.ChronoUnit
import java.util.Locale
import kotlin.math.roundToInt

public fun Chat.title(me: String): String {
    name?.let { return it }
    return members.filter { it.id != me }.joinToString(" and ") { it.name }.ifEmpty { "Just you" }
}

/** Who gets a message that mentions nobody. */
public val Chat.whoAnswers: String
    get() {
        val agents = members.filter { it.type == MemberKind.AGENT }
        fun name(id: String) = agents.find { it.id == id }?.name ?: "An agent"
        if (agents.isEmpty()) return "No agents here yet."
        if (kind == ChatKind.DIRECT) return "${agents.joinToString(" and ") { it.name }} will get what you send."
        return when (style) {
            is WorkStyle.Coordinator -> "${name(style.lead)} gets your messages and hands out the work."
            is WorkStyle.MakerReviewer -> "${name(style.maker)} does the work, then ${name(style.reviewer)} checks it."
            is WorkStyle.Relay -> "Work goes ${style.order.joinToString(", then ") { name(it) }}."
            WorkStyle.RoundTable -> "Every agent gets your messages."
            WorkStyle.OnCall, is WorkStyle.Custom -> "Mention an agent with @ to give it work."
        }
    }

/** The first letters as a person counts them, which can be several characters each. */
private fun String.firstLetters(count: Int): String {
    val letters = BreakIterator.getCharacterInstance().also { it.setText(this) }
    var end = 0
    repeat(count) { letters.next().let { if (it != BreakIterator.DONE) end = it } }
    return take(end)
}

public fun initials(name: String): String {
    val words = name.split(' ', '\t', '\n', '\u00A0', '_', '-').filter { it.isNotEmpty() }
    val letters = when (words.size) {
        0 -> "?"
        1 -> words.single().firstLetters(2)
        else -> words.first().firstLetters(1) + words.last().firstLetters(1)
    }
    return letters.uppercase(Locale.getDefault())
}

/** "claude_code" is "Claude Code". A name that already has capitals is left alone. */
public fun kindName(kind: String): String = when {
    kind == "other" -> "Agent"
    kind != kind.lowercase() -> kind
    else -> kind.split('_', ' ').filter { it.isNotEmpty() }.joinToString(" ") { it.replaceFirstChar(Char::uppercase) }
}

/** Each member keeps one of 8 label colours everywhere. The server picks agent ids so their colours differ (AGT-8). */
public fun labelIndex(id: String): Int =
    (id.encodeToByteArray().fold(0u) { sum, byte -> sum * 31u + byte.toUByte() } % 8u).toInt()

private fun Long.at(zone: ZoneId) = Instant.ofEpochMilli(this).atZone(zone)

/** These read a time in Unix milliseconds. */
public fun clock(time: Long, zone: ZoneId = ZoneId.systemDefault()): String =
    DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT).format(time.at(zone))

public fun day(time: Long, now: Long = System.currentTimeMillis(), zone: ZoneId = ZoneId.systemDefault()): String {
    val date = time.at(zone).toLocalDate()
    return when (ChronoUnit.DAYS.between(date, now.at(zone).toLocalDate())) {
        in Long.MIN_VALUE..0 -> "Today"
        1L -> "Yesterday"
        in 2..6 -> DateTimeFormatter.ofPattern("EEEE").format(date)
        else -> DateTimeFormatter.ofPattern("d MMM yyyy").format(date)
    }
}

/** For lists: a time today, otherwise a day. */
public fun whenIn(time: Long, now: Long = System.currentTimeMillis(), zone: ZoneId = ZoneId.systemDefault()): String =
    day(time, now, zone).let { if (it == "Today") clock(time, zone) else it }

public fun ago(time: Long, now: Long = System.currentTimeMillis()): String =
    when (val minutes = maxOf(0, now - time) / 60_000) {
        0L -> "now"
        in 1..<60 -> "$minutes min"
        in 60..<1440 -> "${minutes / 60} h"
        else -> "${minutes / 1440} d"
    }

public fun sizeText(bytes: Long): String = when {
    bytes < 1000 -> "$bytes B"
    bytes < 1_000_000 -> "${(bytes / 1000.0).roundToInt()} kB"
    else -> String.format(Locale.ROOT, "%.1f MB", bytes / 1_000_000.0)
}

/** An unfinished mention just before the caret. [start] is where the @ is. */
public data class Mention(val start: Int, val words: String) {
    public fun matches(members: List<Member>, me: String): List<Member> =
        members.filter { it.id != me && it.name.startsWith(words, ignoreCase = true) }

    public companion object {
        public fun before(caret: Int, text: String): Mention? {
            val written = text.take(caret)
            val start = written.lastIndexOf('@')
            if (start < 0) return null
            // Not inside an address such as me@example.com.
            if (start > 0 && Character.isLetterOrDigit(written.codePointBefore(start))) return null
            val words = written.substring(start + 1)
            return if (words.length > 40 || '\n' in words) null else Mention(start, words)
        }
    }
}
