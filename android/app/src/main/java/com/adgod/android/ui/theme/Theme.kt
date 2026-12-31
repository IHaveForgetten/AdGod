package com.adgod.android.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.adgod.core.model.ThemeMode

object AdGodColors {
    val PrimaryGreen = Color(0xFF67B279)
    val PrimaryGreenDark = Color(0xFF589968)
    val PrimaryGreenLight = Color(0xFF6FC083)
    val PrimaryGreenSoft = Color(0x1E67B279)
    val NeutralPaused = Color(0xFF8A9099)

    // Semantic stats colors aligned with PROTOCOL.md §2
    val AdsRed = Color(0xFFE05A47)
    val TrackersAmber = Color(0xFFE59A38)
    val DnsGreen = Color(0xFF67B279)
    val ThreatsPurple = Color(0xFFA78BFA)

    // Light palette (AdGuard for Android v4.x + Desktop v8.0 aligned)
    val LightBg = Color(0xFFFFFFFF)
    val LightSurface = Color(0xFFFFFFFF)
    val LightSurfaceVariant = Color(0xFFF4F5F6)
    val LightSearchBg = Color(0xFFF2F3F5)
    val LightDivider = Color(0xFFEFEFEF)
    val LightTextPrimary = Color(0xFF222426)
    val LightTextSecondary = Color(0xFF757575)

    // Dark palette (Charcoal gray matching official v4.16 dark screenshot)
    val DarkBg = Color(0xFF1B1D20)
    val DarkSurface = Color(0xFF23262B)
    val DarkSurfaceVariant = Color(0xFF272A2F)
    val DarkSearchBg = Color(0xFF272A2F)
    val DarkDivider = Color(0xFF2D3136)
    val DarkTextPrimary = Color(0xFFF3F4F6)
    val DarkTextSecondary = Color(0xFF9CA3AF)
}

private val LightColors = lightColorScheme(
    primary = AdGodColors.PrimaryGreen,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE4F2E7),
    onPrimaryContainer = Color(0xFF1E4A29),
    secondary = AdGodColors.PrimaryGreenDark,
    onSecondary = Color.White,
    background = AdGodColors.LightBg,
    onBackground = AdGodColors.LightTextPrimary,
    surface = AdGodColors.LightSurface,
    onSurface = AdGodColors.LightTextPrimary,
    surfaceVariant = AdGodColors.LightSurfaceVariant,
    onSurfaceVariant = AdGodColors.LightTextSecondary,
    outlineVariant = AdGodColors.LightDivider,
    error = AdGodColors.AdsRed
)

private val DarkColors = darkColorScheme(
    primary = AdGodColors.PrimaryGreen,
    onPrimary = Color(0xFF0E2614),
    primaryContainer = Color(0xFF23392A),
    onPrimaryContainer = Color(0xFFBDE8C6),
    secondary = AdGodColors.PrimaryGreen,
    onSecondary = Color(0xFF0E2614),
    background = AdGodColors.DarkBg,
    onBackground = AdGodColors.DarkTextPrimary,
    surface = AdGodColors.DarkSurface,
    onSurface = AdGodColors.DarkTextPrimary,
    surfaceVariant = AdGodColors.DarkSurfaceVariant,
    onSurfaceVariant = AdGodColors.DarkTextSecondary,
    outlineVariant = AdGodColors.DarkDivider,
    error = AdGodColors.AdsRed
)

private val AdGodTypography = Typography(
    headlineLarge = TextStyle(fontSize = 24.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.4).sp),
    headlineMedium = TextStyle(fontSize = 21.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.25).sp),
    titleLarge = TextStyle(fontSize = 18.sp, fontWeight = FontWeight.SemiBold),
    titleMedium = TextStyle(fontSize = 15.sp, fontWeight = FontWeight.Medium),
    bodyLarge = TextStyle(fontSize = 15.sp, fontWeight = FontWeight.Normal, lineHeight = 21.sp),
    bodyMedium = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Normal, lineHeight = 18.sp),
    labelLarge = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium),
    labelMedium = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium),
    labelSmall = TextStyle(fontSize = 11.sp, fontWeight = FontWeight.Normal)
)

@Composable
fun AdGodTheme(
    themeMode: ThemeMode = ThemeMode.SYSTEM,
    content: @Composable () -> Unit
) {
    val isDark = when (themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }
    MaterialTheme(
        colorScheme = if (isDark) DarkColors else LightColors,
        typography = AdGodTypography,
        content = content
    )
}
