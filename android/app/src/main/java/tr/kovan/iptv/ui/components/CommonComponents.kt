package tr.kovan.iptv.ui.components

import android.content.res.Configuration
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
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.FormatListBulleted
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.automirrored.filled.ViewList
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import coil.compose.SubcomposeAsyncImage
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.theme.AccentAmber
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSidebar
import tr.kovan.iptv.ui.theme.BgSurface
import tr.kovan.iptv.ui.theme.BgSurfaceElevated
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary
import tr.kovan.iptv.ui.theme.qualityBadgeColors

data class CategoryOption(
    val id: String,
    val name: String,
    val count: Int? = null,
    val isSpecial: Boolean = false,
)

@Composable
fun rememberIsLandscape(): Boolean {
    val config = LocalConfiguration.current
    return config.orientation == Configuration.ORIENTATION_LANDSCAPE || config.screenWidthDp >= 600
}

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
            fontSize = 15.sp,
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
                        .padding(4.dp),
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
                        .padding(4.dp),
                )
            }
        }
        Spacer(Modifier.height(6.dp))
        Text(
            text = title,
            color = TextPrimary,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
            minLines = 2,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            lineHeight = 15.sp,
        )
        Text(
            text = year?.takeIf { it.isNotBlank() } ?: " ",
            color = TextMuted,
            fontSize = 10.5.sp,
            maxLines = 1,
        )
    }
}

/**
 * Compact, ergonomic 42.dp search field so portrait and landscape screens keep maximum room for content.
 */
@Composable
fun KovanSearchField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    height: Dp = 42.dp,
) {
    Row(
        modifier = modifier
            .height(height)
            .clip(RoundedCornerShape(11.dp))
            .background(BgSurface)
            .border(
                width = 1.dp,
                color = if (value.isNotEmpty()) AccentCyan.copy(alpha = 0.65f) else BorderSubtle,
                shape = RoundedCornerShape(11.dp),
            )
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Default.Search,
            contentDescription = null,
            tint = if (value.isNotEmpty()) AccentCyan else TextSecondary,
            modifier = Modifier.size(18.dp),
        )
        Spacer(Modifier.width(8.dp))
        Box(
            modifier = Modifier.weight(1f),
            contentAlignment = Alignment.CenterStart,
        ) {
            if (value.isEmpty()) {
                Text(
                    text = placeholder,
                    color = TextMuted,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = true,
                textStyle = TextStyle(
                    color = TextPrimary,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.Normal,
                ),
                cursorBrush = SolidColor(AccentCyan),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (value.isNotEmpty()) {
            IconButton(
                onClick = { onValueChange("") },
                modifier = Modifier.size(28.dp),
            ) {
                Icon(
                    imageVector = Icons.Default.Close,
                    contentDescription = "Temizle",
                    tint = TextSecondary,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
    }
}

/**
 * Tactile single-row Category List selector button used in Portrait mode (replaces awkward horizontal bubbles).
 */
@Composable
fun CategoryPickerBar(
    selectedLabel: String,
    selectedCount: Int?,
    isFiltered: Boolean,
    totalCategoryCount: Int,
    onOpenCategories: () -> Unit,
    onClearCategory: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(44.dp)
            .clip(RoundedCornerShape(11.dp))
            .background(if (isFiltered) Color(0xFF17273E) else BgSurface)
            .border(
                width = 1.dp,
                color = if (isFiltered) AccentCyan.copy(alpha = 0.6f) else BorderSubtle,
                shape = RoundedCornerShape(11.dp),
            )
            .clickable(onClick = onOpenCategories)
            .padding(start = 12.dp, end = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.AutoMirrored.Filled.FormatListBulleted,
            contentDescription = "Kategoriler",
            tint = AccentCyan,
            modifier = Modifier.size(19.dp),
        )
        Spacer(Modifier.width(9.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = selectedLabel,
                color = TextPrimary,
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (selectedCount != null) {
            PillBadge(
                text = "%,d".format(selectedCount),
                bg = if (isFiltered) Color(0x3338BDF8) else BgSurfaceElevated,
                fg = if (isFiltered) AccentCyan else TextSecondary,
            )
            Spacer(Modifier.width(4.dp))
        } else if (totalCategoryCount > 0) {
            Text(
                text = "$totalCategoryCount kat.",
                color = TextMuted,
                fontSize = 11.sp,
            )
            Spacer(Modifier.width(4.dp))
        }
        if (isFiltered) {
            IconButton(
                onClick = onClearCategory,
                modifier = Modifier.size(30.dp),
            ) {
                Icon(
                    imageVector = Icons.Default.Close,
                    contentDescription = "Tümüne dön",
                    tint = TextSecondary,
                    modifier = Modifier.size(16.dp),
                )
            }
        }
        Icon(
            imageVector = Icons.Default.KeyboardArrowDown,
            contentDescription = "Kategori Listesini Aç",
            tint = AccentCyan,
            modifier = Modifier.size(22.dp),
        )
    }
}

/**
 * Full-height vertical searchable Category List (used directly as left pane in Landscape
 * and inside CategoryListSheet in Portrait).
 */
@Composable
fun CategoryListPanel(
    title: String,
    categories: List<CategoryOption>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
    onClose: (() -> Unit)? = null,
) {
    var filterQuery by remember { mutableStateOf("") }
    val normalizedQuery = remember(filterQuery) { TextUtil.normalizeSearchText(filterQuery) }

    val specialItems = remember(categories, normalizedQuery) {
        categories.filter { item ->
            item.isSpecial && (normalizedQuery.isEmpty() || TextUtil.normalizeSearchText(item.name).contains(normalizedQuery))
        }
    }
    val normalItems = remember(categories, normalizedQuery) {
        categories.filter { item ->
            !item.isSpecial && (normalizedQuery.isEmpty() || TextUtil.normalizeSearchText(item.name).contains(normalizedQuery))
        }
    }

    Column(
        modifier = modifier
            .background(BgSidebar)
            .padding(horizontal = 10.dp, vertical = 10.dp),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = title,
                color = TextPrimary,
                fontSize = 15.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.weight(1f),
            )
            PillBadge(
                text = "${normalItems.size}",
                bg = BgSurfaceElevated,
                fg = TextSecondary,
            )
            if (onClose != null) {
                Spacer(Modifier.width(4.dp))
                IconButton(onClick = onClose, modifier = Modifier.size(32.dp)) {
                    Icon(Icons.Default.Close, "Kapat", tint = TextSecondary, modifier = Modifier.size(19.dp))
                }
            }
        }

        Spacer(Modifier.height(8.dp))

        KovanSearchField(
            value = filterQuery,
            onValueChange = { filterQuery = it },
            placeholder = "Kategori ara...",
            height = 38.dp,
            modifier = Modifier.fillMaxWidth(),
        )

        Spacer(Modifier.height(8.dp))

        if (specialItems.isEmpty() && normalItems.isEmpty()) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentAlignment = Alignment.Center,
            ) {
                Text("Eşleşen kategori yok.", color = TextMuted, fontSize = 13.sp)
            }
        } else {
            LazyColumn(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
                contentPadding = PaddingValues(bottom = 12.dp),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                items(specialItems, key = { "sp_${it.id}" }) { item ->
                    CategoryListRow(
                        item = item,
                        selected = item.id == selectedId,
                        onClick = { onSelect(item.id) },
                    )
                }

                if (specialItems.isNotEmpty() && normalItems.isNotEmpty()) {
                    item(key = "cat_divider") {
                        HorizontalDivider(
                            color = BorderSubtle.copy(alpha = 0.7f),
                            modifier = Modifier.padding(vertical = 6.dp, horizontal = 4.dp),
                        )
                    }
                }

                items(normalItems, key = { "cat_${it.id}" }) { item ->
                    CategoryListRow(
                        item = item,
                        selected = item.id == selectedId,
                        onClick = { onSelect(item.id) },
                    )
                }
            }
        }
    }
}

@Composable
private fun CategoryListRow(
    item: CategoryOption,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 42.dp)
            .clip(RoundedCornerShape(9.dp))
            .background(if (selected) Color(0x2B38BDF8) else Color.Transparent)
            .border(
                width = if (selected) 1.dp else 0.dp,
                color = if (selected) AccentCyan.copy(alpha = 0.55f) else Color.Transparent,
                shape = RoundedCornerShape(9.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (item.isSpecial) {
            val icon = when (item.id) {
                "__fav__" -> Icons.Default.Star
                "__recent__" -> Icons.Default.History
                else -> Icons.AutoMirrored.Filled.ViewList
            }
            val tint = when {
                selected -> AccentCyan
                item.id == "__fav__" -> AccentAmber
                else -> TextSecondary
            }
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = tint,
                modifier = Modifier.size(16.dp),
            )
            Spacer(Modifier.width(8.dp))
        }

        Text(
            text = item.name,
            color = if (selected) AccentCyan else TextPrimary,
            fontSize = 13.sp,
            fontWeight = if (selected || item.isSpecial) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )

        if (item.count != null && item.count > 0) {
            Spacer(Modifier.width(6.dp))
            Text(
                text = "%,d".format(item.count),
                color = if (selected) AccentCyan else TextMuted,
                fontSize = 11.sp,
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            )
        }

        if (selected) {
            Spacer(Modifier.width(6.dp))
            Icon(
                imageVector = Icons.Default.Check,
                contentDescription = "Seçili",
                tint = AccentCyan,
                modifier = Modifier.size(16.dp),
            )
        }
    }
}

/**
 * Clean bottom-sheet style vertical Category List picker for Portrait phones.
 */
@Composable
fun CategoryListSheet(
    title: String,
    categories: List<CategoryOption>,
    selectedId: String,
    onSelect: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0x99000000))
                .clickable(onClick = onDismiss),
            contentAlignment = Alignment.BottomCenter,
        ) {
            Surface(
                modifier = Modifier
                    .fillMaxWidth()
                    .fillMaxHeight(0.84f)
                    .clickable(enabled = false) {},
                shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
                color = BgSidebar,
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .navigationBarsPadding(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Spacer(Modifier.height(8.dp))
                    Box(
                        modifier = Modifier
                            .width(42.dp)
                            .height(4.dp)
                            .clip(RoundedCornerShape(2.dp))
                            .background(BorderSubtle),
                    )
                    Spacer(Modifier.height(4.dp))
                    CategoryListPanel(
                        title = title,
                        categories = categories,
                        selectedId = selectedId,
                        onSelect = { id ->
                            onSelect(id)
                            onDismiss()
                        },
                        onClose = onDismiss,
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f),
                    )
                }
            }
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
