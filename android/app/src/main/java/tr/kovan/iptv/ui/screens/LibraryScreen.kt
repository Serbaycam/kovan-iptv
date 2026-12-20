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
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.DeleteSweep
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.TabRowDefaults
import androidx.compose.material3.TabRowDefaults.tabIndicatorOffset
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.model.AppSettings
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.FavoriteEntry
import tr.kovan.iptv.data.model.LiveFormat
import tr.kovan.iptv.data.model.WatchHistoryEntry
import tr.kovan.iptv.data.util.TextUtil
import tr.kovan.iptv.ui.components.NetworkArtwork
import tr.kovan.iptv.ui.components.PillBadge
import tr.kovan.iptv.ui.components.ThinProgressBar
import tr.kovan.iptv.ui.components.rememberIsLandscape
import tr.kovan.iptv.ui.theme.AccentAmber
import tr.kovan.iptv.ui.theme.AccentCyan
import tr.kovan.iptv.ui.theme.AccentGreen
import tr.kovan.iptv.ui.theme.AccentRed
import tr.kovan.iptv.ui.theme.BgRoot
import tr.kovan.iptv.ui.theme.BgSidebar
import tr.kovan.iptv.ui.theme.BgSurface
import tr.kovan.iptv.ui.theme.BorderSubtle
import tr.kovan.iptv.ui.theme.TextMuted
import tr.kovan.iptv.ui.theme.TextPrimary
import tr.kovan.iptv.ui.theme.TextSecondary
import tr.kovan.iptv.ui.viewmodel.KovanUiState

@Composable
fun LibraryScreen(
    state: KovanUiState,
    onOpenFavorite: (FavoriteEntry) -> Unit,
    onRemoveFavorite: (FavoriteEntry) -> Unit,
    onResumeHistory: (WatchHistoryEntry) -> Unit,
    onRemoveHistory: (WatchHistoryEntry) -> Unit,
    onClearHistory: () -> Unit,
    onSyncCatalog: () -> Unit,
    onSwitchAccount: (Long) -> Unit,
    onDeleteAccount: (Long) -> Unit,
    onAddAccount: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
) {
    val isLandscape = rememberIsLandscape()
    var selectedTab by rememberSaveable { mutableIntStateOf(0) }
    var kindFilter by remember { mutableStateOf<ContentKind?>(null) }
    var confirmClearHistory by remember { mutableStateOf(false) }
    var confirmDeleteAccount by remember { mutableStateOf<Account?>(null) }

    val sectionItems = listOf(
        Triple(0, "Favoriler", Icons.Default.Star),
        Triple(1, "Geçmiş", Icons.Default.History),
        Triple(2, "Ayarlar", Icons.Default.Settings),
    )

    if (isLandscape) {
        // Landscape: Clean 2-Pane Menu (Sections + Vertical Type Filter) | Right Content Grid
        Row(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
        ) {
            Column(
                modifier = Modifier
                    .width(210.dp)
                    .fillMaxHeight()
                    .background(BgSidebar)
                    .padding(10.dp),
            ) {
                Text(
                    text = "Kütüphane",
                    color = TextPrimary,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 4.dp),
                )
                Spacer(Modifier.height(6.dp))
                sectionItems.forEach { (idx, label, icon) ->
                    val selected = selectedTab == idx
                    val badgeCount = when (idx) {
                        0 -> state.favorites.size
                        1 -> state.allHistory.size
                        else -> null
                    }
                    SideMenuRow(
                        label = label,
                        icon = icon,
                        count = badgeCount,
                        selected = selected,
                        onClick = { selectedTab = idx },
                    )
                    Spacer(Modifier.height(4.dp))
                }

                if (selectedTab == 0 || selectedTab == 1) {
                    HorizontalDivider(
                        color = BorderSubtle.copy(alpha = 0.7f),
                        modifier = Modifier.padding(vertical = 10.dp),
                    )
                    Text(
                        text = "TÜR FİLTRESİ",
                        color = TextMuted,
                        fontSize = 10.5.sp,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = 0.8.sp,
                        modifier = Modifier.padding(horizontal = 6.dp),
                    )
                    Spacer(Modifier.height(6.dp))

                    val sourceKinds = if (selectedTab == 0) {
                        state.favorites.map { it.kind }
                    } else {
                        state.allHistory.map { it.kind }
                    }
                    val filterOptions = listOf(
                        null to "Tümü",
                        ContentKind.LIVE to "Canlı TV",
                        ContentKind.VOD to "Filmler",
                        ContentKind.SERIES to "Diziler",
                    )
                    filterOptions.forEach { (kind, label) ->
                        val cnt = if (kind == null) sourceKinds.size else sourceKinds.count { it == kind }
                        SideMenuRow(
                            label = label,
                            icon = null,
                            count = cnt,
                            selected = kindFilter == kind,
                            onClick = { kindFilter = kind },
                        )
                        Spacer(Modifier.height(3.dp))
                    }

                    if (selectedTab == 1 && state.allHistory.isNotEmpty()) {
                        Spacer(Modifier.weight(1f))
                        OutlinedButton(
                            onClick = { confirmClearHistory = true },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Default.DeleteSweep, null, tint = AccentRed, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Geçmişi Sil", color = AccentRed, fontSize = 12.sp)
                        }
                    }
                }
            }

            VerticalDivider(color = BorderSubtle, thickness = 1.dp)

            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
            ) {
                when (selectedTab) {
                    0 -> FavoritesContent(
                        favorites = state.favorites,
                        kindFilter = kindFilter,
                        isLandscape = true,
                        onOpen = onOpenFavorite,
                        onRemove = onRemoveFavorite,
                    )
                    1 -> HistoryContent(
                        history = state.allHistory,
                        kindFilter = kindFilter,
                        isLandscape = true,
                        onResume = onResumeHistory,
                        onRemove = onRemoveHistory,
                    )
                    else -> SettingsAccountsTab(
                        state = state,
                        onSyncCatalog = onSyncCatalog,
                        onSwitchAccount = onSwitchAccount,
                        onRequestDeleteAccount = { confirmDeleteAccount = it },
                        onAddAccount = onAddAccount,
                        onUpdateSettings = onUpdateSettings,
                    )
                }
            }
        }
    } else {
        // Portrait: Clean Segmented Tabs + Compact 4-way Type Segmented Bar
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(BgRoot),
        ) {
            TabRow(
                selectedTabIndex = selectedTab,
                containerColor = BgSidebar,
                contentColor = AccentCyan,
                indicator = { tabPositions ->
                    TabRowDefaults.SecondaryIndicator(
                        modifier = Modifier.tabIndicatorOffset(tabPositions[selectedTab]),
                        color = AccentCyan,
                    )
                },
            ) {
                sectionItems.forEach { (index, label, _) ->
                    Tab(
                        selected = selectedTab == index,
                        onClick = { selectedTab = index },
                        text = {
                            Text(
                                text = label,
                                fontWeight = if (selectedTab == index) FontWeight.Bold else FontWeight.Normal,
                                color = if (selectedTab == index) AccentCyan else TextSecondary,
                            )
                        },
                    )
                }
            }

            if (selectedTab == 0 || selectedTab == 1) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    KindSegmentedBar(
                        selected = kindFilter,
                        onSelect = { kindFilter = it },
                        modifier = Modifier.weight(1f),
                    )
                    if (selectedTab == 1 && state.allHistory.isNotEmpty()) {
                        IconButton(
                            onClick = { confirmClearHistory = true },
                            modifier = Modifier
                                .size(38.dp)
                                .clip(RoundedCornerShape(10.dp))
                                .background(BgSurface)
                                .border(1.dp, BorderSubtle, RoundedCornerShape(10.dp)),
                        ) {
                            Icon(Icons.Default.DeleteSweep, "Geçmişi temizle", tint = AccentRed, modifier = Modifier.size(20.dp))
                        }
                    }
                }
            }

            Box(modifier = Modifier.weight(1f)) {
                when (selectedTab) {
                    0 -> FavoritesContent(
                        favorites = state.favorites,
                        kindFilter = kindFilter,
                        isLandscape = false,
                        onOpen = onOpenFavorite,
                        onRemove = onRemoveFavorite,
                    )
                    1 -> HistoryContent(
                        history = state.allHistory,
                        kindFilter = kindFilter,
                        isLandscape = false,
                        onResume = onResumeHistory,
                        onRemove = onRemoveHistory,
                    )
                    else -> SettingsAccountsTab(
                        state = state,
                        onSyncCatalog = onSyncCatalog,
                        onSwitchAccount = onSwitchAccount,
                        onRequestDeleteAccount = { confirmDeleteAccount = it },
                        onAddAccount = onAddAccount,
                        onUpdateSettings = onUpdateSettings,
                    )
                }
            }
        }
    }

    if (confirmClearHistory) {
        AlertDialog(
            onDismissRequest = { confirmClearHistory = false },
            containerColor = BgSidebar,
            title = { Text("İzleme Geçmişini Temizle", color = TextPrimary, fontWeight = FontWeight.Bold) },
            text = {
                Text(
                    "Tüm izleme geçmişi ve kaldığınız yer kayıtları silinecek. Devam etmek istiyor musunuz?",
                    color = TextSecondary,
                    fontSize = 13.5.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmClearHistory = false
                        onClearHistory()
                    },
                ) {
                    Text("Evet, Temizle", color = AccentRed, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClearHistory = false }) {
                    Text("Vazgeç", color = TextSecondary)
                }
            },
        )
    }

    confirmDeleteAccount?.let { acc ->
        AlertDialog(
            onDismissRequest = { confirmDeleteAccount = null },
            containerColor = BgSidebar,
            title = { Text("Hesabı Sil", color = TextPrimary, fontWeight = FontWeight.Bold) },
            text = {
                Text(
                    "'${acc.name}' hesabı ve yerel önbelleği cihazdan silinecek. Emin misiniz?",
                    color = TextSecondary,
                    fontSize = 13.5.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val id = acc.id
                        confirmDeleteAccount = null
                        onDeleteAccount(id)
                    },
                ) {
                    Text("Sil", color = AccentRed, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmDeleteAccount = null }) {
                    Text("İptal", color = TextSecondary)
                }
            },
        )
    }
}

@Composable
private fun SideMenuRow(
    label: String,
    icon: ImageVector?,
    count: Int?,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(9.dp))
            .background(if (selected) Color(0x2B38BDF8) else Color.Transparent)
            .border(
                width = if (selected) 1.dp else 0.dp,
                color = if (selected) AccentCyan.copy(alpha = 0.55f) else Color.Transparent,
                shape = RoundedCornerShape(9.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = if (selected) AccentCyan else TextSecondary,
                modifier = Modifier.size(17.dp),
            )
            Spacer(Modifier.width(8.dp))
        }
        Text(
            text = label,
            color = if (selected) AccentCyan else TextPrimary,
            fontSize = 13.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            modifier = Modifier.weight(1f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (count != null && count > 0) {
            Text(
                text = "$count",
                color = if (selected) AccentCyan else TextMuted,
                fontSize = 11.5.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun KindSegmentedBar(
    selected: ContentKind?,
    onSelect: (ContentKind?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val options: List<Pair<ContentKind?, String>> = listOf(
        null to "Tümü",
        ContentKind.LIVE to "Canlı",
        ContentKind.VOD to "Film",
        ContentKind.SERIES to "Dizi",
    )
    Row(
        modifier = modifier
            .height(38.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(10.dp))
            .padding(3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        options.forEach { (kind, label) ->
            val isSel = selected == kind
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(7.dp))
                    .background(if (isSel) Color(0x3338BDF8) else Color.Transparent)
                    .clickable { onSelect(kind) },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = label,
                    color = if (isSel) AccentCyan else TextSecondary,
                    fontSize = 12.sp,
                    fontWeight = if (isSel) FontWeight.Bold else FontWeight.Medium,
                    textAlign = TextAlign.Center,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun FavoritesContent(
    favorites: List<FavoriteEntry>,
    kindFilter: ContentKind?,
    isLandscape: Boolean,
    onOpen: (FavoriteEntry) -> Unit,
    onRemove: (FavoriteEntry) -> Unit,
) {
    val filtered = remember(favorites, kindFilter) {
        if (kindFilter == null) favorites else favorites.filter { it.kind == kindFilter }
    }

    if (filtered.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text("Henüz favori eklenmedi.", color = TextMuted, fontSize = 14.sp)
        }
    } else if (isLandscape) {
        LazyVerticalGrid(
            columns = GridCells.Adaptive(minSize = 260.dp),
            contentPadding = PaddingValues(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            items(filtered, key = { "${it.kind}_${it.itemId}" }) { fav ->
                FavoriteItemRow(fav = fav, onOpen = { onOpen(fav) }, onRemove = { onRemove(fav) })
            }
        }
    } else {
        LazyColumn(
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 4.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            items(filtered, key = { "${it.kind}_${it.itemId}" }) { fav ->
                FavoriteItemRow(fav = fav, onOpen = { onOpen(fav) }, onRemove = { onRemove(fav) })
            }
        }
    }
}

@Composable
private fun FavoriteItemRow(
    fav: FavoriteEntry,
    onOpen: () -> Unit,
    onRemove: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
            .clickable(onClick = onOpen)
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        NetworkArtwork(
            url = fav.posterUrl,
            title = fav.title,
            modifier = Modifier.size(width = 48.dp, height = 48.dp),
            corner = 8.dp,
        )
        Spacer(Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = fav.title,
                color = TextPrimary,
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Spacer(Modifier.height(4.dp))
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                PillBadge(fav.kind.labelTr, Color(0xFF0C4A6E), AccentCyan)
                if (fav.categoryName.isNotBlank()) {
                    Text(
                        fav.categoryName,
                        color = TextMuted,
                        fontSize = 11.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        IconButton(onClick = onRemove, modifier = Modifier.size(34.dp)) {
            Icon(Icons.Default.Star, "Favoriden çıkar", tint = AccentAmber, modifier = Modifier.size(20.dp))
        }
    }
}

@Composable
private fun HistoryContent(
    history: List<WatchHistoryEntry>,
    kindFilter: ContentKind?,
    isLandscape: Boolean,
    onResume: (WatchHistoryEntry) -> Unit,
    onRemove: (WatchHistoryEntry) -> Unit,
) {
    val filtered = remember(history, kindFilter) {
        if (kindFilter == null) history else history.filter { it.kind == kindFilter }
    }

    if (filtered.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text("İzleme geçmişi boş.", color = TextMuted, fontSize = 14.sp)
        }
    } else if (isLandscape) {
        LazyVerticalGrid(
            columns = GridCells.Adaptive(minSize = 270.dp),
            contentPadding = PaddingValues(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            items(filtered, key = { "${it.kind}_${it.itemId}" }) { item ->
                HistoryItemRow(item = item, onResume = { onResume(item) }, onRemove = { onRemove(item) })
            }
        }
    } else {
        LazyColumn(
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 4.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.fillMaxSize(),
        ) {
            items(filtered, key = { "${it.kind}_${it.itemId}" }) { item ->
                HistoryItemRow(item = item, onResume = { onResume(item) }, onRemove = { onRemove(item) })
            }
        }
    }
}

@Composable
private fun HistoryItemRow(
    item: WatchHistoryEntry,
    onResume: () -> Unit,
    onRemove: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(12.dp))
            .clickable(onClick = onResume)
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        NetworkArtwork(
            url = item.posterUrl,
            title = item.title,
            modifier = Modifier.size(width = 52.dp, height = 52.dp),
            corner = 8.dp,
        )
        Spacer(Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = item.title,
                color = TextPrimary,
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            val meta = buildString {
                append(item.kind.labelTr)
                if (item.subtitle.isNotBlank()) append(" • ${item.subtitle}")
                append(" • ${TextUtil.formatUnixDateTime(item.lastWatchedAt)}")
            }
            Text(
                text = meta,
                color = TextMuted,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (item.kind != ContentKind.LIVE && item.durationSecs > 1.0) {
                Spacer(Modifier.height(5.dp))
                if (item.completed) {
                    PillBadge("✓ TAMAMLANDI", Color(0xFF064E3B), AccentGreen)
                } else {
                    ThinProgressBar(ratio = item.progressRatio, modifier = Modifier.fillMaxWidth())
                }
            }
        }
        IconButton(onClick = onRemove, modifier = Modifier.size(34.dp)) {
            Icon(Icons.Default.Delete, "Sil", tint = TextMuted, modifier = Modifier.size(19.dp))
        }
    }
}

@Composable
private fun SettingsAccountsTab(
    state: KovanUiState,
    onSyncCatalog: () -> Unit,
    onSwitchAccount: (Long) -> Unit,
    onRequestDeleteAccount: (Account) -> Unit,
    onAddAccount: () -> Unit,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
) {
    val settings = state.settings
    val userAgents = listOf(
        "VLC/3.0.20 LibVLC/3.0.20",
        "IPTVSmartersPro",
        "KovanIPTV/1.0 Android",
    )

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(14.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // Saved Accounts Section
        item(key = "accounts") {
            SettingsCard(title = "Kayıtlı Hesaplar") {
                state.savedAccounts.forEach { acc ->
                    val isCurrent = acc.id == state.activeAccount?.id
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(if (isCurrent) Color(0xFF1A2A40) else BgRoot)
                            .border(
                                1.dp,
                                if (isCurrent) AccentCyan.copy(alpha = 0.5f) else BorderSubtle,
                                RoundedCornerShape(10.dp),
                            )
                            .clickable(enabled = !isCurrent) { onSwitchAccount(acc.id) }
                            .padding(10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(acc.name, color = TextPrimary, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                                if (isCurrent) {
                                    PillBadge("AKTİF", Color(0xFF064E3B), AccentGreen)
                                }
                            }
                            Text(acc.serverUrl, color = TextMuted, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            acc.expDate?.let {
                                Text("Bitiş: ${TextUtil.formatUnixDate(it)}", color = TextSecondary, fontSize = 11.sp)
                            }
                        }
                        IconButton(onClick = { onRequestDeleteAccount(acc) }) {
                            Icon(Icons.Default.Delete, "Hesabı Sil", tint = AccentRed, modifier = Modifier.size(20.dp))
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = onAddAccount,
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Default.Add, null, tint = AccentCyan, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Hesap Ekle", color = TextPrimary, fontSize = 12.5.sp)
                    }
                    Button(
                        onClick = onSyncCatalog,
                        enabled = !state.isSyncing,
                        colors = ButtonDefaults.buttonColors(containerColor = AccentCyan, contentColor = BgRoot),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Default.Refresh, null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("Listeyi Yenile", fontWeight = FontWeight.Bold, fontSize = 12.5.sp)
                    }
                }

                if (state.isSyncing) {
                    Spacer(Modifier.height(10.dp))
                    LinearProgressIndicator(
                        progress = { state.syncFraction.coerceIn(0f, 1f) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(5.dp)
                            .clip(RoundedCornerShape(3.dp)),
                        color = AccentCyan,
                        trackColor = BgRoot,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(state.syncMessage, color = TextSecondary, fontSize = 11.5.sp)
                }
            }
        }

        // Playback Preferences
        item(key = "playback") {
            SettingsCard(title = "Oynatıcı ve Akış Ayarları") {
                Text("Canlı Yayın Formatı", color = TextSecondary, fontSize = 12.sp)
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    LiveFormat.entries.forEach { fmt ->
                        val selected = settings.liveFormat == fmt
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .clip(RoundedCornerShape(9.dp))
                                .background(if (selected) Color(0x2B38BDF8) else BgRoot)
                                .border(
                                    1.dp,
                                    if (selected) AccentCyan else BorderSubtle,
                                    RoundedCornerShape(9.dp),
                                )
                                .clickable { onUpdateSettings { it.copy(liveFormat = fmt) } }
                                .padding(horizontal = 10.dp, vertical = 9.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = fmt.labelTr,
                                color = if (selected) AccentCyan else TextSecondary,
                                fontSize = 12.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }

                Spacer(Modifier.height(12.dp))
                Text("HTTP User-Agent", color = TextSecondary, fontSize = 12.sp)
                Spacer(Modifier.height(6.dp))
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    userAgents.forEach { ua ->
                        val selected = settings.userAgent == ua
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(8.dp))
                                .background(if (selected) Color(0x2838BDF8) else BgRoot)
                                .border(
                                    1.dp,
                                    if (selected) AccentCyan else BorderSubtle,
                                    RoundedCornerShape(8.dp),
                                )
                                .clickable { onUpdateSettings { it.copy(userAgent = ua) } }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = ua,
                                color = if (selected) AccentCyan else TextSecondary,
                                fontSize = 12.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                            )
                        }
                    }
                }

                Spacer(Modifier.height(12.dp))
                SettingSwitchRow(
                    title = "+18 / Yetişkin İçerikleri Gizle",
                    subtitle = "Canlı, film ve dizi listelerinde yetişkin kategorileri filtreler",
                    checked = settings.hideAdult,
                    onCheckedChange = { v -> onUpdateSettings { it.copy(hideAdult = v) } },
                )
                SettingSwitchRow(
                    title = "Kaldığı Yerden Devam Et",
                    subtitle = "Film ve dizileri son bırakılan saniyeden başlatır",
                    checked = settings.autoResume,
                    onCheckedChange = { v -> onUpdateSettings { it.copy(autoResume = v) } },
                )
                SettingSwitchRow(
                    title = "Donanım Video Çözücü (MediaCodec)",
                    subtitle = "Samsung GPU video çözme + FFmpeg DTS/AC3 ses desteği",
                    checked = settings.preferHardwareDecoder,
                    onCheckedChange = { v -> onUpdateSettings { it.copy(preferHardwareDecoder = v) } },
                )
            }
        }

        // About Card
        item(key = "about") {
            SettingsCard(title = "Hakkında") {
                Text("Kovan IPTV Mobile v1.1.0", color = TextPrimary, fontSize = 14.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "Media3 ExoPlayer + Jellyfin FFmpeg Ses Çözücü (DTS/DTS-HD/AC3/EAC3) + ARM64 Donanım Hızlandırma + Dikey/Yatay Adaptif Arayüz + SQLite WAL.",
                    color = TextSecondary,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                )
            }
        }
    }
}

@Composable
private fun SettingsCard(
    title: String,
    content: @Composable () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(BgSurface)
            .border(1.dp, BorderSubtle, RoundedCornerShape(14.dp))
            .padding(14.dp),
    ) {
        Text(
            text = title,
            color = AccentCyan,
            fontSize = 13.5.sp,
            fontWeight = FontWeight.Bold,
        )
        Spacer(Modifier.height(10.dp))
        content()
    }
}

@Composable
private fun SettingSwitchRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = TextPrimary, fontSize = 13.5.sp, fontWeight = FontWeight.Medium)
            Text(subtitle, color = TextMuted, fontSize = 11.5.sp)
        }
        Spacer(Modifier.width(10.dp))
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = BgRoot,
                checkedTrackColor = AccentCyan,
            ),
        )
    }
}
