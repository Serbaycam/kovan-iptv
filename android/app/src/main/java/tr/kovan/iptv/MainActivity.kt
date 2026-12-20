package tr.kovan.iptv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.LiveTv
import androidx.compose.material.icons.filled.Movie
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Tv
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.player.PlayerActivity
import tr.kovan.iptv.ui.components.rememberIsLandscape
import tr.kovan.iptv.ui.screens.HomeScreen
import tr.kovan.iptv.ui.screens.LibraryScreen
import tr.kovan.iptv.ui.screens.LiveTvScreen
import tr.kovan.iptv.ui.screens.LoginScreen
import tr.kovan.iptv.ui.screens.MoviesScreen
import tr.kovan.iptv.ui.screens.SeriesDetailDialog
import tr.kovan.iptv.ui.screens.SeriesScreen
import tr.kovan.iptv.ui.screens.VodDetailDialog
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSidebar
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.KovanTheme
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.viewmodel.KovanUiState
import tr.kovan.iptv.ui.viewmodel.KovanViewModel

private data class NavTab(val label: String, val shortLabel: String, val icon: ImageVector)

class MainActivity : ComponentActivity() {

    private val viewModel: KovanViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            KovanTheme {
                KovanAppRoot(viewModel = viewModel)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        viewModel.refreshHistoryAndFavorites()
    }
}

@Composable
private fun KovanAppRoot(viewModel: KovanViewModel) {
    val state by viewModel.state.collectAsState()
    val context = LocalContext.current
    val isLandscape = rememberIsLandscape()
    val snackbarHostState = remember { SnackbarHostState() }
    var currentTab by rememberSaveable { mutableIntStateOf(0) }

    LaunchedEffect(state.toastMessage) {
        val msg = state.toastMessage
        if (!msg.isNullOrBlank()) {
            snackbarHostState.showSnackbar(msg)
            viewModel.consumeToast()
        }
    }

    if (!state.initialized) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
            contentAlignment = Alignment.Center,
        ) {
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                CircularProgressIndicator(color = AccentCyan)
                Spacer(Modifier.height(14.dp))
                Text("Kovan IPTV yükleniyor...", color = TextPrimary, fontSize = 14.sp)
            }
        }
        return
    }

    if (state.activeAccount == null || state.showAddAccount) {
        LoginScreen(
            savedAccounts = state.savedAccounts,
            canCancel = state.activeAccount != null,
            isBusy = state.isSyncing,
            syncMessage = state.syncMessage,
            syncFraction = state.syncFraction,
            errorMessage = state.loginError,
            onSubmit = { name, url, user, pass ->
                viewModel.loginAndSync(name, url, user, pass)
            },
            onSwitchSaved = { id ->
                viewModel.switchAccount(id)
            },
            onDeleteSaved = { id ->
                viewModel.deleteAccount(id)
            },
            onCancel = { viewModel.setShowAddAccount(false) },
        )
        return
    }

    val navTabs = remember {
        listOf(
            NavTab("Ana Sayfa", "Ana", Icons.Default.Home),
            NavTab("Canlı TV", "Canlı", Icons.Default.LiveTv),
            NavTab("Filmler", "Film", Icons.Default.Movie),
            NavTab("Diziler", "Dizi", Icons.Default.Tv),
            NavTab("Kütüphane", "Ayar", Icons.Default.Settings),
        )
    }

    if (isLandscape) {
        // Landscape Mode: Compact left NavigationRail -> 100% vertical height for dual-pane content!
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
        ) {
            Row(modifier = Modifier.fillMaxSize()) {
                NavigationRail(
                    containerColor = BgSidebar,
                    modifier = Modifier
                        .fillMaxHeight()
                        .windowInsetsPadding(
                            WindowInsets.safeDrawing.only(
                                WindowInsetsSides.Start + WindowInsetsSides.Top + WindowInsetsSides.Bottom,
                            ),
                        )
                        .width(72.dp),
                ) {
                    Column(
                        modifier = Modifier.fillMaxHeight(),
                        verticalArrangement = Arrangement.SpaceEvenly,
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        navTabs.forEachIndexed { idx, tab ->
                            NavigationRailItem(
                                selected = currentTab == idx,
                                onClick = { currentTab = idx },
                                icon = { Icon(tab.icon, contentDescription = tab.label) },
                                label = {
                                    Text(
                                        text = tab.shortLabel,
                                        fontSize = 10.sp,
                                        fontWeight = if (currentTab == idx) FontWeight.Bold else FontWeight.Normal,
                                        maxLines = 1,
                                        overflow = TextOverflow.Clip,
                                    )
                                },
                                colors = NavigationRailItemDefaults.colors(
                                    selectedIconColor = AccentCyan,
                                    selectedTextColor = AccentCyan,
                                    indicatorColor = Color(0x2838BDF8),
                                    unselectedIconColor = TextMuted,
                                    unselectedTextColor = TextMuted,
                                ),
                            )
                        }
                    }
                }

                VerticalDivider(color = BorderSubtle, thickness = 1.dp)

                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .windowInsetsPadding(
                            WindowInsets.safeDrawing.only(
                                WindowInsetsSides.Top + WindowInsetsSides.End + WindowInsetsSides.Bottom,
                            ),
                        ),
                ) {
                    TabContentHost(
                        currentTab = currentTab,
                        state = state,
                        viewModel = viewModel,
                        onNavigateTab = { currentTab = it },
                    )
                }
            }

            SnackbarHost(
                hostState = snackbarHostState,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)),
            )
        }
    } else {
        // Portrait Mode: Comfortable bottom NavigationBar for one-handed phone use
        Scaffold(
            containerColor = BgRoot,
            contentWindowInsets = WindowInsets.safeDrawing,
            snackbarHost = { SnackbarHost(snackbarHostState) },
            bottomBar = {
                NavigationBar(
                    containerColor = BgSidebar,
                    tonalElevation = 0.dp,
                ) {
                    navTabs.forEachIndexed { idx, tab ->
                        NavigationBarItem(
                            selected = currentTab == idx,
                            onClick = { currentTab = idx },
                            icon = { Icon(tab.icon, contentDescription = tab.label) },
                            label = {
                                Text(
                                    text = tab.label,
                                    fontSize = 10.5.sp,
                                    fontWeight = if (currentTab == idx) FontWeight.Bold else FontWeight.Normal,
                                    maxLines = 1,
                                )
                            },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = AccentCyan,
                                selectedTextColor = AccentCyan,
                                indicatorColor = Color(0x2838BDF8),
                                unselectedIconColor = TextMuted,
                                unselectedTextColor = TextMuted,
                            ),
                        )
                    }
                }
            },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
            ) {
                TabContentHost(
                    currentTab = currentTab,
                    state = state,
                    viewModel = viewModel,
                    onNavigateTab = { currentTab = it },
                )
            }
        }
    }

    // Movie Detail Overlay (adaptive portrait / landscape 2-column)
    val openVod = state.openVod
    if (openVod != null) {
        val catName = state.vodCategories.firstOrNull { it.categoryId == openVod.categoryId }?.categoryName.orEmpty()
        VodDetailDialog(
            vod = openVod,
            details = state.openVodDetails,
            history = state.openVodHistory,
            loading = state.loadingVodDetails,
            isFavorite = (ContentKind.VOD to openVod.streamId) in state.favoriteKeys,
            autoResume = state.settings.autoResume,
            onDismiss = { viewModel.closeVodDetail() },
            onToggleFavorite = {
                viewModel.toggleFavorite(ContentKind.VOD, openVod.streamId, openVod.name, openVod.streamIcon, catName)
            },
            onPlay = { startSecs ->
                viewModel.buildVodPayload(openVod, state.openVodDetails, startSecs)?.let {
                    PlayerActivity.launch(context, it)
                }
            },
        )
    }

    // Series Detail Overlay (adaptive portrait / landscape 2-column)
    val openSeries = state.openSeries
    if (openSeries != null) {
        val catName = state.seriesCategories.firstOrNull { it.categoryId == openSeries.categoryId }?.categoryName.orEmpty()
        SeriesDetailDialog(
            series = openSeries,
            details = state.openSeriesDetails,
            episodeProgress = state.openSeriesProgress,
            loading = state.loadingSeriesDetails,
            isFavorite = (ContentKind.SERIES to openSeries.seriesId) in state.favoriteKeys,
            autoResume = state.settings.autoResume,
            onDismiss = { viewModel.closeSeriesDetail() },
            onToggleFavorite = {
                viewModel.toggleFavorite(ContentKind.SERIES, openSeries.seriesId, openSeries.name, openSeries.cover, catName)
            },
            onPlayEpisode = { ep, startSecs ->
                viewModel.buildEpisodePayload(openSeries, ep, startSecs)?.let {
                    PlayerActivity.launch(context, it)
                }
            },
        )
    }
}

@Composable
private fun TabContentHost(
    currentTab: Int,
    state: KovanUiState,
    viewModel: KovanViewModel,
    onNavigateTab: (Int) -> Unit,
) {
    val context = LocalContext.current
    when (currentTab) {
        0 -> HomeScreen(
            state = state,
            onSync = { viewModel.syncCatalog() },
            onResumeEntry = { entry ->
                viewModel.buildResumePayload(entry)?.let { PlayerActivity.launch(context, it) }
            },
            onOpenVod = { viewModel.openVodDetail(it) },
            onOpenSeries = { viewModel.openSeriesDetail(it) },
            onNavigateTab = onNavigateTab,
        )
        1 -> LiveTvScreen(
            state = state,
            onSearchChange = { viewModel.updateLiveSearch(it) },
            onSelectCategory = { viewModel.selectLiveCategory(it) },
            onPlayChannel = { ch ->
                viewModel.buildLivePayload(ch)?.let { PlayerActivity.launch(context, it) }
            },
            onToggleFavorite = { ch, catName ->
                viewModel.toggleFavorite(ContentKind.LIVE, ch.streamId, ch.name, ch.streamIcon, catName)
            },
            onOpenEpg = { viewModel.openChannelEpg(it) },
            onCloseEpg = { viewModel.closeChannelEpg() },
            onPlayArchive = { ch, epg ->
                viewModel.buildTimeshiftPayload(ch, epg)?.let { PlayerActivity.launch(context, it) }
            },
        )
        2 -> MoviesScreen(
            state = state,
            onSearchChange = { viewModel.updateVodSearch(it) },
            onSelectCategory = { viewModel.selectVodCategory(it) },
            onSelectSort = { viewModel.updateVodSort(it) },
            onOpenVod = { viewModel.openVodDetail(it) },
        )
        3 -> SeriesScreen(
            state = state,
            onSearchChange = { viewModel.updateSeriesSearch(it) },
            onSelectCategory = { viewModel.selectSeriesCategory(it) },
            onSelectSort = { viewModel.updateSeriesSort(it) },
            onOpenSeries = { viewModel.openSeriesDetail(it) },
        )
        else -> LibraryScreen(
            state = state,
            onOpenFavorite = { fav ->
                viewModel.openFavorite(fav) { livePayload ->
                    PlayerActivity.launch(context, livePayload)
                }
            },
            onRemoveFavorite = { fav ->
                viewModel.toggleFavorite(fav.kind, fav.itemId, fav.title, fav.posterUrl, fav.categoryName)
            },
            onResumeHistory = { entry ->
                viewModel.buildResumePayload(entry)?.let { PlayerActivity.launch(context, it) }
            },
            onRemoveHistory = { viewModel.removeHistoryItem(it) },
            onClearHistory = { viewModel.clearHistory() },
            onSyncCatalog = { viewModel.syncCatalog() },
            onSwitchAccount = { viewModel.switchAccount(it) },
            onDeleteAccount = { viewModel.deleteAccount(it) },
            onAddAccount = { viewModel.setShowAddAccount(true) },
            onUpdateSettings = { viewModel.updateSettings(it) },
        )
    }
}
