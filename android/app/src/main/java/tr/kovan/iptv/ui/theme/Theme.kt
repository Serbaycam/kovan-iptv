package tr.kovan.iptv.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val BgRoot = Color(0xFF0B0E14)
val BgSidebar = Color(0xFF111621)
val BgSurface = Color(0xFF181F2E)
val BgSurfaceElevated = Color(0xFF1F293D)
val BorderSubtle = Color(0xFF2C3850)

val TextPrimary = Color(0xFFF1F5F9)
val TextSecondary = Color(0xFF94A3B8)
val TextMuted = Color(0xFF64748B)

val AccentCyan = Color(0xFF38BDF8)
val AccentAmber = Color(0xFFF59E0B)
val AccentGreen = Color(0xFF10B981)
val AccentRed = Color(0xFFEF4444)
val AccentPurple = Color(0xFFA855F7)

private val KovanColorScheme = darkColorScheme(
    primary = AccentCyan,
    onPrimary = BgRoot,
    secondary = AccentAmber,
    onSecondary = BgRoot,
    tertiary = AccentGreen,
    background = BgRoot,
    onBackground = TextPrimary,
    surface = BgSurface,
    onSurface = TextPrimary,
    surfaceVariant = BgSidebar,
    onSurfaceVariant = TextSecondary,
    outline = BorderSubtle,
    error = AccentRed,
)

@Composable
fun KovanTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = KovanColorScheme,
        content = content,
    )
}

fun qualityBadgeColors(badge: String): Pair<Color, Color> = when (badge) {
    "4K", "UHD" -> Color(0xFF78350F) to AccentAmber
    "QHD", "2K" -> Color(0xFF065F46) to Color(0xFF6EE7B7)
    "HEVC", "RAW" -> Color(0xFF581C87) to Color(0xFFE9D5FF)
    "FHD" -> Color(0xFF0C4A6E) to AccentCyan
    "HD" -> Color(0xFF064E3B) to AccentGreen
    else -> BgSurfaceElevated to TextSecondary
}
