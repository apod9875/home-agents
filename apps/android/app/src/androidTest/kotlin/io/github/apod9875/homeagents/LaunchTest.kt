package io.github.apod9875.homeagents

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * On a real Android runtime the app must launch, draw its Compose UI, and open the
 * Keystore-backed session. With no server reachable it settles on the "can't reach"
 * screen, which this asserts — a smoke test that catches launch crashes, missing
 * resources, and Keystore failures that `assembleDebug` alone cannot.
 */
@RunWith(AndroidJUnit4::class)
class LaunchTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    @Test
    fun landsOnCannotReachServer() {
        compose.waitUntil(timeoutMillis = 15_000) {
            compose.onAllNodesWithText("Can't reach your server").fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithText("Can't reach your server").assertIsDisplayed()
    }
}
