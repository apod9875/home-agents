package io.github.apod9875.homeagents

import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.withContext
import kotlinx.serialization.DeserializationStrategy
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.serializer
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okhttp3.coroutines.executeAsync

/** Why something didn't work, in words that can be shown. */
public data class Failure(val code: String, override val message: String) : Exception(message) {
    /** The credential itself was refused, so trying again is pointless. */
    public val isUnauthorized: Boolean get() = code == "unauthorized"
}

internal enum class Method { GET, POST, PUT, PATCH, DELETE }

public class Client internal constructor(server: String, private val token: String? = null) {
    private val server: HttpUrl = server.trim().toHttpUrlOrNull()
        ?: throw Failure("address", "The server address isn't valid. It starts with http:// or https://.")

    /** Path parts are escaped, so an id can never point at another address. */
    private fun request(path: List<String>, query: Map<String, String> = emptyMap()): Request.Builder {
        val url = server.newBuilder().query(null).fragment(null)
        if (server.pathSegments.last().isEmpty()) url.removePathSegment(server.pathSize - 1)
        for (part in listOf("api", "v1") + path) {
            // These two mean "here" and "one up", and escaping doesn't change that.
            if (part == "." || part == "..") throw Failure("not_found", "Not found.")
            url.addPathSegment(part)
        }
        query.forEach { (name, value) -> url.addQueryParameter(name, value) }
        return Request.Builder().url(url.build()).apply { if (token != null) header("Authorization", "Bearer $token") }
    }

    private suspend fun <Answer> send(request: Request, read: (Response) -> Answer): Answer =
        withContext(Dispatchers.IO) {
            try {
                http.newCall(request).executeAsync().use { response ->
                    if (!response.isSuccessful) throw refusal(response)
                    read(response)
                }
            } catch (_: SerializationException) {
                throw Failure("answer", "The server sent an answer this version doesn't understand.")
            } catch (_: IOException) {
                throw Failure("network", "Couldn't reach the server.")
            }
        }

    private fun refusal(response: Response): Failure = try {
        Wire.decodeFromString<Refusal>(response.body.string()).error.let { Failure(it.code, it.message) }
    } catch (_: SerializationException) {
        Failure("unknown", "The server answered ${response.code}.")
    }

    internal suspend fun <Answer> call(
        answer: DeserializationStrategy<Answer>,
        method: Method,
        path: List<String>,
        query: Map<String, String>,
        body: JsonElement?,
    ): Answer {
        val content: RequestBody? = when {
            body != null -> body.toString().toRequestBody(JSON)
            method == Method.GET || method == Method.DELETE -> null
            else -> ByteArray(0).toRequestBody()
        }
        return send(request(path, query).method(method.name, content).build()) { response ->
            Wire.decodeFromString(answer, response.body.string().ifEmpty { "{}" })
        }
    }

    internal suspend inline fun <reified Answer> call(
        method: Method,
        vararg path: String,
        query: Map<String, String> = emptyMap(),
        body: JsonElement? = null,
    ): Answer = call(serializer<Answer>(), method, path.asList(), query, body)

    public suspend fun upload(bytes: ByteArray, name: String, mime: String): Attachment {
        val body = bytes.toRequestBody(mime.toMediaTypeOrNull())
        return send(request(listOf("uploads"), mapOf("name" to name)).post(body).build()) { response ->
            Wire.decodeFromString(response.body.string())
        }
    }

    public suspend fun download(id: String): ByteArray =
        send(request(listOf("uploads", id)).build()) { it.body.bytes() }

    /** The person this credential belongs to. */
    internal suspend fun person(): Account =
        call<Me>(Method.GET, "me").account ?: throw Failure("unauthorized", "This credential belongs to an agent.")

    /** Passes on live events until the connection is gone. */
    internal suspend fun listen(onEvent: (LiveEvent) -> Unit) {
        val events = Channel<LiveEvent>(Channel.UNLIMITED)
        val socket = http.newWebSocket(
            request(listOf("ws")).build(),
            object : WebSocketListener() {
                override fun onMessage(webSocket: WebSocket, text: String) {
                    try {
                        events.trySend(Wire.decodeFromString(text))
                    } catch (_: SerializationException) {
                        // One event that can't be read is no reason to lose the others.
                    }
                }

                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    events.close()
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    events.close()
                }
            },
        )
        try {
            for (event in events) onEvent(event)
        } finally {
            socket.cancel()
        }
    }

    @Serializable
    private class Me(val account: Account? = null)

    @Serializable
    private class Refusal(val error: Info) {
        @Serializable
        class Info(val code: String, val message: String)
    }

    private companion object {
        val JSON = "application/json".toMediaType()

        /** A connection can die without a word, for example when a phone sleeps. The pings notice. */
        val http = OkHttpClient.Builder().pingInterval(30, TimeUnit.SECONDS).build()
    }
}
