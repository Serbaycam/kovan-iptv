package tr.kovan.iptv.ui.screens

import android.content.Intent
import android.net.Uri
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
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Sort
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Replay
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.StarBorder
import androidx.compose.material.icons.filled.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.Episode
import tr.kovan.iptv.data.model.SeriesDetails
import tr.kovan.iptv.data.model.SeriesItem
import tr.kovan.iptv.data.model.SortOrder
import tr.kovan.iptv.data.model.VodDetails
import tr.kovan.iptv.data.model.VodStream
import tr.kovan.iptv.data.model.WatchHistoryEntry
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.components.CategoryChipRow
import tr.kovan.iptv.ui.components.KovanSearchField
import tr.kovan.iptv.ui.components.NetworkArtwork
import tr.kovan.iptv.ui.components.PillBadge
import tr.kovan.iptv.ui.components.PosterCard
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
import tr.kovan.iptv.ui.viewmodel.KovanUiState

@Composable
fun MoviesScreen(
    state: KovanUiState,
    onSearchChange: (String) -> Unit,
    onSelectCategory: (String) -> Unit,
    onSelectSort: (SortOrder) -> Unit,
    onOpenVod: (VodStream) -> Unit,
) {
    val chips = remember(state.vodCategories, state.settings.hideAdult) {
        buildList {
            add("" to "Tümü")
            add("__fav__" to "★ Favoriler")
            state.vodCategories.forEach { cat ->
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
        CatalogHeaderBar(
            title = "Filmler",
            countLabel = "${state.vodList.size} sonuç",
            searchValue = state.vodSearch,
            searchPlaceholder = "Film ara (ör. Aksiyon, 2024, Türkçe Dublaj...)",
            currentSort = state.vodSort,
            onSearchChange = onSearchChange,
            onSelectSort = onSelectSort,
        )

        CategoryChipRow(
            chips = chips,
            selectedId = state.selectedVodCat,
            onSelect = onSelectCategory,
        )

        Spacer(Modifier.height(6.dp))

        if (state.vodList.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Film bulunamadı.", color = TextMuted, fontSize = 14.sp)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Fixed(3),
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(state.vodList, key = { it.streamId }) { vod ->
                    PosterCard(
                        title = vod.name,
                        posterUrl = vod.streamIcon,
                        qualityBadge = vod.qualityBadge,
                        rating = vod.rating,
                        year = vod.year,
                        onClick = { onOpenVod(vod) },
                    )
                }
            }
        }
    }
}

@Composable
fun SeriesScreen(
    state: KovanUiState,
    onSearchChange: (String) -> Unit,
    onSelectCategory: (String) -> Unit,
    onSelectSort: (SortOrder) -> Unit,
    onOpenSeries: (SeriesItem) -> Unit,
) {
    val chips = remember(state.seriesCategories, state.settings.hideAdult) {
        buildList {
            add("" to "Tümü")
            add("__fav__" to "★ Favoriler")
            state.seriesCategories.forEach { cat ->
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
        CatalogHeaderBar(
            title = "Diziler",
            countLabel = "${state.seriesList.size} sonuç",
            searchValue = state.seriesSearch,
            searchPlaceholder = "Dizi ara...",
            currentSort = state.seriesSort,
            onSearchChange = onSearchChange,
            onSelectSort = onSelectSort,
        )

        CategoryChipRow(
            chips = chips,
            selectedId = state.selectedSeriesCat,
            onSelect = onSelectCategory,
        )

        Spacer(Modifier.height(6.dp))

        if (state.seriesList.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Dizi bulunamadı.", color = TextMuted, fontSize = 14.sp)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Fixed(3),
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(state.seriesList, key = { it.seriesId }) { series ->
                    PosterCard(
                        title = series.name,
                        posterUrl = series.cover,
                        qualityBadge = TextUtil.detectQualityBadge(series.name),
                        rating = series.rating,
                        year = TextUtil.extractYear(series.releaseDate) ?: TextUtil.extractYear(series.name),
                        onClick = { onOpenSeries(series) },
                    )
                }
            }
        }
    }
}

@Composable
private fun CatalogHeaderBar(
    title: String,
    countLabel: String,
    searchValue: String,
    searchPlaceholder: String,
    currentSort: SortOrder,
    onSearchChange: (String) -> Unit,
    onSelectSort: (SortOrder) -> Unit,
) {
    var sortExpanded by remember { mutableStateOf(false) }

    Column(
        modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = title,
                color = TextPrimary,
                fontSize = 20.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.weight(1f),
            )
            Text(text = countLabel, color = TextMuted, fontSize = 12.sp)
            Spacer(Modifier.width(8.dp))
            Box {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(BgSurface)
                        .border(1.dp, BorderSubtle, RoundedCornerShape(8.dp))
                        .clickable { sortExpanded = true }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.AutoMirrored.Filled.Sort, null, tint = AccentCyan, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text(currentSort.labelTr, color = TextPrimary, fontSize = 11.5.sp)
                }
                DropdownMenu(
                    expanded = sortExpanded,
                    onDismissRequest = { sortExpanded = false },
                    modifier = Modifier.background(BgSidebar),
                ) {
                    SortOrder.entries.forEach { order ->
                        DropdownMenuItem(
                            text = {
                                Text(
                                    text = order.labelTr,
                                    color = if (order == currentSort) AccentCyan else TextPrimary,
                                    fontWeight = if (order == currentSort) FontWeight.Bold else FontWeight.Normal,
                                )
                            },
                            onClick = {
                                sortExpanded = false
                                onSelectSort(order)
                            },
                        )
                    }
                }
            }
        }
        KovanSearchField(
            value = searchValue,
            onValueChange = onSearchChange,
            placeholder = searchPlaceholder,
        )
    }
}

@Composable
fun VodDetailDialog(
    vod: VodStream,
    details: VodDetails?,
    history: WatchHistoryEntry?,
    loading: Boolean,
    isFavorite: Boolean,
    autoResume: Boolean,
    onDismiss: () -> Unit,
    onToggleFavorite: () -> Unit,
    onPlay: (Double) -> Unit,
) {
    val context = LocalContext.current
    val backdrop = details?.backdropUrl?.ifBlank { details.posterUrl.ifBlank { vod.streamIcon } } ?: vod.streamIcon
    val rating = details?.rating?.ifBlank { vod.rating } ?: vod.rating
    val year = TextUtil.extractYear(details?.releaseDate.orEmpty()) ?: vod.year
    val hasResume = history != null && !history.completed && history.positionSecs > 15.0

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxSize()
                .padding(10.dp),
            shape = RoundedCornerShape(18.dp),
            color = BgSidebar,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(16f / 9f),
                ) {
                    NetworkArtwork(
                        url = backdrop,
                        title = vod.name,
                        modifier = Modifier.fillMaxSize(),
                        corner = 0.dp,
                    )
                    IconButton(
                        onClick = onDismiss,
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(10.dp)
                            .clip(RoundedCornerShape(20.dp))
                            .background(Color(0xAA0B0E14)),
                    ) {
                        Icon(Icons.Default.Close, "Kapat", tint = TextPrimary)
                    }
                    IconButton(
                        onClick = onToggleFavorite,
                        modifier = Modifier
                            .align(Alignment.TopStart)
                            .padding(10.dp)
                            .clip(RoundedCornerShape(20.dp))
                            .background(Color(0xAA0B0E14)),
                    ) {
                        Icon(
                            if (isFavorite) Icons.Default.Star else Icons.Default.StarBorder,
                            "Favori",
                            tint = if (isFavorite) AccentAmber else TextPrimary,
                        )
                    }
                }

                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = details?.name?.ifBlank { vod.name } ?: vod.name,
                        color = TextPrimary,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                    )

                    Row(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (rating.isNotBlank() && rating != "0" && rating != "0.0") {
                            PillBadge("★ $rating", Color(0xFF78350F), AccentAmber)
                        }
                        if (!year.isNullOrBlank()) {
                            PillBadge(year, BgSurface, TextSecondary)
                        }
                        if (!details?.duration.isNullOrBlank()) {
                            PillBadge(details!!.duration, BgSurface, TextSecondary)
                        }
                        if (!vod.qualityBadge.isNullOrBlank()) {
                            PillBadge(vod.qualityBadge, Color(0xFF0C4A6E), AccentCyan)
                        }
                    }

                    if (hasResume) {
                        val resumeEntry = history!!
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgSurface)
                                .padding(10.dp),
                        ) {
                            Text(
                                text = "Kaldığınız yer: ${TextUtil.formatDuration(resumeEntry.positionSecs)} (${(resumeEntry.progressRatio * 100).toInt()}%)",
                                color = AccentCyan,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            Spacer(Modifier.height(6.dp))
                            ThinProgressBar(ratio = resumeEntry.progressRatio, modifier = Modifier.fillMaxWidth())
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Button(
                            onClick = {
                                val start = if (hasResume && autoResume) history!!.positionSecs else 0.0
                                onPlay(start)
                            },
                            colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                            modifier = Modifier
                                .weight(1f)
                                .height(46.dp),
                        ) {
                            Icon(Icons.Default.PlayArrow, null)
                            Spacer(Modifier.width(6.dp))
                            Text(
                                text = if (hasResume && autoResume) "Devam Et" else "Filmi İzle",
                                fontWeight = FontWeight.Bold,
                            )
                        }

                        if (hasResume) {
                            OutlinedButton(
                                onClick = { onPlay(0.0) },
                                modifier = Modifier.height(46.dp),
                            ) {
                                Icon(Icons.Default.Replay, null, tint = TextPrimary, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(4.dp))
                                Text("Baştan", color = TextPrimary)
                            }
                        }
                    }

                    val trailer = details?.youtubeTrailer?.trim().orEmpty()
                    if (trailer.isNotEmpty()) {
                        OutlinedButton(
                            onClick = {
                                val url = if (trailer.startsWith("http")) trailer else "https://www.youtube.com/watch?v=$trailer"
                                runCatching {
                                    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Default.VideoLibrary, null, tint = AccentAmber, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text("YouTube Fragmanı İzle", color = TextPrimary)
                        }
                    }

                    if (loading) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp, color = AccentCyan)
                            Text("Film bilgileri yükleniyor...", color = TextSecondary, fontSize = 12.5.sp)
                        }
                    }

                    details?.let { d ->
                        if (d.plot.isNotBlank()) {
                            Text(d.plot, color = TextSecondary, fontSize = 13.5.sp, lineHeight = 20.sp)
                        }
                        if (d.genre.isNotBlank()) {
                            MetaRow("Tür", d.genre)
                        }
                        if (d.director.isNotBlank()) {
                            MetaRow("Yönetmen", d.director)
                        }
                        if (d.cast.isNotBlank()) {
                            MetaRow("Oyuncular", d.cast)
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun SeriesDetailDialog(
    series: SeriesItem,
    details: SeriesDetails?,
    episodeProgress: Map<Long, WatchHistoryEntry>,
    loading: Boolean,
    isFavorite: Boolean,
    autoResume: Boolean,
    onDismiss: () -> Unit,
    onToggleFavorite: () -> Unit,
    onPlayEpisode: (Episode, Double) -> Unit,
) {
    val context = LocalContext.current
    val seasons = remember(details) { details?.episodesBySeason?.keys?.sorted().orEmpty() }
    var selectedSeason by remember(seasons) { mutableIntStateOf(seasons.firstOrNull() ?: 1) }
    val episodes = details?.episodesBySeason?.get(selectedSeason).orEmpty()

    val backdrop = details?.backdropUrl?.ifBlank { details.cover.ifBlank { series.cover } }
        ?: series.backdropUrl.ifBlank { series.cover }
    val plot = details?.plot?.ifBlank { series.plot } ?: series.plot
    val genre = details?.genre?.ifBlank { series.genre } ?: series.genre
    val rating = details?.rating?.ifBlank { series.rating } ?: series.rating
    val trailer = details?.youtubeTrailer?.ifBlank { series.youtubeTrailer } ?: series.youtubeTrailer

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxSize()
                .padding(10.dp),
            shape = RoundedCornerShape(18.dp),
            color = BgSidebar,
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = 20.dp),
            ) {
                item(key = "header") {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(16f / 9f),
                    ) {
                        NetworkArtwork(
                            url = backdrop,
                            title = series.name,
                            modifier = Modifier.fillMaxSize(),
                            corner = 0.dp,
                        )
                        IconButton(
                            onClick = onDismiss,
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .padding(10.dp)
                                .clip(RoundedCornerShape(20.dp))
                                .background(Color(0xAA0B0E14)),
                        ) {
                            Icon(Icons.Default.Close, "Kapat", tint = TextPrimary)
                        }
                        IconButton(
                            onClick = onToggleFavorite,
                            modifier = Modifier
                                .align(Alignment.TopStart)
                                .padding(10.dp)
                                .clip(RoundedCornerShape(20.dp))
                                .background(Color(0xAA0B0E14)),
                        ) {
                            Icon(
                                if (isFavorite) Icons.Default.Star else Icons.Default.StarBorder,
                                "Favori",
                                tint = if (isFavorite) AccentAmber else TextPrimary,
                            )
                        }
                    }

                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = series.name,
                            color = TextPrimary,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (rating.isNotBlank() && rating != "0" && rating != "0.0") {
                                PillBadge("★ $rating", Color(0xFF78350F), AccentAmber)
                            }
                            TextUtil.extractYear(series.releaseDate)?.let {
                                PillBadge(it, BgSurface, TextSecondary)
                            }
                            if (seasons.isNotEmpty()) {
                                PillBadge("${seasons.size} Sezon", Color(0xFF0C4A6E), AccentCyan)
                            }
                        }
                        if (plot.isNotBlank()) {
                            Text(plot, color = TextSecondary, fontSize = 13.sp, lineHeight = 19.sp, maxLines = 4, overflow = TextOverflow.Ellipsis)
                        }
                        if (genre.isNotBlank()) {
                            MetaRow("Tür", genre)
                        }
                        if (trailer.isNotBlank()) {
                            OutlinedButton(
                                onClick = {
                                    val url = if (trailer.startsWith("http")) trailer else "https://www.youtube.com/watch?v=$trailer"
                                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                                },
                            ) {
                                Icon(Icons.Default.VideoLibrary, null, tint = AccentAmber, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text("Fragman", color = TextPrimary, fontSize = 12.5.sp)
                            }
                        }
                    }
                }

                if (loading) {
                    item(key = "loading") {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(16.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.Center,
                        ) {
                            CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp, color = AccentCyan)
                            Spacer(Modifier.width(10.dp))
                            Text("Sezon ve bölümler yükleniyor...", color = TextSecondary, fontSize = 13.sp)
                        }
                    }
                } else if (seasons.isEmpty()) {
                    item(key = "empty") {
                        Text(
                            text = "Bu dizi için bölüm listesi alınamadı.",
                            color = TextMuted,
                            fontSize = 13.5.sp,
                            modifier = Modifier.padding(16.dp),
                        )
                    }
                } else {
                    item(key = "seasons") {
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            items(seasons, key = { it }) { seasonNum ->
                                val selected = seasonNum == selectedSeason
                                FilterChip(
                                    selected = selected,
                                    onClick = { selectedSeason = seasonNum },
                                    label = {
                                        Text(
                                            text = "Sezon $seasonNum",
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
                        Spacer(Modifier.height(10.dp))
                    }

                    items(episodes, key = { it.id }) { ep ->
                        val hist = episodeProgress[ep.id]
                        val canResume = hist != null && !hist.completed && hist.positionSecs > 15.0
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 5.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(BgSurface)
                                .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
                                .clickable {
                                    val start = if (canResume && autoResume) hist!!.positionSecs else 0.0
                                    onPlayEpisode(ep, start)
                                }
                                .padding(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Box(modifier = Modifier.size(width = 88.dp, height = 56.dp)) {
                                NetworkArtwork(
                                    url = ep.movieImage.ifBlank { series.cover },
                                    title = "B${ep.episodeNum}",
                                    modifier = Modifier.fillMaxSize(),
                                    corner = 7.dp,
                                )
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.Center)
                                        .size(28.dp)
                                        .clip(RoundedCornerShape(14.dp))
                                        .background(Color(0xBA0B0E14)),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(Icons.Default.PlayArrow, null, tint = AccentCyan, modifier = Modifier.size(18.dp))
                                }
                            }
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        text = "Bölüm ${ep.episodeNum}",
                                        color = AccentCyan,
                                        fontSize = 11.5.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                    if (ep.durationStr.isNotBlank()) {
                                        Text(ep.durationStr, color = TextMuted, fontSize = 11.sp)
                                    }
                                    if (hist?.completed == true) {
                                        PillBadge("✓ İZLENDİ", Color(0xFF064E3B), AccentGreen)
                                    }
                                }
                                Text(
                                    text = ep.title,
                                    color = TextPrimary,
                                    fontSize = 13.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                if (canResume) {
                                    Spacer(Modifier.height(5.dp))
                                    ThinProgressBar(ratio = hist!!.progressRatio, modifier = Modifier.fillMaxWidth())
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun MetaRow(label: String, value: String) {
    Row(modifier = Modifier.fillMaxWidth()) {
        Text(
            text = "$label: ",
            color = TextPrimary,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.SemiBold,
        )
        Text(
            text = value,
            color = TextSecondary,
            fontSize = 12.5.sp,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
