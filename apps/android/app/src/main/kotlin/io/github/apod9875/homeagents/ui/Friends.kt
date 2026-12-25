package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.apod9875.homeagents.CreatedInvite
import io.github.apod9875.homeagents.Friend
import io.github.apod9875.homeagents.FriendRequest
import io.github.apod9875.homeagents.Home

@Composable
internal fun FriendsScreen(home: Home, me: String) {
    val c = Palette.colors
    val friends = home.friends.shown()
    val requests = home.friendRequests.shown()
    var inviting by remember { mutableStateOf(false) }
    var code by remember { mutableStateOf("") }
    val act = rememberAction()

    Column(Modifier.fillMaxSize()) {
        TopBar("Friends", actions = { Btn("Invite", { inviting = true }, look = Look.Main, icon = Icons.Plus) })
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            val incoming = requests?.incoming.orEmpty()
            if (incoming.isNotEmpty()) {
                FieldLabel("Friend requests")
                for (request in incoming) RequestRow(home, request)
            }

            FieldLabel("Add a friend")
            Text("Paste a code someone shared with you.", color = c.inkSoft, style = Soft)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { InputField(code, { code = it }, placeholder = "Code") }
                Btn("Add", { act.run(onDone = { code = "" }) { home.acceptInvite(code.trim()) } }, enabled = code.isNotBlank(), busy = act.busy)
            }
            Problem(act.error)

            FieldLabel("Your friends")
            when {
                friends == null -> Text("Loading…", color = c.inkSoft, style = Soft)
                friends.isEmpty() -> Text("No friends yet. Share an invite to add one.", color = c.inkSoft, style = Soft)
                else -> for (friend in friends) FriendRow(home, friend)
            }
        }
    }

    if (inviting) InviteSheet(home) { inviting = false }
}

@Composable
private fun RequestRow(home: Home, request: FriendRequest) {
    val c = Palette.colors
    val act = rememberAction()
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Round)).background(c.side).padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Face(request.person, size = 40.dp)
        Column(Modifier.weight(1f)) {
            Text(request.person.name, color = c.ink, fontWeight = FontWeight.W600)
            if (request.note.isNotBlank()) Text(request.note, color = c.inkSoft, style = Soft)
        }
        Btn("Decline", { act.run { home.delete(request) } }, look = Look.Quiet)
        Btn("Accept", { act.run { home.accept(request) } }, look = Look.Main, busy = act.busy)
    }
}

@Composable
private fun FriendRow(home: Home, friend: Friend) {
    val c = Palette.colors
    var removing by remember { mutableStateOf(false) }
    val act = rememberAction()
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Round)).background(c.raised)
            .border(1.dp, c.line, RoundedCornerShape(Round)).padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Face(friend.id, friend.name, size = 40.dp)
        Column(Modifier.weight(1f)) {
            Text(friend.name, color = c.ink, fontWeight = FontWeight.W600)
            val agents = friend.agents.joinToString(", ") { it.name }
            if (agents.isNotEmpty()) Text(agents, color = c.inkSoft, style = Soft)
        }
        Btn("Remove", { removing = true }, look = Look.Quiet)
    }

    if (removing) {
        Confirm(
            title = "Remove ${friend.name}?",
            message = "You stop being friends. Their agents leave the groups you share.",
            action = "Remove",
            busy = act.busy,
            error = act.error,
            onClose = { removing = false },
            onConfirm = { act.run(onDone = { removing = false }) { home.remove(friend) } },
        )
    }
}

@Composable
private fun InviteSheet(home: Home, onClose: () -> Unit) {
    val c = Palette.colors
    var made by remember { mutableStateOf<CreatedInvite?>(null) }
    val act = rememberAction()
    val copy = rememberClip()

    androidx.compose.runtime.LaunchedEffect(Unit) { act.run { made = home.invite() } }

    Sheet("Invite a friend", onClose) {
        val invite = made
        if (invite == null) {
            if (act.error != null) Problem(act.error) else Text("Making an invite…", color = c.inkSoft, style = Body)
        } else {
            Text("Share this link or code. It works for 7 days.", color = c.inkSoft, style = Body)
            Text(
                invite.link,
                Modifier.fillMaxWidth().clip(RoundedCornerShape(RoundSmall)).background(c.side).border(1.dp, c.line, RoundedCornerShape(RoundSmall)).padding(12.dp),
                color = c.ink, style = Body,
            )
            Text("Code: ${invite.code}", color = c.ink, fontWeight = FontWeight.W600, fontSize = 16.sp)
            Btn("Copy link", { copy(invite.link) }, look = Look.Main, icon = Icons.Copy)
        }
    }
}
