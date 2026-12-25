package io.github.apod9875.homeagents.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.apod9875.homeagents.Failure
import io.github.apod9875.homeagents.Listing
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Load a listing when it first appears, then keep showing whatever it holds. */
@Composable
internal fun <T : Any> Listing<T>.shown(): T? {
    LaunchedEffect(this) { refresh() }
    return value.collectAsStateWithLifecycle().value
}

@Composable
internal fun <T : Any> Listing<T>.problem(): Failure? = failure.collectAsStateWithLifecycle().value

/** Runs one suspending action at a time, tracking whether it is busy and what went wrong. */
internal class Action(private val scope: CoroutineScope) {
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<Failure?>(null)

    fun run(onDone: () -> Unit = {}, block: suspend () -> Unit) {
        if (busy) return
        scope.launch {
            busy = true
            error = null
            try {
                block()
                onDone()
            } catch (failure: Failure) {
                error = failure
            } finally {
                busy = false
            }
        }
    }
}

@Composable
internal fun rememberAction(): Action {
    val scope = rememberCoroutineScope()
    return remember { Action(scope) }
}
