package io.github.apod9875.homeagents

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Something loaded from the server and kept fresh by live events.
 *
 * Like everything that holds state here, it belongs to the one thread of [scope], which is
 * the main thread in the app.
 */
public class Listing<Value : Any> internal constructor(
    private val scope: CoroutineScope,
    private val ask: suspend () -> Value,
) {
    private val shown = MutableStateFlow<Value?>(null)
    private val problem = MutableStateFlow<Failure?>(null)
    private var running: Job? = null
    private var again = false
    private var used = false

    public val value: StateFlow<Value?> = shown.asStateFlow()

    /** Why the last attempt failed. An older value stays. */
    public val failure: StateFlow<Failure?> = problem.asStateFlow()

    /**
     * Ask the server. An answer already on its way may be older than what changed, so then
     * this asks once more after it, however many changes came in between.
     */
    public suspend fun refresh() {
        used = true
        again = true
        val job = running ?: scope.launch(start = CoroutineStart.LAZY) {
            while (again) {
                again = false
                try {
                    shown.value = ask()
                    problem.value = null
                } catch (failure: Failure) {
                    problem.value = failure
                }
            }
            running = null
        }.also { running = it }
        job.join()
    }

    /** For live events: only what a screen has asked for is worth loading again. */
    internal fun changed() {
        if (used) scope.launch { refresh() }
    }
}
