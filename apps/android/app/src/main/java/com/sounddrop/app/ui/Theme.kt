package com.sounddrop.app.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val DarkPalette = darkColorScheme(
    primary = Color(0xFF38BDF8),
    secondary = Color(0xFF34D399),
    background = Color(0xFF0A0D14),
    surface = Color(0xFF121826),
    surfaceVariant = Color(0xFF1B2436),
    onPrimary = Color(0xFF04131E),
    onBackground = Color(0xFFF1F5F9),
    onSurface = Color(0xFFF1F5F9),
)

private val LightPalette = lightColorScheme(
    primary = Color(0xFF0284C7),
    secondary = Color(0xFF059669),
    background = Color(0xFFF6F8FB),
    surface = Color(0xFFFFFFFF),
    surfaceVariant = Color(0xFFEDF2F7),
    onPrimary = Color.White,
    onBackground = Color(0xFF0F172A),
    onSurface = Color(0xFF0F172A),
)

@Composable
fun SoundDropTheme(content: @Composable () -> Unit) {
    val scheme = if (isSystemInDarkTheme()) DarkPalette else LightPalette
    MaterialTheme(colorScheme = scheme, content = content)
}
