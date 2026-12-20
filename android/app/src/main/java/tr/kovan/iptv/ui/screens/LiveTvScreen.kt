package tr.kovan.iptv.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.MenuOpen
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.StarBorder
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.EpgEntry
import tr.kovan.iptv.data.model.LiveStream
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.components.CategoryListPanel
import tr.kovan.iptv.ui.components.CategoryListSheet
import tr.kovan.iptv.ui.components.CategoryOption
import tr.kovan.iptv.ui.components.CategoryPickerBar
import tr.kovan.iptv.ui.components.KovanSearchField
import tr.kovan.iptv.ui.components.NetworkArtwork
import tr.kovan.iptv.ui.components.PillBadge
import tr.kovan.iptv.ui.components.ThinProgressBar
import tr.kovan.iptv.ui.components.rememberIsLandscape
import tr.kovan.iptv.ui.theme.AccentAmber
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.AccentGreen
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSidebar
import tr.kovan.iptv.ui.theme.BgSurface
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary
import tr.kovan.iptv.ui.theme.qualityBadgeColors
import tr.kovan.iptv.ui.viewmodel.KovanUiState

@Composable
fun LiveTvScreen(
    state: KovanUiState,
    onSearchChange: (String) -> Unit,
    onSelectCategory: (String) -> Unit,
    onPlayChannel: (LiveStream) -> Unit,
    onToggleFavorite: (LiveStream, String) -> Unit,
    onOpenEpg: (LiveStream) -> Unit,
    onCloseEpg: () -> Unit,
    onPlayArchive: (LiveStream, EpgEntry) -> Unit,
) {
    val isLandscape = rememberIsLandscape()
    var showCategorySheet by remember { mutableStateOf(false) }
    var showLandscapeSidebar by rememberSaveable { mutableStateOf(true) }

    val categoryNameMap = remember(state.liveCategories) {
        state.liveCategories.associate { it.categoryId to it.categoryName }
    }

    val liveFavCount = remember(state.favorites) {
        state.favorites.count { it.kind == ContentKind.LIVE }
    }

    val visibleTotalCount = remember(state.liveCategoryCounts, state.counts.live) {
        state.liveCategoryCounts.values.sum().takeIf { it > 0 } ?: state.counts.live
    }

    val categoryOptions = remember(
        state.liveCategories,
        state.liveCategoryCounts,
        state.settings.hideAdult,
        visibleTotalCount,
        liveFavCount,
        state.recentLive.size,
    ) {
        buildList {
            add(CategoryOption("", "Tüm Kanallar", visibleTotalCount, isSpecial = true))
            add(CategoryOption("__fav__", "Favori Kanallar", liveFavCount, isSpecial = true))
            add(CategoryOption("__recent__", "Son İzlenenler", state.recentLive.size, isSpecial = true))
            state.liveCategories.forEach { cat ->
                if (!state.settings.hideAdult || !TextUtil.isAdultName(cat.categoryName)) {
                    add(
                        CategoryOption(
                            id = cat.categoryId,
                            name = cat.categoryName,
                            count = state.liveCategoryCounts[cat.categoryId],
                        ),
                    )
                }
            }
        }
    }

    val selectedOption = remember(categoryOptions, state.selectedLiveCat) {
        categoryOptions.firstOrNull { it.id == state.selectedLiveCat }
            ?: CategoryOption("", "Tüm Kanallar", visibleTotalCount, isSpecial = true)
    }

    if (isLandscape) {
        // Landscape: Dual-Pane Layout (Left Searchable Category List + Right Channel Grid)
        Row(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
        ) {
            if (showLandscapeSidebar) {
                CategoryListPanel(
                    title = "Kategoriler",
                    categories = categoryOptions,
                    selectedId = state.selectedLiveCat,
                    onSelect = onSelectCategory,
                    modifier = Modifier
                        .width(236.dp)
                        .fillMaxHeight(),
                )
                VerticalDivider(color = BorderSubtle, thickness = 1.dp)
            }

            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    IconButton(
                        onClick = { showLandscapeSidebar = !showLandscapeSidebar },
                        modifier = Modifier
                            .size(38.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(BgSurface)
                            .border(1.dp, BorderSubtle, RoundedCornerShape(10.dp)),
                    ) {
                        Icon(
                            imageVector = if (showLandscapeSidebar) Icons.AutoMirrored.Filled.MenuOpen else Icons.Default.Menu,
                            contentDescription = "Kategori Paneli",
                            tint = AccentCyan,
                            modifier = Modifier.size(20.dp),
                        )
                    }

                    Column(modifier = Modifier.weight(0.9f)) {
                        Text(
                            text = selectedOption.name,
                            color = TextPrimary,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${state.liveChannels.size} kanal",
                            color = TextMuted,
                            fontSize = 11.sp,
                        )
                    }

                    KovanSearchField(
                        value = state.liveSearch,
                        onValueChange = onSearchChange,
                        placeholder = "Kanal ara...",
                        height = 38.dp,
                        modifier = Modifier.weight(1.1f),
                    )
                }

                if (state.liveChannels.isEmpty()) {
                    EmptyLiveState(hasSearch = state.liveSearch.isNotBlank())
                } else {
                    LazyVerticalGrid(
                        columns = GridCells.Adaptive(minSize = 270.dp),
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(state.liveChannels, key = { it.streamId }) { channel ->
                            val isFav = (ContentKind.LIVE to channel.streamId) in state.favoriteKeys
                            val catName = categoryNameMap[channel.categoryId].orEmpty()
                            LiveChannelRow(
                                channel = channel,
                                categoryName = catName,
                                isFavorite = isFav,
                                onClick = { onPlayChannel(channel) },
                                onOpenEpg = { onOpenEpg(channel) },
                                onToggleFavorite = { onToggleFavorite(channel, catName) },
                            )
                        }
                    }
                }
            }
        }
    } else {
        // Portrait: Compact Header + Vertical Category List Picker + Full-width Channel List
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
        ) {
            Column(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Canlı TV",
                        color = TextPrimary,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = "${state.liveChannels.size} kanal",
                        color = TextMuted,
                        fontSize = 12.sp,
                    )
                }

                CategoryPickerBar(
                    selectedLabel = selectedOption.name,
                    selectedCount = selectedOption.count,
                    isFiltered = state.selectedLiveCat.isNotEmpty(),
                    totalCategoryCount = (categoryOptions.size - 3).coerceAtLeast(0),
                    onOpenCategories = { showCategorySheet = true },
                    onClearCategory = { onSelectCategory("") },
                )

                KovanSearchField(
                    value = state.liveSearch,
                    onValueChange = onSearchChange,
                    placeholder = "Kanal ara (ör. TRT, beIN, Haber, Spor...)",
                )
            }

            if (state.liveChannels.isEmpty()) {
                EmptyLiveState(hasSearch = state.liveSearch.isNotBlank())
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(state.liveChannels, key = { it.streamId }) { channel ->
                        val isFav = (ContentKind.LIVE to channel.streamId) in state.favoriteKeys
                        val catName = categoryNameMap[channel.categoryId].orEmpty()
                        LiveChannelRow(
                            channel = channel,
                            categoryName = catName,
                            isFavorite = isFav,
                            onClick = { onPlayChannel(channel) },
                            onOpenEpg = { onOpenEpg(channel) },
                            onToggleFavorite = { onToggleFavorite(channel, catName) },
                        )
                    }
                }
            }
        }
    }

    if (showCategorySheet) {
        CategoryListSheet(
            title = "Canlı TV Kategorileri",
            categories = categoryOptions,
            selectedId = state.selectedLiveCat,
            onSelect = onSelectCategory,
            onDismiss = { showCategorySheet = false },
        )
    }

    val epgChannel = state.epgSheetChannel
    if (epgChannel != null) {
        EpgDialog(
            channel = epgChannel,
            entries = state.epgEntries,
            loading = state.loadingEpg,
            isLandscape = isLandscape,
            onDismiss = onCloseEpg,
            onPlayLive = {
                onCloseEpg()
                onPlayChannel(epgChannel)
            },
            onPlayArchive = { epg ->
                onCloseEpg()
                onPlayArchive(epgChannel, epg)
            },
        )
    }
}

@Composable
private fun EmptyLiveState(hasSearch: Boolean) {
    Box(
        modifier = Modifier.fillMaxSize(),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = if (hasSearch) "Aramanızla eşleşen kanal bulunamadı." else "Bu kategoride kanal yok.",
            color = TextMuted,
            fontSize = 14.sp,
        )
    }
}

@Composable
private fun LiveChannelRow(
    channel: LiveStream,
    categoryName: String,
    isFavorite: Boolean,
    onClick: () -> Unit,
    onOpenEpg: () -> Unit,
    onToggleFavorite: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        NetworkArtwork(
            url = channel.streamIcon,
            title = channel.name,
            modifier = Modifier.size(width = 54.dp, height = 40.dp),
            corner = 7.dp,
        )
        Spacer(Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = channel.name,
                color = TextPrimary,
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(3.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
            ) {
                if (!channel.qualityBadge.isNullOrBlank()) {
                    val (bg, fg) = qualityBadgeColors(channel.qualityBadge)
                    PillBadge(text = channel.qualityBadge, bg = bg, fg = fg)
                }
                if (channel.tvArchive) {
                    PillBadge(text = "ARŞİV", bg = Color(0xFF1E3A5F), fg = AccentCyan)
                }
                if (categoryName.isNotBlank()) {
                    Text(
                        text = categoryName,
                        color = TextMuted,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        IconButton(onClick = onOpenEpg, modifier = Modifier.size(34.dp)) {
            Icon(
                Icons.Default.Schedule,
                contentDescription = "Yayın Akışı (EPG)",
                tint = TextSecondary,
                modifier = Modifier.size(19.dp),
            )
        }
        IconButton(onClick = onToggleFavorite, modifier = Modifier.size(34.dp)) {
            Icon(
                imageVector = if (isFavorite) Icons.Default.Star else Icons.Default.StarBorder,
                contentDescription = "Favori",
                tint = if (isFavorite) AccentAmber else TextMuted,
                modifier = Modifier.size(21.dp),
            )
        }
    }
}

@Composable
private fun EpgDialog(
    channel: LiveStream,
    entries: List<EpgEntry>,
    loading: Boolean,
    isLandscape: Boolean,
    onDismiss: () -> Unit,
    onPlayLive: () -> Unit,
    onPlayArchive: (EpgEntry) -> Unit,
) {
    val nowSec = System.currentTimeMillis() / 1000L
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(if (isLandscape) 0.78f else 0.94f)
                .fillMaxHeight(if (isLandscape) 0.88f else 0.78f),
            shape = RoundedCornerShape(18.dp),
            color = BgSidebar,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(16.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = channel.name,
                            color = TextPrimary,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text("Yayın Akışı (EPG)", color = TextSecondary, fontSize = 12.sp)
                    }
                    Button(
                        onClick = onPlayLive,
                        colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                    ) {
                        Icon(Icons.Default.PlayArrow, null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Canlı İzle", fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                    Spacer(Modifier.width(6.dp))
                    IconButton(onClick = onDismiss, modifier = Modifier.size(34.dp)) {
                        Icon(Icons.Default.Close, "Kapat", tint = TextSecondary)
                    }
                }

                Spacer(Modifier.height(12.dp))

                if (loading) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f),
                        contentAlignment = Alignment.Center,
                    ) {
                        CircularProgressIndicator(color = AccentCyan)
                    }
                } else if (entries.isEmpty()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "Bu kanal için şu anda EPG yayın akışı bilgisi bulunmuyor.",
                            color = TextSecondary,
                            fontSize = 13.5.sp,
                        )
                    }
                } else {
                    LazyColumn(
                        modifier = Modifier
                            .fillMaxWidth()
                            .weight(1f),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        items(entries, key = { "${it.id}_${it.startTs}" }) { epg ->
                            val isNow = epg.isNow(nowSec)
                            val isPastArchive = (epg.hasArchive || channel.tvArchive) && epg.stopTs in 1 until nowSec
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (isNow) Color(0xFF1A2A40) else BgSurface)
                                    .border(
                                        1.dp,
                                        if (isNow) AccentCyan.copy(alpha = 0.5f) else BorderSubtle,
                                        RoundedCornerShape(10.dp),
                                    )
                                    .padding(10.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Text(
                                        text = "${TextUtil.formatUnixHm(epg.startTs)} - ${TextUtil.formatUnixHm(epg.stopTs)}",
                                        color = if (isNow) AccentCyan else TextMuted,
                                        fontSize = 11.5.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                    if (isNow) {
                                        PillBadge(text = "ŞU AN", bg = Color(0xFF064E3B), fg = AccentGreen)
                                    }
                                    Spacer(Modifier.weight(1f))
                                    if (isPastArchive) {
                                        FilledTonalButton(
                                            onClick = { onPlayArchive(epg) },
                                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 2.dp),
                                            modifier = Modifier.height(30.dp),
                                        ) {
                                            Icon(Icons.Default.History, null, modifier = Modifier.size(14.dp))
                                            Spacer(Modifier.width(4.dp))
                                            Text("Arşivi İzle", fontSize = 11.sp)
                                        }
                                    }
                                }
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    text = epg.title,
                                    color = TextPrimary,
                                    fontSize = 13.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                if (epg.description.isNotBlank()) {
                                    Spacer(Modifier.height(2.dp))
                                    Text(
                                        text = epg.description,
                                        color = TextSecondary,
                                        fontSize = 11.5.sp,
                                        maxLines = 3,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                epg.progress(nowSec)?.let { prog ->
                                    Spacer(Modifier.height(6.dp))
                                    ThinProgressBar(ratio = prog, color = AccentGreen, modifier = Modifier.fillMaxWidth())
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
