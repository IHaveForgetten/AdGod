package com.adgod.android.ui.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.adgod.android.EngineStatus
import com.adgod.android.R
import com.adgod.android.ui.theme.AdGodColors
import java.util.Locale

/**
 * Unified AdGod brand emblem rendering the desktop official icon PNG verbatim
 * (src-tauri/icons/icon.png -> drawable-nodpi/ic_adgod_logo.png).
 * Desaturates smoothly when paused.
 */
@Composable
fun AdGodBrandLogo(
    modifier: Modifier = Modifier,
    size: Dp = 28.dp,
    enabled: Boolean = true
) {
    val pausedFilter = remember {
        ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) })
    }
    Image(
        painter = painterResource(id = R.drawable.ic_adgod_logo),
        contentDescription = null,
        contentScale = ContentScale.Fit,
        colorFilter = if (enabled) null else pausedFilter,
        modifier = modifier
            .size(size)
            .alpha(if (enabled) 1f else 0.72f)
    )
}

/**
 * 2x2 geometric outlined icon matching the official App management tab & screen header.
 */
@Composable
fun AdGodAppManagementIcon(
    color: Color,
    size: Dp = 24.dp,
    strokeWidth: Dp = 1.8.dp,
    modifier: Modifier = Modifier
) {
    Canvas(modifier = modifier.size(size)) {
        val sw = strokeWidth.toPx()
        val u = this.size.width / 24f
        val stroke = Stroke(width = sw, cap = StrokeCap.Round, join = StrokeJoin.Round)
        // Top-left square
        drawRoundRect(
            color = color,
            topLeft = Offset(3.5f * u, 3.5f * u),
            size = Size(6.8f * u, 6.8f * u),
            cornerRadius = CornerRadius(1.4f * u, 1.4f * u),
            style = stroke
        )
        // Top-right circle
        drawCircle(
            color = color,
            radius = 3.5f * u,
            center = Offset(17.1f * u, 6.9f * u),
            style = stroke
        )
        // Bottom-left triangle
        val tri = Path().apply {
            moveTo(6.9f * u, 13.7f * u)
            lineTo(10.5f * u, 20.3f * u)
            lineTo(3.3f * u, 20.3f * u)
            close()
        }
        drawPath(path = tri, color = color, style = stroke)
        // Bottom-right square
        drawRoundRect(
            color = color,
            topLeft = Offset(13.7f * u, 13.7f * u),
            size = Size(6.8f * u, 6.8f * u),
            cornerRadius = CornerRadius(1.4f * u, 1.4f * u),
            style = stroke
        )
    }
}

/**
 * Signature horizontal pill hero switch inspired by official AdGuard for Android v4.x.
 */
@Composable
fun AdGodHeroSwitch(
    status: EngineStatus,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val active = status == EngineStatus.RUNNING || status == EngineStatus.LOCAL_PROXY_RUNNING
    val starting = status == EngineStatus.STARTING

    val trackStart by animateColorAsState(
        targetValue = when {
            active || starting -> AdGodColors.PrimaryGreen
            else -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.36f)
        },
        animationSpec = tween(260),
        label = "hero_track_start"
    )
    val trackEnd by animateColorAsState(
        targetValue = when {
            active || starting -> AdGodColors.PrimaryGreenDark
            else -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.44f)
        },
        animationSpec = tween(260),
        label = "hero_track_end"
    )

    val thumbOffset by animateDpAsState(
        targetValue = if (active || starting) 40.dp else (-2).dp,
        animationSpec = tween(260),
        label = "hero_thumb_offset"
    )

    Box(
        modifier = modifier
            .width(92.dp)
            .height(54.dp)
            .clickable(
                enabled = !starting,
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onClick
            ),
        contentAlignment = Alignment.CenterStart
    ) {
        // Horizontal capsule track
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(38.dp)
                .clip(CircleShape)
                .background(Brush.horizontalGradient(listOf(trackStart, trackEnd)))
        )

        // Elevated circular white thumb overlapping the track
        Box(
            modifier = Modifier
                .offset(x = thumbOffset)
                .size(52.dp)
                .shadow(elevation = 6.dp, shape = CircleShape, clip = false)
                .clip(CircleShape)
                .background(Color.White),
            contentAlignment = Alignment.Center
        ) {
            when {
                starting -> CircularProgressIndicator(
                    color = AdGodColors.PrimaryGreen,
                    strokeWidth = 3.dp,
                    modifier = Modifier.size(22.dp)
                )
                active -> Canvas(modifier = Modifier.size(22.dp)) {
                    val u = size.width / 24f
                    val p = Path().apply {
                        moveTo(4.5f * u, 12.6f * u)
                        lineTo(9.8f * u, 17.8f * u)
                        lineTo(19.6f * u, 6.8f * u)
                    }
                    drawPath(
                        path = p,
                        color = AdGodColors.PrimaryGreen,
                        style = Stroke(width = 2.8f * u, cap = StrokeCap.Round, join = StrokeJoin.Round)
                    )
                }
                else -> Canvas(modifier = Modifier.size(20.dp)) {
                    val u = size.width / 24f
                    drawLine(
                        color = Color(0xFFB0B7C0),
                        start = Offset(6f * u, 12f * u),
                        end = Offset(18f * u, 12f * u),
                        strokeWidth = 2.6f * u,
                        cap = StrokeCap.Round
                    )
                }
            }
        }
    }
}

/**
 * Slim pill toggle switch matching official AdGuard for Android v4.x Protection / Settings rows.
 */
@Composable
fun AdGodSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true
) {
    val trackColor by animateColorAsState(
        targetValue = when {
            !enabled && checked -> AdGodColors.PrimaryGreen.copy(alpha = 0.45f)
            !enabled -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.22f)
            checked -> AdGodColors.PrimaryGreen
            else -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.34f)
        },
        animationSpec = tween(200),
        label = "slim_switch_track"
    )
    val thumbOffset by animateDpAsState(
        targetValue = if (checked) 21.dp else 1.dp,
        animationSpec = tween(200),
        label = "slim_switch_thumb"
    )

    Box(
        modifier = modifier
            .width(44.dp)
            .height(26.dp)
            .clickable(
                enabled = enabled,
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = { onCheckedChange(!checked) }
            ),
        contentAlignment = Alignment.CenterStart
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(18.dp)
                .clip(CircleShape)
                .background(trackColor)
        )
        Box(
            modifier = Modifier
                .offset(x = thumbOffset)
                .size(22.dp)
                .shadow(elevation = 2.dp, shape = CircleShape, clip = false)
                .clip(CircleShape)
                .background(Color.White)
        )
    }
}

@Composable
fun AdGodHairlineDivider(modifier: Modifier = Modifier) {
    HorizontalDivider(
        modifier = modifier,
        thickness = 1.dp,
        color = MaterialTheme.colorScheme.outlineVariant
    )
}

/**
 * Frameless hairline-divided list row matching official AdGuard for Android v4.x lists.
 */
@Composable
fun AdGodListRow(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    icon: ImageVector? = null,
    iconTint: Color = AdGodColors.PrimaryGreen,
    leadingContent: (@Composable () -> Unit)? = null,
    trailingContent: (@Composable () -> Unit)? = null,
    showChevron: Boolean = false,
    showDivider: Boolean = true,
    onClick: (() -> Unit)? = null
) {
    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
                .padding(horizontal = 20.dp, vertical = 15.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (leadingContent != null) {
                leadingContent()
                Spacer(Modifier.width(16.dp))
            } else if (icon != null) {
                Icon(
                    imageVector = icon,
                    contentDescription = null,
                    tint = iconTint,
                    modifier = Modifier.size(24.dp)
                )
                Spacer(Modifier.width(16.dp))
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                if (!subtitle.isNullOrBlank()) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }
            if (trailingContent != null) {
                Spacer(Modifier.width(12.dp))
                trailingContent()
            } else if (showChevron) {
                Spacer(Modifier.width(8.dp))
                Icon(
                    imageVector = Icons.Filled.ChevronRight,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                    modifier = Modifier.size(20.dp)
                )
            }
        }
        if (showDivider) {
            AdGodHairlineDivider(modifier = Modifier.padding(start = 20.dp, end = 20.dp))
        }
    }
}

/**
 * Centered header matching official App management / Statistics / Protection / General screens.
 */
@Composable
fun AdGodScreenHeader(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    iconContent: (@Composable () -> Unit)? = null,
    actions: (@Composable () -> Unit)? = null
) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp)
    ) {
        if (actions != null) {
            Row(
                modifier = Modifier.align(Alignment.TopEnd),
                verticalAlignment = Alignment.CenterVertically
            ) {
                actions()
            }
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = if (iconContent != null) 14.dp else 4.dp, bottom = 6.dp),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            if (iconContent != null) {
                iconContent()
                Spacer(Modifier.height(10.dp))
            }
            Text(
                text = title,
                style = MaterialTheme.typography.headlineLarge,
                color = MaterialTheme.colorScheme.onSurface,
                textAlign = TextAlign.Center
            )
            if (!subtitle.isNullOrBlank()) {
                Spacer(Modifier.height(4.dp))
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center
                )
            }
        }
    }
}

/**
 * Flat filled rounded search bar matching official App management screenshot.
 */
@Composable
fun AdGodSearchBar(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier
) {
    val bgColor = MaterialTheme.colorScheme.surfaceVariant
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(44.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(bgColor)
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(
            imageVector = Icons.Outlined.Search,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
            modifier = Modifier.size(18.dp)
        )
        Spacer(Modifier.width(8.dp))
        Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (value.isEmpty()) {
                Text(
                    text = placeholder,
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
                cursorBrush = SolidColor(AdGodColors.PrimaryGreen),
                modifier = Modifier.fillMaxWidth()
            )
        }
        if (value.isNotEmpty()) {
            IconButton(
                onClick = { onValueChange("") },
                modifier = Modifier.size(28.dp)
            ) {
                Icon(
                    imageVector = Icons.Filled.Close,
                    contentDescription = "Clear",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(16.dp)
                )
            }
        }
    }
}

@Composable
fun AdGodCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable () -> Unit
) {
    val clickableMod = if (onClick != null) modifier.clip(RoundedCornerShape(14.dp)).clickable(onClick = onClick) else modifier
    Card(
        modifier = clickableMod.fillMaxWidth(),
        shape = RoundedCornerShape(14.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp)
    ) {
        content()
    }
}

@Composable
fun StatKpiCard(
    label: String,
    value: String,
    accent: Color,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(14.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shadowElevation = 0.dp
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(
                text = value,
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold,
                color = accent
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
fun StatusPill(text: String, color: Color, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(99.dp))
            .background(color.copy(alpha = 0.12f))
            .padding(horizontal = 10.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        Box(modifier = Modifier.size(6.dp).clip(CircleShape).background(color))
        Text(
            text = text,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            color = color,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SubPageTopBar(
    title: String,
    onBack: () -> Unit,
    actions: @Composable () -> Unit = {}
) {
    Column {
        TopAppBar(
            title = { Text(title, style = MaterialTheme.typography.titleLarge) },
            navigationIcon = {
                IconButton(onClick = onBack) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                }
            },
            actions = { actions() },
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = MaterialTheme.colorScheme.background
            )
        )
        AdGodHairlineDivider()
    }
}

fun formatBytes(bytes: Long): String {
    if (bytes <= 0L) return "0 B"
    val units = arrayOf("B", "KB", "MB", "GB")
    var value = bytes.toDouble()
    var idx = 0
    while (value >= 1024.0 && idx < units.lastIndex) {
        value /= 1024.0
        idx++
    }
    return if (idx == 0) "$bytes B" else String.format(Locale.US, "%.1f %s", value, units[idx])
}

fun formatCompactCount(count: Long): String = when {
    count >= 1_000_000 -> String.format(Locale.US, "%.1fM", count / 1_000_000.0)
    count >= 10_000 -> String.format(Locale.US, "%.1fK", count / 1_000.0)
    else -> count.toString()
}
