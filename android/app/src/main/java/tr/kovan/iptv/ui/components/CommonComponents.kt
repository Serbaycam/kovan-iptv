package tr.kovan.iptv.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.SubcomposeAsyncImage
import tr.kovan.iptv.ui.theme.AccentAmber
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.BgSurface
import tr.kovan.iptv.ui.theme.BgSurfaceElevated
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary
import tr.kovan.iptv.ui.theme.qualityBadgeColors

@Composable
fun PillBadge(text: String, bg: Color, fg: Color, modifier: Modifier = Modifier) {
    Text(
        text = text,
        color = fg,
        fontSize = 10.sp,
        fontWeight = FontWeight.Bold,
        maxLines = 1,
        modifier = modifier
            .clip(RoundedCornerShape(5.dp))
            .background(bg)
            .padding(horizontal = 6.dp, vertical = 2.dp),
    )
}

@Composable
fun MonogramBox(title: String, modifier: Modifier = Modifier, corner: Dp = 8.dp) {
    val palette = listOf(
        Color(0xFF183452),
        Color(0xFF38214A),
        Color(0xFF144442),
        Color(0xFF4C2A20),
        Color(0xFF233054),
        Color(0xFF3A3418),
    )
    val idx = (title.hashCode() and 0x7FFFFFFF) % palette.size
    val initials = title
        .split(Regex("\\s+"))
        .mapNotNull { w -> w.firstOrNull { it.isLetterOrDigit() } }
        .take(2)
        .joinToString("")
        .uppercase()
        .ifEmpty { "TV" }

    Box(
        modifier = modifier
            .clip(RoundedCornerShape(corner))
            .background(palette[idx])
            .border(1.dp, Color(0x18FFFFFF), RoundedCornerShape(corner)),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = initials,
            color = Color(0xD8F1F5F9),
            fontWeight = FontWeight.Bold,
            fontSize = 16.sp,
        )
    }
}

@Composable
fun NetworkArtwork(
    url: String,
    title: String,
    modifier: Modifier = Modifier,
    contentScale: ContentScale = ContentScale.Crop,
    corner: Dp = 8.dp,
) {
    if (url.isBlank()) {
        MonogramBox(title = title, modifier = modifier, corner = corner)
    } else {
        SubcomposeAsyncImage(
            model = url,
            contentDescription = title,
            contentScale = contentScale,
            modifier = modifier.clip(RoundedCornerShape(corner)),
            loading = { MonogramBox(title = title, modifier = Modifier.fillMaxSize(), corner = corner) },
            error = { MonogramBox(title = title, modifier = Modifier.fillMaxSize(), corner = corner) },
        )
    }
}

@Composable
fun PosterCard(
    title: String,
    posterUrl: String,
    qualityBadge: String?,
    rating: String,
    year: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(6.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(0.68f),
        ) {
            NetworkArtwork(
                url = posterUrl,
                title = title,
                modifier = Modifier.fillMaxSize(),
                corner = 7.dp,
            )
            if (rating.isNotBlank() && rating != "0" && rating != "0.0") {
                PillBadge(
                    text = "★ $rating",
                    bg = Color(0xDC0F172A),
                    fg = AccentAmber,
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(5.dp),
                )
            }
            if (!qualityBadge.isNullOrBlank()) {
                val (bg, fg) = qualityBadgeColors(qualityBadge)
                PillBadge(
                    text = qualityBadge,
                    bg = bg,
                    fg = fg,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(5.dp),
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = title,
            color = TextPrimary,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            lineHeight = 15.sp,
        )
        if (!year.isNullOrBlank()) {
            Text(
                text = year,
                color = TextMuted,
                fontSize = 10.5.sp,
                maxLines = 1,
            )
        }
    }
}

@Composable
fun KovanSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        singleLine = true,
        placeholder = { Text(placeholder, color = TextMuted, fontSize = 14.sp) },
        leadingIcon = { Icon(Icons.Default.Search, null, tint = TextSecondary) },
        trailingIcon = {
            if (value.isNotEmpty()) {
                IconButton(onClick = { onValueChange("") }) {
                    Icon(Icons.Default.Close, "Temizle", tint = TextSecondary, modifier = Modifier.size(18.dp))
                }
            }
        },
        shape = RoundedCornerShape(12.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = AccentCyan,
            unfocusedBorderColor = BorderSubtle,
            focusedContainerColor = BgSurface,
            unfocusedContainerColor = BgSurface,
            focusedTextColor = TextPrimary,
            unfocusedTextColor = TextPrimary,
        ),
        modifier = modifier.fillMaxWidth(),
    )
}

@Composable
fun CategoryChipRow(
    chips: List<Pair<String, String>>,
    selectedId: String,
    onSelect: (String) -> Unit,
) {
    LazyRow(
        contentPadding = PaddingValues(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        items(chips, key = { it.first }) { (id, name) ->
            val selected = id == selectedId
            FilterChip(
                selected = selected,
                onClick = { onSelect(id) },
                label = {
                    Text(
                        text = name,
                        fontSize = 12.5.sp,
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                    )
                },
                colors = FilterChipDefaults.filterChipColors(
                    selectedContainerColor = Color(0x3338BDF8),
                    selectedLabelColor = AccentCyan,
                    containerColor = BgSurface,
                    labelColor = TextSecondary,
                ),
            )
        }
    }
}

@Composable
fun ThinProgressBar(ratio: Float, color: Color = AccentCyan, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .height(5.dp)
            .clip(RoundedCornerShape(4.dp))
            .background(Color(0x30FFFFFF)),
    ) {
        val clamped = ratio.coerceIn(0f, 1f)
        if (clamped > 0.01f) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(clamped)
                    .height(5.dp)
                    .clip(RoundedCornerShape(4.dp))
                    .background(color),
            )
        }
    }
}
