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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.MenuOpen
import androidx.compose.material.icons.automirrored.filled.Sort
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Menu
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
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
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
import tr.kovan.iptv.ui.components.CategoryListPanel
import tr.kovan.iptv.ui.components.CategoryListSheet
import tr.kovan.iptv.ui.components.CategoryOption
import tr.kovan.iptv.ui.components.CategoryPickerBar
import tr.kovan.iptv.ui.components.KovanSearchField
import tr.kovan.iptv.ui.components.NetworkArtwork
import tr.kovan.iptv.ui.components.PillBadge
import tr.kovan.iptv.ui.components.PosterCard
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
import tr.kovan.iptv.ui.viewmodel.KovanUiState

@Composable
fun MoviesScreen(
    state: KovanUiState,
    onSearchChange: (String) -> Unit,
    onSelectCategory: (String) -> Unit,
    onSelectSort: (SortOrder) -> Unit,
    onOpenVod: (VodStream) -> Unit,
) {
    val isLandscape = rememberIsLandscape()
    var showCategorySheet by remember { mutableStateOf(false) }
    var showLandscapeSidebar by rememberSaveable { mutableStateOf(true) }

    val vodFavCount = remember(state.favorites) {
        state.favorites.count { it.kind == ContentKind.VOD }
    }
    val visibleTotal = remember(state.vodCategoryCounts, state.counts.vod) {
        state.vodCategoryCounts.values.sum().takeIf { it > 0 } ?: state.counts.vod
    }

    val categoryOptions = remember(
        state.vodCategories,
        state.vodCategoryCounts,
        state.settings.hideAdult,
        visibleTotal,
        vodFavCount,
    ) {
        buildList {
            add(CategoryOption("", "Tüm Filmler", visibleTotal, isSpecial = true))
            add(CategoryOption("__fav__", "Favori Filmler", vodFavCount, isSpecial = true))
            state.vodCategories.forEach { cat ->
                if (!state.settings.hideAdult || !TextUtil.isAdultName(cat.categoryName)) {
                    add(
                        CategoryOption(
                            id = cat.categoryId,
                            name = cat.categoryName,
                            count = state.vodCategoryCounts[cat.categoryId],
                        ),
                    )
                }
            }
        }
    }

    val selectedOption = remember(categoryOptions, state.selectedVodCat) {
        categoryOptions.firstOrNull { it.id == state.selectedVodCat }
            ?: CategoryOption("", "Tüm Filmler", visibleTotal, isSpecial = true)
    }

    CatalogBrowserScaffold(
        isLandscape = isLandscape,
        screenTitle = "Filmler",
        sheetTitle = "Film Kategorileri",
        resultCountLabel = "${state.vodList.size} film",
        searchValue = state.vodSearch,
        searchPlaceholder = if (isLandscape) "Film ara..." else "Film ara (ör. Aksiyon, 2024, Türkçe Dublaj...)",
        currentSort = state.vodSort,
        categoryOptions = categoryOptions,
        selectedCategoryId = state.selectedVodCat,
        selectedCategoryOption = selectedOption,
        showLandscapeSidebar = showLandscapeSidebar,
        onToggleLandscapeSidebar = { showLandscapeSidebar = !showLandscapeSidebar },
        showCategorySheet = showCategorySheet,
        onShowCategorySheet = { showCategorySheet = it },
        onSearchChange = onSearchChange,
        onSelectCategory = onSelectCategory,
        onSelectSort = onSelectSort,
    ) {
        if (state.vodList.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Film bulunamadı.", color = TextMuted, fontSize = 14.sp)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Adaptive(minSize = if (isLandscape) 114.dp else 108.dp),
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
    val isLandscape = rememberIsLandscape()
    var showCategorySheet by remember { mutableStateOf(false) }
    var showLandscapeSidebar by rememberSaveable { mutableStateOf(true) }

    val seriesFavCount = remember(state.favorites) {
        state.favorites.count { it.kind == ContentKind.SERIES }
    }
    val visibleTotal = remember(state.seriesCategoryCounts, state.counts.series) {
        state.seriesCategoryCounts.values.sum().takeIf { it > 0 } ?: state.counts.series
    }

    val categoryOptions = remember(
        state.seriesCategories,
        state.seriesCategoryCounts,
        state.settings.hideAdult,
        visibleTotal,
        seriesFavCount,
    ) {
        buildList {
            add(CategoryOption("", "Tüm Diziler", visibleTotal, isSpecial = true))
            add(CategoryOption("__fav__", "Favori Diziler", seriesFavCount, isSpecial = true))
            state.seriesCategories.forEach { cat ->
                if (!state.settings.hideAdult || !TextUtil.isAdultName(cat.categoryName)) {
                    add(
                        CategoryOption(
                            id = cat.categoryId,
                            name = cat.categoryName,
                            count = state.seriesCategoryCounts[cat.categoryId],
                        ),
                    )
                }
            }
        }
    }

    val selectedOption = remember(categoryOptions, state.selectedSeriesCat) {
        categoryOptions.firstOrNull { it.id == state.selectedSeriesCat }
            ?: CategoryOption("", "Tüm Diziler", visibleTotal, isSpecial = true)
    }

    CatalogBrowserScaffold(
        isLandscape = isLandscape,
        screenTitle = "Diziler",
        sheetTitle = "Dizi Kategorileri",
        resultCountLabel = "${state.seriesList.size} dizi",
        searchValue = state.seriesSearch,
        searchPlaceholder = "Dizi ara...",
        currentSort = state.seriesSort,
        categoryOptions = categoryOptions,
        selectedCategoryId = state.selectedSeriesCat,
        selectedCategoryOption = selectedOption,
        showLandscapeSidebar = showLandscapeSidebar,
        onToggleLandscapeSidebar = { showLandscapeSidebar = !showLandscapeSidebar },
        showCategorySheet = showCategorySheet,
        onShowCategorySheet = { showCategorySheet = it },
        onSearchChange = onSearchChange,
        onSelectCategory = onSelectCategory,
        onSelectSort = onSelectSort,
    ) {
        if (state.seriesList.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Dizi bulunamadı.", color = TextMuted, fontSize = 14.sp)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Adaptive(minSize = if (isLandscape) 114.dp else 108.dp),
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
private fun CatalogBrowserScaffold(
    isLandscape: Boolean,
    screenTitle: String,
    sheetTitle: String,
    resultCountLabel: String,
    searchValue: String,
    searchPlaceholder: String,
    currentSort: SortOrder,
    categoryOptions: List<CategoryOption>,
    selectedCategoryId: String,
    selectedCategoryOption: CategoryOption,
    showLandscapeSidebar: Boolean,
    onToggleLandscapeSidebar: () -> Unit,
    showCategorySheet: Boolean,
    onShowCategorySheet: (Boolean) -> Unit,
    onSearchChange: (String) -> Unit,
    onSelectCategory: (String) -> Unit,
    onSelectSort: (SortOrder) -> Unit,
    content: @Composable () -> Unit,
) {
    if (isLandscape) {
        Row(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
        ) {
            if (showLandscapeSidebar) {
                CategoryListPanel(
                    title = "Kategoriler",
                    categories = categoryOptions,
                    selectedId = selectedCategoryId,
                    onSelect = onSelectCategory,
                    modifier = Modifier
                        .width(226.dp)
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
                        onClick = onToggleLandscapeSidebar,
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

                    Column(modifier = Modifier.weight(0.85f)) {
                        Text(
                            text = selectedCategoryOption.name,
                            color = TextPrimary,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(resultCountLabel, color = TextMuted, fontSize = 11.sp)
                    }

                    KovanSearchField(
                        value = searchValue,
                        onValueChange = onSearchChange,
                        placeholder = searchPlaceholder,
                        height = 38.dp,
                        modifier = Modifier.weight(1f),
                    )

                    SortDropdownButton(
                        currentSort = currentSort,
                        compact = true,
                        onSelectSort = onSelectSort,
                    )
                }

                Box(modifier = Modifier.weight(1f)) {
                    content()
                }
            }
        }
    } else {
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
                        text = screenTitle,
                        color = TextPrimary,
                        fontSize = 20.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.weight(1f),
                    )
                    Text(text = resultCountLabel, color = TextMuted, fontSize = 12.sp)
                    Spacer(Modifier.width(8.dp))
                    SortDropdownButton(
                        currentSort = currentSort,
                        compact = false,
                        onSelectSort = onSelectSort,
                    )
                }

                CategoryPickerBar(
                    selectedLabel = selectedCategoryOption.name,
                    selectedCount = selectedCategoryOption.count,
                    isFiltered = selectedCategoryId.isNotEmpty(),
                    totalCategoryCount = (categoryOptions.size - 2).coerceAtLeast(0),
                    onOpenCategories = { onShowCategorySheet(true) },
                    onClearCategory = { onSelectCategory("") },
                )

                KovanSearchField(
                    value = searchValue,
                    onValueChange = onSearchChange,
                    placeholder = searchPlaceholder,
                )
            }

            Box(modifier = Modifier.weight(1f)) {
                content()
            }
        }
    }

    if (showCategorySheet) {
        CategoryListSheet(
            title = sheetTitle,
            categories = categoryOptions,
            selectedId = selectedCategoryId,
            onSelect = onSelectCategory,
            onDismiss = { onShowCategorySheet(false) },
        )
    }
}

@Composable
private fun SortDropdownButton(
    currentSort: SortOrder,
    compact: Boolean,
    onSelectSort: (SortOrder) -> Unit,
) {
    var sortExpanded by remember { mutableStateOf(false) }
    Box {
        Row(
            modifier = Modifier
                .height(38.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(BgSurface)
                .border(1.dp, BorderSubtle, RoundedCornerShape(10.dp))
                .clickable { sortExpanded = true }
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(Icons.AutoMirrored.Filled.Sort, "Sırala", tint = AccentCyan, modifier = Modifier.size(16.dp))
            if (!compact) {
                Spacer(Modifier.width(5.dp))
                Text(currentSort.labelTr, color = TextPrimary, fontSize = 11.5.sp, maxLines = 1)
            }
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
    val isLandscape = rememberIsLandscape()
    val backdrop = details?.backdropUrl?.ifBlank { details.posterUrl.ifBlank { vod.streamIcon } } ?: vod.streamIcon
    val titleText = details?.name?.ifBlank { vod.name } ?: vod.name
    val rating = details?.rating?.ifBlank { vod.rating } ?: vod.rating
    val year = TextUtil.extractYear(details?.releaseDate.orEmpty()) ?: vod.year
    val hasResume = history != null && !history.completed && history.positionSecs > 15.0
    val trailer = details?.youtubeTrailer?.trim().orEmpty()

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxSize()
                .padding(if (isLandscape) 14.dp else 10.dp),
            shape = RoundedCornerShape(18.dp),
            color = BgSidebar,
        ) {
            if (isLandscape) {
                // Landscape: Clean 2-Column Side-by-Side Detail View
                Row(modifier = Modifier.fillMaxSize()) {
                    Column(
                        modifier = Modifier
                            .weight(0.40f)
                            .fillMaxHeight()
                            .verticalScroll(rememberScrollState())
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(155.dp)
                                .clip(RoundedCornerShape(12.dp)),
                        ) {
                            NetworkArtwork(
                                url = backdrop,
                                title = titleText,
                                modifier = Modifier.fillMaxSize(),
                                corner = 12.dp,
                            )
                            IconButton(
                                onClick = onToggleFavorite,
                                modifier = Modifier
                                    .align(Alignment.TopStart)
                                    .padding(6.dp)
                                    .size(34.dp)
                                    .clip(RoundedCornerShape(17.dp))
                                    .background(Color(0xBB0B0E14)),
                            ) {
                                Icon(
                                    if (isFavorite) Icons.Default.Star else Icons.Default.StarBorder,
                                    "Favori",
                                    tint = if (isFavorite) AccentAmber else TextPrimary,
                                    modifier = Modifier.size(19.dp),
                                )
                            }
                        }

                        if (hasResume) {
                            val resumeEntry = history!!
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(9.dp))
                                    .background(BgSurface)
                                    .padding(8.dp),
                            ) {
                                Text(
                                    text = "Kaldığınız yer: ${TextUtil.formatDuration(resumeEntry.positionSecs)} (%${(resumeEntry.progressRatio * 100).toInt()})",
                                    color = AccentCyan,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Spacer(Modifier.height(5.dp))
                                ThinProgressBar(ratio = resumeEntry.progressRatio, modifier = Modifier.fillMaxWidth())
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Button(
                                onClick = {
                                    val start = if (hasResume && autoResume) history!!.positionSecs else 0.0
                                    onPlay(start)
                                },
                                colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(42.dp),
                            ) {
                                Icon(Icons.Default.PlayArrow, null, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(
                                    text = if (hasResume && autoResume) "Devam Et" else "İzle",
                                    fontWeight = FontWeight.Bold,
                                    fontSize = 13.sp,
                                )
                            }
                            if (hasResume) {
                                OutlinedButton(
                                    onClick = { onPlay(0.0) },
                                    modifier = Modifier.height(42.dp),
                                    contentPadding = PaddingValues(horizontal = 10.dp),
                                ) {
                                    Icon(Icons.Default.Replay, "Baştan", tint = TextPrimary, modifier = Modifier.size(18.dp))
                                }
                            }
                        }

                        if (trailer.isNotEmpty()) {
                            OutlinedButton(
                                onClick = {
                                    val url = if (trailer.startsWith("http")) trailer else "https://www.youtube.com/watch?v=$trailer"
                                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                                },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(38.dp),
                            ) {
                                Icon(Icons.Default.VideoLibrary, null, tint = AccentAmber, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text("YouTube Fragman", color = TextPrimary, fontSize = 12.sp)
                            }
                        }
                    }

                    VerticalDivider(color = BorderSubtle, thickness = 1.dp)

                    Column(
                        modifier = Modifier
                            .weight(0.60f)
                            .fillMaxHeight()
                            .verticalScroll(rememberScrollState())
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.Top,
                        ) {
                            Text(
                                text = titleText,
                                color = TextPrimary,
                                fontSize = 20.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.weight(1f),
                            )
                            IconButton(onClick = onDismiss, modifier = Modifier.size(34.dp)) {
                                Icon(Icons.Default.Close, "Kapat", tint = TextSecondary)
                            }
                        }

                        VodMetaBadges(rating = rating, year = year, duration = details?.duration, quality = vod.qualityBadge)
                        VodMetaBody(loading = loading, details = details)
                    }
                }
            } else {
                // Portrait: Compact Netflix-style Hero Banner + Scrollable Details
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState()),
                ) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(215.dp),
                    ) {
                        NetworkArtwork(
                            url = backdrop,
                            title = titleText,
                            modifier = Modifier.fillMaxSize(),
                            corner = 0.dp,
                        )
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .background(
                                    Brush.verticalGradient(
                                        0.35f to Color.Transparent,
                                        1.0f to BgSidebar,
                                    ),
                                ),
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
                        Text(
                            text = titleText,
                            color = TextPrimary,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier
                                .align(Alignment.BottomStart)
                                .padding(horizontal = 16.dp, vertical = 10.dp),
                        )
                    }

                    Column(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        VodMetaBadges(rating = rating, year = year, duration = details?.duration, quality = vod.qualityBadge)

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
                                    text = "Kaldığınız yer: ${TextUtil.formatDuration(resumeEntry.positionSecs)} (%${(resumeEntry.progressRatio * 100).toInt()})",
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

                        if (trailer.isNotEmpty()) {
                            OutlinedButton(
                                onClick = {
                                    val url = if (trailer.startsWith("http")) trailer else "https://www.youtube.com/watch?v=$trailer"
                                    runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                                },
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Icon(Icons.Default.VideoLibrary, null, tint = AccentAmber, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(8.dp))
                                Text("YouTube Fragmanı İzle", color = TextPrimary)
                            }
                        }

                        VodMetaBody(loading = loading, details = details)
                        Spacer(Modifier.height(10.dp))
                    }
                }
            }
        }
    }
}

@Composable
private fun VodMetaBadges(rating: String, year: String?, duration: String?, quality: String?) {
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
        if (!duration.isNullOrBlank()) {
            PillBadge(duration, BgSurface, TextSecondary)
        }
        if (!quality.isNullOrBlank()) {
            PillBadge(quality, Color(0xFF0C4A6E), AccentCyan)
        }
    }
}

@Composable
private fun VodMetaBody(loading: Boolean, details: VodDetails?) {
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
        if (d.genre.isNotBlank()) MetaRow("Tür", d.genre)
        if (d.director.isNotBlank()) MetaRow("Yönetmen", d.director)
        if (d.cast.isNotBlank()) MetaRow("Oyuncular", d.cast)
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
    val isLandscape = rememberIsLandscape()
    val seasons = remember(details) { details?.episodesBySeason?.keys?.sorted().orEmpty() }
    var selectedSeason by remember(seasons) { mutableIntStateOf(seasons.firstOrNull() ?: 1) }
    var seasonDropdownExpanded by remember { mutableStateOf(false) }
    val episodes = details?.episodesBySeason?.get(selectedSeason).orEmpty()

    val backdrop = details?.backdropUrl?.ifBlank { details.cover.ifBlank { series.cover } }
        ?: series.backdropUrl.ifBlank { series.cover }
    val plot = details?.plot?.ifBlank { series.plot } ?: series.plot
    val genre = details?.genre?.ifBlank { series.genre } ?: series.genre
    val rating = details?.rating?.ifBlank { series.rating } ?: series.rating
    val trailer = details?.youtubeTrailer?.ifBlank { series.youtubeTrailer } ?: series.youtubeTrailer
    val year = TextUtil.extractYear(details?.releaseDate.orEmpty())
        ?: TextUtil.extractYear(series.releaseDate)
        ?: TextUtil.extractYear(series.name)

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxSize()
                .padding(if (isLandscape) 14.dp else 10.dp),
            shape = RoundedCornerShape(18.dp),
            color = BgSidebar,
        ) {
            if (isLandscape) {
                // Landscape: Left Column (Series Info + Vertical Season List) | Right Column (Episode List)
                Row(modifier = Modifier.fillMaxSize()) {
                    Column(
                        modifier = Modifier
                            .weight(0.36f)
                            .fillMaxHeight()
                            .padding(12.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.Top,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            NetworkArtwork(
                                url = backdrop,
                                title = series.name,
                                modifier = Modifier.size(width = 76.dp, height = 104.dp),
                                corner = 9.dp,
                            )
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(5.dp),
                            ) {
                                Text(
                                    text = series.name,
                                    color = TextPrimary,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.Bold,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    if (rating.isNotBlank() && rating != "0" && rating != "0.0") {
                                        PillBadge("★ $rating", Color(0xFF78350F), AccentAmber)
                                    }
                                    if (!year.isNullOrBlank()) {
                                        PillBadge(year, BgSurface, TextSecondary)
                                    }
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    IconButton(
                                        onClick = onToggleFavorite,
                                        modifier = Modifier
                                            .size(32.dp)
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(BgSurface),
                                    ) {
                                        Icon(
                                            if (isFavorite) Icons.Default.Star else Icons.Default.StarBorder,
                                            "Favori",
                                            tint = if (isFavorite) AccentAmber else TextSecondary,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                    if (trailer.isNotBlank()) {
                                        IconButton(
                                            onClick = {
                                                val url = if (trailer.startsWith("http")) trailer else "https://www.youtube.com/watch?v=$trailer"
                                                runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
                                            },
                                            modifier = Modifier
                                                .size(32.dp)
                                                .clip(RoundedCornerShape(8.dp))
                                                .background(BgSurface),
                                        ) {
                                            Icon(Icons.Default.VideoLibrary, "Fragman", tint = AccentAmber, modifier = Modifier.size(17.dp))
                                        }
                                    }
                                }
                            }
                        }

                        if (plot.isNotBlank()) {
                            Spacer(Modifier.height(8.dp))
                            Text(
                                text = plot,
                                color = TextSecondary,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                                maxLines = 3,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }

                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = "SEZONLAR (${seasons.size})",
                            color = TextMuted,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = 0.8.sp,
                        )
                        Spacer(Modifier.height(6.dp))

                        LazyColumn(
                            modifier = Modifier
                                .fillMaxWidth()
                                .weight(1f),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            items(seasons, key = { it }) { seasonNum ->
                                val selected = seasonNum == selectedSeason
                                val epCount = details?.episodesBySeason?.get(seasonNum)?.size ?: 0
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(9.dp))
                                        .background(if (selected) Color(0x2B38BDF8) else BgSurface)
                                        .border(
                                            1.dp,
                                            if (selected) AccentCyan.copy(alpha = 0.6f) else BorderSubtle,
                                            RoundedCornerShape(9.dp),
                                        )
                                        .clickable { selectedSeason = seasonNum }
                                        .padding(horizontal = 10.dp, vertical = 9.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "Sezon $seasonNum",
                                        color = if (selected) AccentCyan else TextPrimary,
                                        fontSize = 13.sp,
                                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Text(
                                        text = "$epCount blm",
                                        color = if (selected) AccentCyan else TextMuted,
                                        fontSize = 11.sp,
                                    )
                                }
                            }
                        }
                    }

                    VerticalDivider(color = BorderSubtle, thickness = 1.dp)

                    Column(
                        modifier = Modifier
                            .weight(0.64f)
                            .fillMaxHeight()
                            .padding(12.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = if (seasons.isNotEmpty()) "Sezon $selectedSeason • ${episodes.size} Bölüm" else "Bölümler",
                                color = TextPrimary,
                                fontSize = 15.5.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.weight(1f),
                            )
                            IconButton(onClick = onDismiss, modifier = Modifier.size(34.dp)) {
                                Icon(Icons.Default.Close, "Kapat", tint = TextSecondary)
                            }
                        }

                        Spacer(Modifier.height(6.dp))

                        if (loading) {
                            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp, color = AccentCyan)
                                    Text("Sezon ve bölümler yükleniyor...", color = TextSecondary, fontSize = 13.sp)
                                }
                            }
                        } else if (episodes.isEmpty()) {
                            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                Text("Bu sezon için bölüm bulunamadı.", color = TextMuted, fontSize = 13.5.sp)
                            }
                        } else {
                            LazyColumn(
                                modifier = Modifier.fillMaxSize(),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                items(episodes, key = { it.id }) { ep ->
                                    EpisodeRowCard(
                                        ep = ep,
                                        fallbackCover = series.cover,
                                        hist = episodeProgress[ep.id],
                                        autoResume = autoResume,
                                        onPlay = { start -> onPlayEpisode(ep, start) },
                                    )
                                }
                            }
                        }
                    }
                }
            } else {
                // Portrait: Compact Hero + Clean Season List Dropdown + Episode List
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(bottom = 20.dp),
                ) {
                    item(key = "header") {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(195.dp),
                        ) {
                            NetworkArtwork(
                                url = backdrop,
                                title = series.name,
                                modifier = Modifier.fillMaxSize(),
                                corner = 0.dp,
                            )
                            Box(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .background(
                                        Brush.verticalGradient(
                                            0.35f to Color.Transparent,
                                            1.0f to BgSidebar,
                                        ),
                                    ),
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
                            Text(
                                text = series.name,
                                color = TextPrimary,
                                fontSize = 20.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier
                                    .align(Alignment.BottomStart)
                                    .padding(horizontal = 16.dp, vertical = 10.dp),
                            )
                        }

                        Column(
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                if (rating.isNotBlank() && rating != "0" && rating != "0.0") {
                                    PillBadge("★ $rating", Color(0xFF78350F), AccentAmber)
                                }
                                if (!year.isNullOrBlank()) {
                                    PillBadge(year, BgSurface, TextSecondary)
                                }
                                if (seasons.isNotEmpty()) {
                                    PillBadge("${seasons.size} Sezon", Color(0xFF0C4A6E), AccentCyan)
                                }
                            }
                            if (plot.isNotBlank()) {
                                Text(plot, color = TextSecondary, fontSize = 13.sp, lineHeight = 19.sp, maxLines = 4, overflow = TextOverflow.Ellipsis)
                            }
                            if (genre.isNotBlank()) MetaRow("Tür", genre)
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
                        item(key = "season_picker") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 6.dp),
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(44.dp)
                                        .clip(RoundedCornerShape(11.dp))
                                        .background(BgSurface)
                                        .border(1.dp, AccentCyan.copy(alpha = 0.55f), RoundedCornerShape(11.dp))
                                        .clickable { seasonDropdownExpanded = true }
                                        .padding(horizontal = 14.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "Sezon $selectedSeason",
                                        color = AccentCyan,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.weight(1f),
                                    )
                                    Text(
                                        text = "${episodes.size} Bölüm",
                                        color = TextSecondary,
                                        fontSize = 12.sp,
                                    )
                                    Spacer(Modifier.width(6.dp))
                                    Icon(Icons.Default.KeyboardArrowDown, "Sezon Seç", tint = AccentCyan)
                                }
                                DropdownMenu(
                                    expanded = seasonDropdownExpanded,
                                    onDismissRequest = { seasonDropdownExpanded = false },
                                    modifier = Modifier.background(BgSidebar),
                                ) {
                                    seasons.forEach { seasonNum ->
                                        val count = details?.episodesBySeason?.get(seasonNum)?.size ?: 0
                                        DropdownMenuItem(
                                            text = {
                                                Text(
                                                    text = "Sezon $seasonNum  ($count bölüm)",
                                                    color = if (seasonNum == selectedSeason) AccentCyan else TextPrimary,
                                                    fontWeight = if (seasonNum == selectedSeason) FontWeight.Bold else FontWeight.Normal,
                                                )
                                            },
                                            onClick = {
                                                selectedSeason = seasonNum
                                                seasonDropdownExpanded = false
                                            },
                                        )
                                    }
                                }
                            }
                            Spacer(Modifier.height(6.dp))
                        }

                        items(episodes, key = { it.id }) { ep ->
                            Box(modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
                                EpisodeRowCard(
                                    ep = ep,
                                    fallbackCover = series.cover,
                                    hist = episodeProgress[ep.id],
                                    autoResume = autoResume,
                                    onPlay = { start -> onPlayEpisode(ep, start) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun EpisodeRowCard(
    ep: Episode,
    fallbackCover: String,
    hist: WatchHistoryEntry?,
    autoResume: Boolean,
    onPlay: (Double) -> Unit,
) {
    val canResume = hist != null && !hist.completed && hist.positionSecs > 15.0
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
            .clickable {
                val start = if (canResume && autoResume) hist!!.positionSecs else 0.0
                onPlay(start)
            }
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(modifier = Modifier.size(width = 86.dp, height = 54.dp)) {
            NetworkArtwork(
                url = ep.movieImage.ifBlank { fallbackCover },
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
        if (canResume) {
            IconButton(
                onClick = { onPlay(0.0) },
                modifier = Modifier.size(34.dp),
            ) {
                Icon(Icons.Default.Replay, "Baştan Başlat", tint = TextSecondary, modifier = Modifier.size(18.dp))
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
