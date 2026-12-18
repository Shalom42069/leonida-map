package de.marlon.leonidamap.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import de.marlon.leonidamap.data.Category

val ViceePink = Color(0xFFFF4FA3)
val SunsetOrange = Color(0xFFFF9F45)
val OceanTeal = Color(0xFF3FE0D0)

private val Scheme = darkColorScheme(
    primary = ViceePink,
    onPrimary = Color.White,
    primaryContainer = Color(0xFF5A1A42),
    onPrimaryContainer = Color(0xFFFFD8EA),
    secondary = SunsetOrange,
    onSecondary = Color(0xFF2A1400),
    secondaryContainer = Color(0xFF4A2A12),
    onSecondaryContainer = Color(0xFFFFDCC2),
    tertiary = OceanTeal,
    onTertiary = Color(0xFF00201D),
    background = Color(0xFF120B1E),
    onBackground = Color(0xFFF1E6F5),
    surface = Color(0xFF160E24),
    onSurface = Color(0xFFF1E6F5),
    surfaceVariant = Color(0xFF2E2140),
    onSurfaceVariant = Color(0xFFCDBFD8),
    surfaceContainerLowest = Color(0xFF0E0818),
    surfaceContainerLow = Color(0xFF1A1129),
    surfaceContainer = Color(0xFF201531),
    surfaceContainerHigh = Color(0xFF291C3C),
    surfaceContainerHighest = Color(0xFF332446),
    outline = Color(0xFF8C7C99),
    outlineVariant = Color(0xFF44365A),
)

@Composable
fun LeonidaTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = Scheme, content = content)
}

@Composable
fun CategoryIcon(category: Category?, size: Dp = 30.dp, modifier: Modifier = Modifier) {
    Box(
        modifier
            .size(size)
            .clip(CircleShape)
            .background(category?.let { Color(it.color) } ?: Color.Gray),
        contentAlignment = Alignment.Center,
    ) {
        Text(category?.icon ?: "📍", fontSize = (size.value * 0.48f).sp)
    }
}
