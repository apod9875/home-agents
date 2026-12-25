package io.github.apod9875.homeagents

import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.Timeout

@Timeout(60)
class ListingTest {
    /** Answers are sent by hand. */
    private val answers = Channel<List<String>>()
    private var asked = 0

    private suspend fun ask(): List<String> {
        asked += 1
        return answers.receive()
    }

    @Test
    fun `a change during a load is asked for again once`() = runBlocking {
        val list = Listing(this) { ask() }
        val first = launch { list.refresh() }
        while (asked == 0) yield()
        list.changed()
        list.changed()
        repeat(20) { yield() }
        answers.send(listOf("Maker"))
        answers.send(listOf("Maker", "Reviewer"))
        first.join()
        assertEquals(listOf("Maker", "Reviewer"), list.value.value)
        assertEquals(2, asked)
    }

    @Test
    fun `what no screen asked for is not loaded`() = runBlocking {
        Listing(this) { ask() }.changed()
        repeat(20) { yield() }
        assertEquals(0, asked)
    }
}
