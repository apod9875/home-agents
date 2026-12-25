package io.github.apod9875.homeagents.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.apod9875.homeagents.labelIndex

/** The solid palette from DESIGN.md, the same the Windows app draws. */
@Immutable
internal data class HomeColors(
    val ground: Color,
    val side: Color,
    val raised: Color,
    val bar: Color,
    val onBar: Color,
    val ink: Color,
    val inkSoft: Color,
    val line: Color,
    val fieldLine: Color,
    val hover: Color,
    val chosen: Color,
    val bubble: Color,
    val mine: Color,
    val onMine: Color,
    val accent: Color,
    val accentDeep: Color,
    val onAccent: Color,
    val danger: Color,
    val dangerWash: Color,
    val good: Color,
    val shade: Color,
    val labels: List<Color>,
    val onLabels: List<Color>,
    val dark: Boolean,
) {
    fun label(id: String): Color = labels[labelIndex(id)]
    fun onLabel(id: String): Color = onLabels[labelIndex(id)]
}

private val OnLabel = Color(0xFFF9FCFE)

private val Light = HomeColors(
    ground = Color(0xFFFFFFFF),
    side = Color(0xFFF1F7F8),
    raised = Color(0xFFFFFFFF),
    bar = Color(0xFF023F44),
    onBar = Color(0xFFECF6F6),
    ink = Color(0xFF142023),
    inkSoft = Color(0xFF4D5D60),
    line = Color(0xFFDAE1E2),
    fieldLine = Color(0xFF738487),
    hover = Color(0x14142023),
    chosen = Color(0xFFCBEAEB),
    bubble = Color(0xFFE9F0F1),
    mine = Color(0xFF006972),
    onMine = Color(0xFFF9FDFD),
    accent = Color(0xFF006972),
    accentDeep = Color(0xFF00545C),
    onAccent = Color(0xFFF9FDFD),
    danger = Color(0xFFAE1B24),
    dangerWash = Color(0xFFFFEBE9),
    good = Color(0xFF1D6839),
    shade = Color(0x33203033),
    labels = listOf(
        Color(0xFF0E5794), Color(0xFFF4CD4B), Color(0xFFAC262C), Color(0xFF613F27),
        Color(0xFF22683B), Color(0xFFF39E4C), Color(0xFF282F35), Color(0xFF743981),
    ),
    onLabels = listOf(
        OnLabel, Color(0xFF2E220B), OnLabel, OnLabel,
        OnLabel, Color(0xFF341A09), OnLabel, OnLabel,
    ),
    dark = false,
)

private val Dark = HomeColors(
    ground = Color(0xFF11191A),
    side = Color(0xFF182123),
    raised = Color(0xFF1E282B),
    bar = Color(0xFF043338),
    onBar = Color(0xFFECF6F6),
    ink = Color(0xFFE8EEEF),
    inkSoft = Color(0xFFA9B5B7),
    line = Color(0xFF2E393B),
    fieldLine = Color(0xFF69777B),
    hover = Color(0x12F4FBFB),
    chosen = Color(0xFF213F42),
    bubble = Color(0xFF232D30),
    mine = Color(0xFF085C64),
    onMine = Color(0xFFF9FDFD),
    accent = Color(0xFF6CCBD0),
    accentDeep = Color(0xFF8BDCE1),
    onAccent = Color(0xFF031A1C),
    danger = Color(0xFFFAA29F),
    dangerWash = Color(0xFF482424),
    good = Color(0xFF7ED49D),
    shade = Color(0x99010304),
    labels = listOf(
        Color(0xFF0E5794), Color(0xFFF4CD4B), Color(0xFFAC262C), Color(0xFF7E5232),
        Color(0xFF22683B), Color(0xFFF39E4C), Color(0xFF5F6770), Color(0xFF743981),
    ),
    onLabels = listOf(
        OnLabel, Color(0xFF2E220B), OnLabel, OnLabel,
        OnLabel, Color(0xFF341A09), OnLabel, OnLabel,
    ),
    dark = true,
)

private val LocalHomeColors = staticCompositionLocalOf { Light }

/** The tokens, reached as `Palette.colors` inside any composable under [HomeAgentsTheme]. */
internal object Palette {
    val colors: HomeColors
        @Composable get() = LocalHomeColors.current
}

internal val Round = 12.dp
internal val RoundSmall = 8.dp

private fun scheme(c: HomeColors) = (if (c.dark) darkColorScheme() else lightColorScheme()).copy(
    primary = c.accent,
    onPrimary = c.onAccent,
    background = c.ground,
    onBackground = c.ink,
    surface = c.raised,
    onSurface = c.ink,
    surfaceVariant = c.side,
    onSurfaceVariant = c.inkSoft,
    outline = c.line,
    outlineVariant = c.line,
    error = c.danger,
    onError = c.onAccent,
    scrim = c.shade,
)

private val Type = Typography().run {
    copy(
        headlineSmall = headlineSmall.copy(fontSize = 22.sp, fontWeight = FontWeight.W700, lineHeight = 28.sp),
        titleLarge = titleLarge.copy(fontSize = 20.sp, fontWeight = FontWeight.W700),
        titleMedium = titleMedium.copy(fontSize = 17.sp, fontWeight = FontWeight.W700),
        bodyLarge = bodyLarge.copy(fontSize = 15.sp, lineHeight = 21.sp),
        bodyMedium = bodyMedium.copy(fontSize = 14.sp),
        labelLarge = labelLarge.copy(fontSize = 14.sp, fontWeight = FontWeight.W600),
        labelMedium = labelMedium.copy(fontSize = 12.5.sp),
    )
}

internal val Body: TextStyle = Type.bodyLarge
internal val Soft: TextStyle = Type.labelMedium

@Composable
internal fun HomeAgentsTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val colors = if (dark) Dark else Light
    CompositionLocalProvider(LocalHomeColors provides colors) {
        MaterialTheme(colorScheme = scheme(colors), typography = Type, content = content)
    }
}
