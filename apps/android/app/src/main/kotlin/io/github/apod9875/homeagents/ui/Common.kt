package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.apod9875.homeagents.Failure
import io.github.apod9875.homeagents.Member
import io.github.apod9875.homeagents.initials

/** A round avatar with a member's initials, one of eight steady label colours. */
@Composable
internal fun Face(id: String, name: String, size: Dp = 40.dp) {
    val c = Palette.colors
    Box(Modifier.size(size).clip(CircleShape).background(c.label(id)), contentAlignment = Alignment.Center) {
        Text(
            initials(name),
            color = c.onLabel(id),
            fontSize = (size.value * 0.38f).sp,
            fontWeight = FontWeight.W600,
        )
    }
}

@Composable
internal fun Face(member: Member, size: Dp = 40.dp): Unit = Face(member.id, member.name, size)

/** Up to three overlapping faces, as a chat's picture. */
@Composable
internal fun Faces(members: List<Member>, size: Dp = 38.dp) {
    val shown = members.take(3)
    if (shown.size <= 1) {
        Face(shown.firstOrNull()?.id ?: "", shown.firstOrNull()?.name ?: "·", size)
        return
    }
    val c = Palette.colors
    val tile = size * 0.56f
    Box(Modifier.size(size)) {
        shown.forEachIndexed { index, member ->
            Box(
                Modifier
                    .size(tile)
                    .offset(
                        x = if (index == 2) (size - tile) else 0.dp,
                        y = if (index == 0) 0.dp else (size - tile),
                    )
                    .clip(CircleShape)
                    .background(c.ground)
                    .padding(1.dp)
                    .clip(CircleShape)
                    .background(c.label(member.id)),
                contentAlignment = Alignment.Center,
            ) {
                Text(initials(member.name).take(1), color = c.onLabel(member.id), fontSize = 10.sp, fontWeight = FontWeight.W600)
            }
        }
    }
}

internal enum class Look { Main, Plain, Quiet, Danger }

@Composable
internal fun Btn(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    look: Look = Look.Plain,
    icon: ImageVector? = null,
    enabled: Boolean = true,
    busy: Boolean = false,
) {
    val c = Palette.colors
    val fg = when (look) {
        Look.Main -> c.onAccent
        Look.Plain -> c.ink
        Look.Quiet -> c.inkSoft
        Look.Danger -> c.danger
    }
    val bg = when (look) {
        Look.Main -> c.accent
        Look.Plain -> c.raised
        Look.Quiet -> Color.Transparent
        Look.Danger -> Color.Transparent
    }
    val on = enabled && !busy
    var box = modifier
        .clip(RoundedCornerShape(RoundSmall))
        .background(bg)
    if (look == Look.Plain) box = box.border(1.dp, c.fieldLine, RoundedCornerShape(RoundSmall))
    box = box
        .clickable(enabled = on, onClick = onClick)
        .heightIn(min = 38.dp)
        .padding(horizontal = 14.dp, vertical = 8.dp)
    Row(box, horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically) {
        if (busy) {
            CircularProgressIndicator(Modifier.size(16.dp), color = fg, strokeWidth = 2.dp)
        } else if (icon != null) {
            Icon(icon, null, Modifier.size(18.dp), tint = fg)
        }
        Text(text, color = if (on) fg else fg.copy(alpha = 0.5f), style = Soft.copy(fontSize = 14.sp, fontWeight = FontWeight.W600))
    }
}

@Composable
internal fun IconBtn(icon: ImageVector, description: String, onClick: () -> Unit, modifier: Modifier = Modifier, tint: Color? = null) {
    val c = Palette.colors
    Box(
        modifier
            .size(38.dp)
            .clip(RoundedCornerShape(RoundSmall))
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, description, Modifier.size(21.dp), tint = tint ?: c.inkSoft)
    }
}

/** A labelled input, the solid field the Windows app uses. */
@Composable
internal fun InputField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    singleLine: Boolean = true,
    minLines: Int = 1,
    leading: ImageVector? = null,
    keyboardType: KeyboardType = KeyboardType.Text,
    imeAction: ImeAction = ImeAction.Default,
) {
    val c = Palette.colors
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(RoundSmall))
            .background(c.raised)
            .border(1.dp, c.fieldLine, RoundedCornerShape(RoundSmall)),
        textStyle = Body.copy(color = c.ink),
        singleLine = singleLine,
        minLines = minLines,
        cursorBrush = androidx.compose.ui.graphics.SolidColor(c.accent),
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType, imeAction = imeAction),
        decorationBox = { inner ->
            Row(
                Modifier.heightIn(min = 42.dp).padding(horizontal = 11.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (leading != null) Icon(leading, null, Modifier.size(18.dp), tint = c.inkSoft)
                Box(Modifier.weight(1f)) {
                    if (value.isEmpty()) Text(placeholder, color = c.inkSoft, style = Body)
                    inner()
                }
            }
        },
    )
}

@Composable
internal fun FieldLabel(text: String) {
    Text(text, color = Palette.colors.ink, fontWeight = FontWeight.W600, fontSize = 13.sp)
}

@Composable
internal fun Problem(failure: Failure?, modifier: Modifier = Modifier) {
    if (failure == null) return
    val c = Palette.colors
    Text(
        failure.message,
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(RoundSmall))
            .background(c.dangerWash)
            .padding(horizontal = 11.dp, vertical = 8.dp),
        color = c.danger,
        style = Body,
    )
}

@Composable
internal fun Empty(title: String, body: String? = null, modifier: Modifier = Modifier) {
    val c = Palette.colors
    Column(
        modifier.fillMaxWidth().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(title, color = c.ink, fontWeight = FontWeight.W700, fontSize = 16.sp)
        if (body != null) Text(body, color = c.inkSoft, style = Soft)
    }
}

@Composable
internal fun Loading(modifier: Modifier = Modifier) {
    Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = Palette.colors.accent)
    }
}

/** A small count badge, petrol, as on chat rows and the Friends tab. */
@Composable
internal fun Count(n: Int, modifier: Modifier = Modifier) {
    if (n <= 0) return
    val c = Palette.colors
    Box(
        modifier
            .heightIn(min = 20.dp)
            .widthIn(min = 20.dp)
            .clip(CircleShape)
            .background(c.accent)
            .padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(if (n > 99) "99+" else "$n", color = c.onAccent, fontSize = 11.sp, fontWeight = FontWeight.W700)
    }
}

internal val ScreenPad = PaddingValues(16.dp)

@Composable
internal fun RowLabel(text: String, color: Color = Palette.colors.inkSoft, style: TextStyle = Soft) {
    Text(text, color = color, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
}

@Composable
internal fun ContentColored(color: Color, content: @Composable () -> Unit) {
    androidx.compose.runtime.CompositionLocalProvider(LocalContentColor provides color, content = content)
}

@Composable
internal fun GapColumn(
    gap: Dp = 12.dp,
    modifier: Modifier = Modifier,
    content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(gap), content = content)
}

@Composable
internal fun Spacer8(): Unit = Spacer(Modifier.size(8.dp))

/** Copies text to the system clipboard; the framework service, steady across versions. */
@Composable
internal fun rememberClip(): (String) -> Unit {
    val context = androidx.compose.ui.platform.LocalContext.current
    return remember(context) {
        { text: String ->
            val manager = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as? android.content.ClipboardManager
            manager?.setPrimaryClip(android.content.ClipData.newPlainText("Home Agents", text))
            Unit
        }
    }
}
