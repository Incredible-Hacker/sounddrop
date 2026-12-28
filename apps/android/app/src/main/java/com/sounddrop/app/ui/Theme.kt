package com.sounddrop.app.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// Veritron design tokens: warm neutral graphite dark, editorial paper light, one indigo accent
object VeritronColors {
    val DarkHairline = Color(0xFF222220)
    val DarkStrong = Color(0xFF343430)
    val DarkSurface0 = Color(0xFF111110)
    val DarkSurface1 = Color(0xFF171716)
    val DarkSurface2 = Color(0xFF1F1F1D)
    val DarkAccentSoft = Color(0xFF25273A)
    val DarkEmeraldSoft = Color(0xFF1C2923)
    val DarkAmber = Color(0xFFE0B25F)
    val DarkAmberSoft = Color(0xFF2C2619)

    val LightHairline = Color(0xFFE3E1DA)
    val LightStrong = Color(0xFFCFCDC5)
    val LightSurface0 = Color(0xFFF5F4F0)
    val LightSurface1 = Color(0xFFECEBE6)
    val LightSurface2 = Color(0xFFFFFFFF)
    val LightAccentSoft = Color(0xFFE7E9F6)
    val LightEmeraldSoft = Color(0xFFE3F0E8)
    val LightAmber = Color(0xFF7D520F)
    val LightAmberSoft = Color(0xFFF7EBD8)
}

private val DarkPalette = darkColorScheme(
    primary = Color(0xFF9AA6F5),
    onPrimary = Color(0xFF111110),
    primaryContainer = Color(0xFF25273A),
    onPrimaryContainer = Color(0xFF9AA6F5),
    secondary = Color(0xFF79C99E),
    onSecondary = Color(0xFF111110),
    secondaryContainer = Color(0xFF1C2923),
    onSecondaryContainer = Color(0xFF79C99E),
    error = Color(0xFFEE8C8C),
    errorContainer = Color(0xFF2F1E1E),
    onErrorContainer = Color(0xFFEE8C8C),
    background = Color(0xFF111110),
    onBackground = Color(0xFFECECE8),
    surface = Color(0xFF171716),
    onSurface = Color(0xFFECECE8),
    surfaceVariant = Color(0xFF1F1F1D),
    onSurfaceVariant = Color(0xFF96968E),
    outline = Color(0xFF343430),
    outlineVariant = Color(0xFF222220),
)

private val LightPalette = lightColorScheme(
    primary = Color(0xFF3A4CB0),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE7E9F6),
    onPrimaryContainer = Color(0xFF3446A8),
    secondary = Color(0xFF1F6B47),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE3F0E8),
    onSecondaryContainer = Color(0xFF1F6B47),
    error = Color(0xFFA93232),
    errorContainer = Color(0xFFF6E3E2),
    onErrorContainer = Color(0xFFA93232),
    background = Color(0xFFF5F4F0),
    onBackground = Color(0xFF1B1B19),
    surface = Color(0xFFECEBE6),
    onSurface = Color(0xFF1B1B19),
    surfaceVariant = Color(0xFFFFFFFF),
    onSurfaceVariant = Color(0xFF606059),
    outline = Color(0xFFCFCDC5),
    outlineVariant = Color(0xFFE3E1DA),
)

@Composable
fun SoundDropTheme(content: @Composable () -> Unit) {
    val scheme = if (isSystemInDarkTheme()) DarkPalette else LightPalette
    MaterialTheme(colorScheme = scheme, content = content)
}
