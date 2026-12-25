package io.github.apod9875.homeagents

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Where credentials are kept, one for each server. Both throw a [Failure] if that doesn't work. */
public interface Vault {
    public suspend fun load(server: String): String?
    public suspend fun save(token: String, server: String)
}

/** What the app remembers that isn't secret. */
public interface Settings {
    public var server: String?
}

/**
 * Opens the app without a sign-in: the first launch makes an account, later ones use it.
 *
 * [scope] has to run on one thread. All functions are called on that thread too.
 */
public class Session(
    private val vault: Vault,
    private val settings: Settings,
    private val deviceName: String,
    private val scope: CoroutineScope,
) {
    public sealed interface State {
        public data object Opening : State
        public data class Open(val home: Home) : State
        public data class Failed(val failure: Failure) : State
    }

    private val now = MutableStateFlow<State>(State.Opening)
    private val address = MutableStateFlow(settings.server ?: DEFAULT_SERVER)
    private var changing = false
    private var live: Job? = null

    public val state: StateFlow<State> = now.asStateFlow()
    public val server: StateFlow<String> = address.asStateFlow()

    /** One change at a time, so a first launch can't make two accounts. */
    private suspend fun change(work: suspend () -> Unit) {
        if (changing) throw Failure("busy", "Still working on the last change.")
        changing = true
        try {
            work()
        } finally {
            changing = false
        }
    }

    public suspend fun open() {
        try {
            change { open(address.value) }
        } catch (failure: Failure) {
            if (failure.code != "busy") now.value = State.Failed(failure)
        }
    }

    /** A new account, after this device was removed from its old one. */
    public suspend fun startOver(): Unit = change { create(address.value) }

    public suspend fun link(code: String): Unit =
        change { join(address.value, "devices", "link", body = named { put("code", code) }) }

    public suspend fun recover(key: String): Unit =
        change { join(address.value, "accounts", "recover", body = named { put("recoveryKey", key) }) }

    /** The credential for the old server stays saved, for a way back. */
    public suspend fun use(server: String) {
        val wanted = server.trim().trimEnd('/')
        change {
            open(wanted)
            settings.server = wanted
            address.value = wanted
        }
    }

    private suspend fun open(server: String) {
        val token = vault.load(server) ?: return create(server)
        val client = Client(server, token)
        enter(client, client.person())
    }

    private suspend fun create(server: String) = join(server, "accounts", body = named {})

    private fun named(more: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit): JsonObject = buildJsonObject {
        put("deviceName", deviceName)
        more()
    }

    private suspend fun join(server: String, vararg path: String, body: JsonObject) {
        val made: NewSession = Client(server).call(Method.POST, *path, body = body)
        vault.save(made.token, server)
        enter(Client(server, made.token), made.account)
    }

    private fun enter(client: Client, account: Account) {
        val home = Home(client, account, scope)
        live?.cancel()
        live = scope.launch {
            home.stayLive()
            // It ends by itself only when this device was removed from the account.
            now.value = State.Failed(Failure("unauthorized", "This device was removed from its account."))
        }
        now.value = State.Open(home)
    }

    public companion object {
        public const val DEFAULT_SERVER: String = "http://127.0.0.1:8787"
    }
}
