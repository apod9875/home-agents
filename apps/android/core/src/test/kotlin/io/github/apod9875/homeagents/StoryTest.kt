// The app's core against the real server program. Build it first: cargo build -p ha-server

package io.github.apod9875.homeagents

import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put
import org.junit.jupiter.api.AfterEach
import org.junit.jupiter.api.Assertions.assertArrayEquals
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assertions.fail
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.Timeout

private class MemoryVault : Vault {
    private val tokens = mutableMapOf<String, String>()
    override suspend fun load(server: String) = tokens[server]
    override suspend fun save(token: String, server: String) { tokens[server] = token }
}

private class MemorySettings(override var server: String?) : Settings

/** An agent that connects with the copied message, as a real one would. */
private class StageAgent private constructor(val id: String, val client: Client) {
    @Serializable
    private class Paired(val agent: Agent, val token: String)

    @Serializable
    private class Inbox(val items: List<Item>) {
        @Serializable
        class Item(val message: Message)
    }

    val ref get() = MemberRef(MemberKind.AGENT, id)

    suspend fun receive(): Message =
        client.call<Inbox>(Method.GET, "inbox", query = mapOf("wait" to "10")).items.last().message

    suspend fun say(text: String, chat: String): Sent =
        client.call(Method.POST, "chats", chat, "messages", body = Wire.encodeToJsonElement(Draft(text)))

    companion object {
        suspend fun connect(message: String, name: String, server: String): StageAgent {
            val code = Regex("[0-9A-Z]{4}-[0-9A-Z]{4}").find(message)!!.value
            val input = buildJsonObject { put("code", code); put("name", name); put("kind", "codex") }
            val paired: Paired = Client(server).call(Method.POST, "pair", body = input)
            return StageAgent(paired.agent.id, Client(server, paired.token))
        }
    }
}

@Timeout(60)
class StoryTest {
    // A server of its own for each test, on a free port, with an empty database.
    private val folder: File = Files.createTempDirectory("home-agents-").toFile()
    private val log = folder.resolve("log")
    private val process: Process = ProcessBuilder(System.getProperty("ha.server"))
        .apply {
            environment() += mapOf("HA_ADDR" to "127.0.0.1:0", "HA_DB" to folder.resolve("test.sqlite").path, "NO_COLOR" to "1")
        }
        .redirectErrorStream(true)
        .redirectOutput(log)
        .start()

    /** It writes the port it got in its first line. */
    private val server: String = run {
        repeat(200) {
            Regex("http://127\\.0\\.0\\.1:\\d+").find(log.readText())?.let { found -> return@run found.value }
            Thread.sleep(50)
        }
        error("The server didn't start: ${log.readText()}")
    }

    @AfterEach
    fun stop() {
        process.destroy()
        process.waitFor()
        folder.deleteRecursively()
    }

    private fun story(tell: suspend CoroutineScope.() -> Unit) = runBlocking {
        tell()
        coroutineContext.cancelChildren()
    }

    private suspend fun CoroutineScope.launchApp(vault: Vault = MemoryVault()): Session =
        Session(vault, MemorySettings(server), "Test", this).also { it.open() }

    private val Session.home: Home
        get() = (state.value as? Session.State.Open)?.home ?: fail("It isn't open: ${state.value}")

    /** Waits for something that arrives live. */
    private suspend fun eventually(what: String, holds: () -> Boolean) {
        repeat(200) {
            if (holds()) return
            delay(25)
        }
        fail<Unit>(what)
    }

    private suspend fun refused(work: suspend () -> Unit): Failure {
        try {
            work()
        } catch (failure: Failure) {
            return failure
        }
        return fail("It wasn't refused")
    }

    @Test
    fun `a first launch, a copied message and an answer`() = story {
        val vault = MemoryVault()
        val home = launchApp(vault).home
        home.agents.refresh()
        home.chats.refresh()

        val agent = StageAgent.connect(home.newPairingCode().message, "Builder", server)
        eventually("the agent appears live") { home.agents.value.value?.map { it.name } == listOf("Builder") }

        val chat = home.startChat(listOf(agent.ref))
        assertEquals(listOf(chat.id), home.chats.value.value?.map { it.id })
        val conversation = home.conversation(chat.id)
        conversation.refresh()
        conversation.work.refresh()
        assertEquals(emptyList<Message>(), conversation.messages.value)

        conversation.send(Draft("Is the build green?"))
        assertEquals("Is the build green?", agent.receive().text)
        fun ticket() = conversation.work.value.value?.firstOrNull()?.status
        eventually("the ticket shows it is working") { ticket() == TicketStatus.WORKING }
        agent.say("**Yes**", chat.id)
        eventually("the answer arrives live") {
            conversation.messages.value?.map { it.text } == listOf("Is the build green?", "**Yes**")
        }
        eventually("the ticket is done") { ticket() == TicketStatus.DONE }
        eventually("the chat list has the answer") { home.chats.value.value?.first()?.lastMessage?.text == "**Yes**" }

        assertEquals(home.account.value.id, launchApp(vault).home.account.value.id, "a second launch uses the same account")
    }

    @Test
    fun `older messages load in pages and nothing is lost while they do`() = story {
        val home = launchApp().home
        val agent = StageAgent.connect(home.newPairingCode().message, "Builder", server)
        val chat = home.startChat(listOf(agent.ref))
        for (number in 1..55) agent.say("$number", chat.id)

        val conversation = home.conversation(chat.id)
        conversation.refresh()
        assertEquals(50, conversation.messages.value?.size)
        assertTrue(conversation.hasOlder.value)
        val older = async { conversation.loadOlder() }
        agent.say("56", chat.id)
        older.await()
        eventually("everything is there once, in order") {
            conversation.messages.value?.map { it.text } == (1..56).map { "$it" }
        }
        assertFalse(conversation.hasOlder.value)
        conversation.refresh()
        assertEquals(56, conversation.messages.value?.size, "loading the newest again keeps the older ones")
    }

    @Test
    fun `what a group shares, and recalled messages`() = story {
        val home = launchApp().home
        val code = home.newPairingCode().message
        val maker = StageAgent.connect(code, "Maker", server)
        val reviewer = StageAgent.connect(code, "Reviewer", server)
        val group = home.startChat(listOf(maker.ref, reviewer.ref), "Release")
        home.change(group, style = WorkStyle.MakerReviewer(maker.id, reviewer.id))
        assertEquals(WorkStyle.MakerReviewer(maker.id, reviewer.id), home.chats.value.value?.first()?.style)

        val conversation = home.conversation(group.id)
        conversation.refresh()
        conversation.addNote("Plan", "Ship it")
        val note = conversation.notes.value.value!!.single()
        conversation.change(note, "Plan B", "Wait")
        assertEquals("changed", refused { conversation.change(note, "Plan C", "") }.code, "an older version can't replace a newer one")
        assertEquals(listOf("Plan B"), conversation.notes.value.value?.map { it.title })

        fun todo() = conversation.todos.value.value!!.single()
        conversation.addTodo("Write notes", assignee = maker.ref)
        assertEquals("Maker", todo().assignee?.name)
        conversation.change(todo(), TodoChange(status = TodoStatus.DOING))
        assertEquals("Maker" to TodoStatus.DOING, todo().assignee?.name to todo().status, "a change keeps what it doesn't name")
        conversation.change(todo(), TodoChange(assignee = Assignee.Nobody))
        assertEquals(null, todo().assignee)

        val file = home.client.upload("hello".encodeToByteArray(), "a b&c.txt", "text/plain")
        assertEquals("a b&c.txt", file.name)
        val sent = conversation.send(Draft("Here", attachments = listOf(file.id)))
        assertArrayEquals("hello".encodeToByteArray(), home.client.download(file.id))
        conversation.files.refresh()
        assertEquals(listOf("a b&c.txt"), conversation.files.value.value?.map { it.name })

        conversation.recall(sent.message)
        assertEquals(true to "", conversation.messages.value?.last()?.let { it.recalled to it.text })
    }

    @Test
    fun `a second device, a friend and a way back`() = story {
        val session = launchApp()
        val home = session.home
        home.rename("Sara")
        assertFalse(home.account.value.hasRecoveryKey)
        val key = home.newRecoveryKey()
        assertTrue(home.account.value.hasRecoveryKey)

        val other = launchApp()
        other.link(home.newLinkCode().code)
        val second = other.home
        assertEquals(home.account.value.id, second.account.value.id)
        home.devices.refresh()
        assertEquals(2, home.devices.value.value?.size)

        val omar = launchApp().home
        home.friends.refresh()
        assertEquals("Sara", omar.acceptInvite(home.invite().code).name)
        eventually("the new friend appears live") { home.friends.value.value?.map { it.id } == listOf(omar.account.value.id) }

        // Removed on the second device, the first one says so and can come back with the key.
        second.devices.refresh()
        second.remove(second.devices.value.value!!.single { !it.current })
        eventually("the removed device closes") { (session.state.value as? Session.State.Failed)?.failure?.isUnauthorized == true }
        session.recover(key)
        assertEquals("Sara", session.home.account.value.name)
    }

    @Test
    fun `keys, and mistakes in plain words`() = story {
        val session = launchApp()
        val home = session.home
        val made = home.createApiKey("CI", listOf("chats:read"))
        val withKey = Client(server, made.secret)
        assertEquals(emptyList<Chat>(), withKey.call<List<Chat>>(Method.GET, "chats"))
        home.revoke(made.key)
        assertTrue(refused { withKey.call<List<Chat>>(Method.GET, "chats") }.isUnauthorized)
        assertEquals("not_found", refused { home.client.download("..") }.code, "an id can't point at another address")

        assertEquals(
            Failure("address", "The server address isn't valid. It starts with http:// or https://."),
            refused { session.use("localhost") },
        )
        assertEquals(Failure("network", "Couldn't reach the server."), refused { session.use("http://127.0.0.1:9") })
        session.home // A wrong address must not close the app.
    }

    @Test
    fun `what a newer server may send`() {
        assertEquals(LiveEvent.Unknown, Wire.decodeFromString<LiveEvent>("""{"type":"typing","chatId":"c"}"""))
        assertEquals(LiveEvent.Work("c"), Wire.decodeFromString<LiveEvent>("""{"type":"work","chatId":"c","more":1}"""))
        assertEquals(WorkStyle.OnCall, Wire.decodeFromString<WorkStyle>("""{"type":"auction","bid":3}"""))
        assertEquals("""{"type":"relay","order":["a"]}""", Wire.encodeToString<WorkStyle>(WorkStyle.Relay(listOf("a"))))
    }
}
