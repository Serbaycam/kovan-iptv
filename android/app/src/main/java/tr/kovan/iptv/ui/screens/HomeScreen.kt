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
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.LiveTv
import androidx.compose.material.icons.filled.Movie
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Tv
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.model.SeriesItem
import tr.kovan.iptv.data.model.VodStream
import tr.kovan.iptv.data.model.WatchHistoryEntry
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.components.NetworkArtwork
import tr.kovan.iptv.ui.components.PillBadge
import tr.kovan.iptv.ui.components.PosterCard
import tr.kovan.iptv.ui.components.ThinProgressBar
import tr.kovan.iptv.ui.components.rememberIsLandscape
import tr.kovan.iptv.ui.theme.AccentAmber
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.AccentGreen
import tr.kovan.iptv.ui.theme.AccentPurple
import tr.kovan.iptv.ui.theme.AccentRed
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSurface
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary
import tr.kovan.iptv.ui.viewmodel.KovanUiState

@Composable
fun HomeScreen(
    state: KovanUiState,
    onSync: () -> Unit,
    onResumeEntry: (WatchHistoryEntry) -> Unit,
    onOpenVod: (VodStream) -> Unit,
    onOpenSeries: (SeriesItem) -> Unit,
    onNavigateTab: (Int) -> Unit,
) {
    val account = state.activeAccount
    val isLandscape = rememberIsLandscape()
    val horizontalPad = if (isLandscape) 16.dp else 14.dp

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .background(BgRoot),
        contentPadding = PaddingValues(top = if (isLandscape) 10.dp else 12.dp, bottom = 24.dp),
        verticalArrangement = Arrangement.spacedBy(if (isLandscape) 14.dp else 18.dp),
    ) {
        // Adaptive Account Overview Hero Card (compact 1-row bar in Landscape!)
        if (account != null) {
            item(key = "hero") {
                if (isLandscape) {
                    LandscapeHeroBar(
                        account = account,
                        state = state,
                        onSync = onSync,
                        onNavigateTab = onNavigateTab,
                    )
                } else {
                    PortraitHeroCard(
                        account = account,
                        state = state,
                        onSync = onSync,
                        onNavigateTab = onNavigateTab,
                    )
                }
            }
        }

        // Continue Watching Section
        if (state.continueWatching.isNotEmpty()) {
            item(key = "continue") {
                SectionHeader(
                    title = "İzlemeye Devam Et",
                    subtitle = "${state.continueWatching.size} içerik",
                    horizontalPad = horizontalPad,
                )
                Spacer(Modifier.height(8.dp))
                LazyRow(
                    contentPadding = PaddingValues(horizontal = horizontalPad),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(state.continueWatching, key = { "${it.kind}_${it.itemId}" }) { entry ->
                        ContinueWatchingCard(
                            entry = entry,
                            width = if (isLandscape) 216.dp else 196.dp,
                            onClick = { onResumeEntry(entry) },
                        )
                    }
                }
            }
        }

        // Recent Live Channels Section
        if (state.recentLive.isNotEmpty()) {
            item(key = "recent_live") {
                SectionHeader(
                    title = "Son İzlenen Kanallar",
                    subtitle = "Hızlı geçiş",
                    horizontalPad = horizontalPad,
                )
                Spacer(Modifier.height(8.dp))
                LazyRow(
                    contentPadding = PaddingValues(horizontal = horizontalPad),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(state.recentLive, key = { "live_${it.itemId}" }) { entry ->
                        Column(
                            modifier = Modifier
                                .width(if (isLandscape) 132.dp else 116.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(BgSurface)
                                .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
                                .clickable { onResumeEntry(entry) }
                                .padding(8.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            NetworkArtwork(
                                url = entry.posterUrl,
                                title = entry.title,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(58.dp),
                                corner = 8.dp,
                            )
                            Spacer(Modifier.height(6.dp))
                            Text(
                                text = entry.title,
                                color = TextPrimary,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.SemiBold,
                                minLines = 2,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                                lineHeight = 14.sp,
                            )
                        }
                    }
                }
            }
        }

        // Recently Added Movies Section
        if (state.homeRecentMovies.isNotEmpty()) {
            item(key = "recent_movies") {
                SectionHeader(
                    title = "Son Eklenen Filmler",
                    actionLabel = "Tümü →",
                    onAction = { onNavigateTab(2) },
                    horizontalPad = horizontalPad,
                )
                Spacer(Modifier.height(8.dp))
                LazyRow(
                    contentPadding = PaddingValues(horizontal = horizontalPad),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(state.homeRecentMovies, key = { it.streamId }) { vod ->
                        PosterCard(
                            title = vod.name,
                            posterUrl = vod.streamIcon,
                            qualityBadge = vod.qualityBadge,
                            rating = vod.rating,
                            year = vod.year,
                            onClick = { onOpenVod(vod) },
                            modifier = Modifier.width(if (isLandscape) 122.dp else 126.dp),
                        )
                    }
                }
            }
        }

        // Recently Updated Series Section
        if (state.homeRecentSeries.isNotEmpty()) {
            item(key = "recent_series") {
                SectionHeader(
                    title = "Son Güncellenen Diziler",
                    actionLabel = "Tümü →",
                    onAction = { onNavigateTab(3) },
                    horizontalPad = horizontalPad,
                )
                Spacer(Modifier.height(8.dp))
                LazyRow(
                    contentPadding = PaddingValues(horizontal = horizontalPad),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(state.homeRecentSeries, key = { it.seriesId }) { series ->
                        PosterCard(
                            title = series.name,
                            posterUrl = series.cover,
                            qualityBadge = TextUtil.detectQualityBadge(series.name),
                            rating = series.rating,
                            year = TextUtil.extractYear(series.releaseDate) ?: TextUtil.extractYear(series.name),
                            onClick = { onOpenSeries(series) },
                            modifier = Modifier.width(if (isLandscape) 122.dp else 126.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun LandscapeHeroBar(
    account: Account,
    state: KovanUiState,
    onSync: () -> Unit,
    onNavigateTab: (Int) -> Unit,
) {
    Column(
        modifier = Modifier
            .padding(horizontal = 16.dp)
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(Brush.linearGradient(listOf(Color(0xFF152033), Color(0xFF1A263C))))
            .border(1.dp, BorderSubtle, RoundedCornerShape(14.dp))
            .padding(horizontal = 14.dp, vertical = 10.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = account.name,
                        color = TextPrimary,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val isActive = account.status.equals("Active", ignoreCase = true)
                    PillBadge(
                        text = if (isActive) "AKTİF" else account.status.uppercase(),
                        bg = if (isActive) Color(0xFF064E3B) else Color(0xFF7F1D1D),
                        fg = if (isActive) AccentGreen else AccentRed,
                    )
                }
                val expText = account.expDate?.let { "Bitiş: ${TextUtil.formatUnixDate(it)}" } ?: "Süresiz"
                Text(
                    text = "$expText  •  Bağlantı: ${account.activeCons}/${account.maxConnections}",
                    color = TextSecondary,
                    fontSize = 11.5.sp,
                    maxLines = 1,
                )
            }

            CompactStatChip(Icons.Default.LiveTv, state.counts.live, AccentCyan) { onNavigateTab(1) }
            CompactStatChip(Icons.Default.Movie, state.counts.vod, AccentAmber) { onNavigateTab(2) }
            CompactStatChip(Icons.Default.Tv, state.counts.series, AccentPurple) { onNavigateTab(3) }

            FilledTonalButton(
                onClick = onSync,
                enabled = !state.isSyncing,
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = Color(0x2838BDF8),
                    contentColor = AccentCyan,
                ),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                modifier = Modifier.height(36.dp),
            ) {
                if (state.isSyncing) {
                    CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp, color = AccentCyan)
                } else {
                    Icon(Icons.Default.Refresh, "Güncelle", modifier = Modifier.size(16.dp))
                }
                Spacer(Modifier.width(5.dp))
                Text(if (state.isSyncing) "Yükleniyor" else "Güncelle", fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
            }
        }

        if (state.isSyncing) {
            Spacer(Modifier.height(8.dp))
            LinearProgressIndicator(
                progress = { state.syncFraction.coerceIn(0f, 1f) },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(5.dp)
                    .clip(RoundedCornerShape(3.dp)),
                color = AccentCyan,
                trackColor = BgSurface,
            )
            Spacer(Modifier.height(3.dp))
            Text(
                text = state.syncMessage.ifBlank { "Katalog senkronize ediliyor..." },
                color = TextSecondary,
                fontSize = 11.sp,
            )
        }
    }
}

@Composable
private fun CompactStatChip(
    icon: ImageVector,
    count: Int,
    tint: Color,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(10.dp))
            .background(BgRoot.copy(alpha = 0.65f))
            .border(1.dp, BorderSubtle.copy(alpha = 0.7f), RoundedCornerShape(10.dp))
            .clickable(onClick = onClick)
            .padding(horizontal = 9.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Icon(icon, null, tint = tint, modifier = Modifier.size(16.dp))
        Text(
            text = "%,d".format(count),
            color = TextPrimary,
            fontSize = 12.sp,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun PortraitHeroCard(
    account: Account,
    state: KovanUiState,
    onSync: () -> Unit,
    onNavigateTab: (Int) -> Unit,
) {
    Column(
        modifier = Modifier
            .padding(horizontal = 14.dp)
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(Brush.linearGradient(listOf(Color(0xFF152033), Color(0xFF1A263C))))
            .border(1.dp, BorderSubtle, RoundedCornerShape(16.dp))
            .padding(16.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "KOVAN IPTV",
                        color = AccentCyan,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.ExtraBold,
                        letterSpacing = 1.2.sp,
                    )
                    val isActive = account.status.equals("Active", ignoreCase = true)
                    PillBadge(
                        text = if (isActive) "AKTİF" else account.status.uppercase(),
                        bg = if (isActive) Color(0xFF064E3B) else Color(0xFF7F1D1D),
                        fg = if (isActive) AccentGreen else AccentRed,
                    )
                }
                Spacer(Modifier.height(4.dp))
                Text(
                    text = account.name,
                    color = TextPrimary,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                val expText = account.expDate?.let { "Bitiş: ${TextUtil.formatUnixDate(it)}" } ?: "Süresiz"
                val connText = "Bağlantı: ${account.activeCons}/${account.maxConnections}"
                Text(
                    text = "$expText  •  $connText",
                    color = TextSecondary,
                    fontSize = 12.sp,
                )
            }

            FilledTonalButton(
                onClick = onSync,
                enabled = !state.isSyncing,
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = Color(0x2838BDF8),
                    contentColor = AccentCyan,
                ),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
            ) {
                if (state.isSyncing) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 2.dp,
                        color = AccentCyan,
                    )
                } else {
                    Icon(Icons.Default.Refresh, contentDescription = "Güncelle", modifier = Modifier.size(18.dp))
                }
                Spacer(Modifier.width(6.dp))
                Text(if (state.isSyncing) "Yükleniyor" else "Güncelle", fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            }
        }

        if (state.isSyncing) {
            Spacer(Modifier.height(12.dp))
            LinearProgressIndicator(
                progress = { state.syncFraction.coerceIn(0f, 1f) },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(6.dp)
                    .clip(RoundedCornerShape(4.dp)),
                color = AccentCyan,
                trackColor = BgSurface,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = state.syncMessage.ifBlank { "Katalog senkronize ediliyor..." },
                color = TextSecondary,
                fontSize = 11.5.sp,
            )
        }

        Spacer(Modifier.height(14.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            StatTile(
                icon = Icons.Default.LiveTv,
                label = "Canlı TV",
                count = state.counts.live,
                tint = AccentCyan,
                modifier = Modifier.weight(1f),
                onClick = { onNavigateTab(1) },
            )
            StatTile(
                icon = Icons.Default.Movie,
                label = "Filmler",
                count = state.counts.vod,
                tint = AccentAmber,
                modifier = Modifier.weight(1f),
                onClick = { onNavigateTab(2) },
            )
            StatTile(
                icon = Icons.Default.Tv,
                label = "Diziler",
                count = state.counts.series,
                tint = AccentPurple,
                modifier = Modifier.weight(1f),
                onClick = { onNavigateTab(3) },
            )
        }
    }
}

@Composable
private fun StatTile(
    icon: ImageVector,
    label: String,
    count: Int,
    tint: Color,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(BgRoot.copy(alpha = 0.65f))
            .border(1.dp, BorderSubtle.copy(alpha = 0.7f), RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 10.dp, horizontal = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(20.dp))
        Spacer(Modifier.height(4.dp))
        Text(
            text = "%,d".format(count),
            color = TextPrimary,
            fontSize = 15.sp,
            fontWeight = FontWeight.Bold,
        )
        Text(text = label, color = TextSecondary, fontSize = 11.sp)
    }
}

@Composable
private fun SectionHeader(
    title: String,
    subtitle: String? = null,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    horizontalPad: androidx.compose.ui.unit.Dp = 14.dp,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = horizontalPad),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            color = TextPrimary,
            fontSize = 16.sp,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.weight(1f),
        )
        if (!subtitle.isNullOrBlank()) {
            Text(text = subtitle, color = TextMuted, fontSize = 12.sp)
        }
        if (!actionLabel.isNullOrBlank() && onAction != null) {
            Text(
                text = actionLabel,
                color = AccentCyan,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier
                    .clip(RoundedCornerShape(6.dp))
                    .clickable(onClick = onAction)
                    .padding(horizontal = 6.dp, vertical = 3.dp),
            )
        }
    }
}

@Composable
private fun ContinueWatchingCard(
    entry: WatchHistoryEntry,
    width: androidx.compose.ui.unit.Dp,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(width)
            .clip(RoundedCornerShape(12.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(8.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f),
        ) {
            NetworkArtwork(
                url = entry.posterUrl,
                title = entry.title,
                modifier = Modifier.fillMaxSize(),
                corner = 8.dp,
            )
            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(34.dp)
                    .clip(RoundedCornerShape(17.dp))
                    .background(Color(0xBB0B0E14)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(Icons.Default.PlayArrow, contentDescription = "Devam et", tint = AccentCyan)
            }
            val pct = (entry.progressRatio * 100f).toInt()
            PillBadge(
                text = "%$pct",
                bg = Color(0xDC0F172A),
                fg = AccentCyan,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(5.dp),
            )
        }
        Spacer(Modifier.height(7.dp))
        Text(
            text = entry.title,
            color = TextPrimary,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        val sub = buildString {
            if (entry.subtitle.isNotBlank()) append(entry.subtitle)
            if (entry.remainingMins > 0) {
                if (isNotEmpty()) append(" • ")
                append("${entry.remainingMins} dk kaldı")
            }
        }
        Text(
            text = sub.ifBlank { " " },
            color = TextMuted,
            fontSize = 11.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Spacer(Modifier.height(6.dp))
        ThinProgressBar(
            ratio = entry.progressRatio,
            color = AccentCyan,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
