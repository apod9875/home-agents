package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import io.github.apod9875.homeagents.Failure

/** A titled card dialog, the phone's stand-in for the Windows app's side sheet. */
@Composable
internal fun Sheet(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val c = Palette.colors
    Dialog(onDismissRequest = onClose) {
        Surface(shape = RoundedCornerShape(Round), color = c.raised, border = androidx.compose.foundation.BorderStroke(1.dp, c.line)) {
            Column(
                Modifier.widthIn(max = 480.dp).padding(18.dp).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(title, Modifier.weight(1f), color = c.ink, fontSize = 17.sp, fontWeight = FontWeight.W700)
                    IconBtn(Icons.Close, "Close", onClose)
                }
                content()
            }
        }
    }
}

/** Asks before something that can't easily be undone. */
@Composable
internal fun Confirm(
    title: String,
    message: String,
    action: String,
    onConfirm: () -> Unit,
    onClose: () -> Unit,
    busy: Boolean = false,
    danger: Boolean = true,
    error: Failure? = null,
) {
    val c = Palette.colors
    AlertDialog(
        onDismissRequest = onClose,
        containerColor = c.raised,
        titleContentColor = c.ink,
        textContentColor = c.inkSoft,
        title = { Text(title, fontWeight = FontWeight.W700) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(message, color = c.inkSoft)
                Problem(error)
            }
        },
        confirmButton = { Btn(action, onConfirm, look = if (danger) Look.Danger else Look.Main, busy = busy) },
        dismissButton = { Btn("Cancel", onClose, look = Look.Quiet) },
    )
}
