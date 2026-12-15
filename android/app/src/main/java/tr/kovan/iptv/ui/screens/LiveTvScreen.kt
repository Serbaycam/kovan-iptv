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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.StarBorder
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.EpgEntry
import tr.kovan.iptv.data.model.LiveStream
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.components.CategoryChipRow
import tr.kovan.iptv.ui.components.KovanSearchField
import tr.kovan.iptv.ui.components.NetworkArtwork
import tr.kovan.iptv.ui.components.PillBadge
import tr.kovan.iptv.ui.components.ThinProgressBar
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
    val categoryNameMap = remember(state.liveCategories) {
        state.liveCategories.associate { it.categoryId to it.categoryName }
    }

    val chips = remember(state.liveCategories, state.settings.hideAdult) {
        buildList {
            add("" to "Tümü")
            add("__fav__" to "★ Favoriler")
            add("__recent__" to "Son İzlenen")
            state.liveCategories.forEach { cat ->
                if (!state.settings.hideAdult || !TextUtil.isAdultName(cat.categoryName)) {
                    add(cat.categoryId to cat.categoryName)
                }
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(BgRoot),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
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
            KovanSearchField(
                value = state.liveSearch,
                onValueChange = onSearchChange,
                placeholder = "Kanal ara (ör. TRT, beIN, Haber, Spor...)",
            )
        }

        CategoryChipRow(
            chips = chips,
            selectedId = state.selectedLiveCat,
            onSelect = onSelectCategory,
        )

        Spacer(Modifier.height(6.dp))

        if (state.liveChannels.isEmpty()) {
            Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = if (state.liveSearch.isNotBlank()) "Aramanızla eşleşen kanal bulunamadı." else "Bu kategoride kanal yok.",
                    color = TextMuted,
                    fontSize = 14.sp,
                )
            }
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

    val epgChannel = state.epgSheetChannel
    if (epgChannel != null) {
        EpgDialog(
            channel = epgChannel,
            entries = state.epgEntries,
            loading = state.loadingEpg,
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
            .padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        NetworkArtwork(
            url = channel.streamIcon,
            title = channel.name,
            modifier = Modifier.size(width = 58.dp, height = 42.dp),
            corner = 7.dp,
        )
        Spacer(Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = channel.name,
                color = TextPrimary,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(3.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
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
        IconButton(onClick = onOpenEpg, modifier = Modifier.size(36.dp)) {
            Icon(
                Icons.Default.Schedule,
                contentDescription = "Yayın Akışı (EPG)",
                tint = TextSecondary,
                modifier = Modifier.size(20.dp),
            )
        }
        IconButton(onClick = onToggleFavorite, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = if (isFavorite) Icons.Default.Star else Icons.Default.StarBorder,
                contentDescription = "Favori",
                tint = if (isFavorite) AccentAmber else TextMuted,
                modifier = Modifier.size(22.dp),
            )
        }
    }
}

@Composable
private fun EpgDialog(
    channel: LiveStream,
    entries: List<EpgEntry>,
    loading: Boolean,
    onDismiss: () -> Unit,
    onPlayLive: () -> Unit,
    onPlayArchive: (EpgEntry) -> Unit,
) {
    val nowSec = System.currentTimeMillis() / 1000L
    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = BgSidebar,
        title = {
            Column {
                Text(channel.name, color = TextPrimary, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                Text("Yayın Akışı (EPG)", color = TextSecondary, fontSize = 12.sp)
            }
        },
        text = {
            if (loading) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(140.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(color = AccentCyan)
                }
            } else if (entries.isEmpty()) {
                Text(
                    text = "Bu kanal için şu anda EPG yayın akışı bilgisi bulunmuyor.",
                    color = TextSecondary,
                    fontSize = 13.5.sp,
                )
            } else {
                LazyColumn(
                    modifier = Modifier.height(340.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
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
                            if (isPastArchive) {
                                Spacer(Modifier.height(8.dp))
                                FilledTonalButton(
                                    onClick = { onPlayArchive(epg) },
                                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                                ) {
                                    Icon(Icons.Default.History, null, modifier = Modifier.size(16.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Arşivi İzle", fontSize = 12.sp)
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onPlayLive) {
                Text("Canlı İzle", color = AccentCyan, fontWeight = FontWeight.Bold)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text("Kapat", color = TextSecondary)
            }
        },
    )
}
