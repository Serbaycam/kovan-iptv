package tr.kovan.iptv.ui.viewmodel

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tr.kovan.iptv.KovanApplication
import tr.kovan.iptv.data.api.XtreamClient
import tr.kovan.iptv.data.db.KovanDatabase
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.model.AppSettings
import tr.kovan.iptv.data.model.Category
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.EpgEntry
import tr.kovan.iptv.data.model.Episode
import tr.kovan.iptv.data.model.FavoriteEntry
import tr.kovan.iptv.data.model.LiveFormat
import tr.kovan.iptv.data.model.LiveStream
import tr.kovan.iptv.data.model.PlayLaunchPayload
import tr.kovan.iptv.data.model.SeriesDetails
import tr.kovan.iptv.data.model.SeriesItem
import tr.kovan.iptv.data.model.SortOrder
import tr.kovan.iptv.data.model.VodDetails
import tr.kovan.iptv.data.model.VodStream
import tr.kovan.iptv.data.model.WatchHistoryEntry
import tr.kovan.iptv.data.util.TextUtil

data class KovanUiState(
    val initialized: Boolean = false,
    val activeAccount: Account? = null,
    val savedAccounts: List<Account> = emptyList(),
    val showAddAccount: Boolean = false,
    val settings: AppSettings = AppSettings(),
    val counts: KovanDatabase.CatalogCounts = KovanDatabase.CatalogCounts(0, 0, 0),

    val isSyncing: Boolean = false,
    val syncMessage: String = "",
    val syncFraction: Float = 0f,
    val loginError: String? = null,
    val toastMessage: String? = null,

    // Home dashboard collections
    val continueWatching: List<WatchHistoryEntry> = emptyList(),
    val recentLive: List<WatchHistoryEntry> = emptyList(),
    val allHistory: List<WatchHistoryEntry> = emptyList(),
    val favorites: List<FavoriteEntry> = emptyList(),
    val favoriteKeys: Set<Pair<ContentKind, Long>> = emptySet(),
    val homeRecentMovies: List<VodStream> = emptyList(),
    val homeRecentSeries: List<SeriesItem> = emptyList(),

    // Live TV
    val liveCategories: List<Category> = emptyList(),
    val liveCategoryCounts: Map<String, Int> = emptyMap(),
    val selectedLiveCat: String = "",
    val liveSearch: String = "",
    val liveChannels: List<LiveStream> = emptyList(),
    val epgSheetChannel: LiveStream? = null,
    val epgEntries: List<EpgEntry> = emptyList(),
    val loadingEpg: Boolean = false,

    // Movies
    val vodCategories: List<Category> = emptyList(),
    val vodCategoryCounts: Map<String, Int> = emptyMap(),
    val selectedVodCat: String = "",
    val vodSearch: String = "",
    val vodSort: SortOrder = SortOrder.RECENTLY_ADDED,
    val vodList: List<VodStream> = emptyList(),
    val openVod: VodStream? = null,
    val openVodDetails: VodDetails? = null,
    val openVodHistory: WatchHistoryEntry? = null,
    val loadingVodDetails: Boolean = false,

    // Series
    val seriesCategories: List<Category> = emptyList(),
    val seriesCategoryCounts: Map<String, Int> = emptyMap(),
    val selectedSeriesCat: String = "",
    val seriesSearch: String = "",
    val seriesSort: SortOrder = SortOrder.RECENTLY_ADDED,
    val seriesList: List<SeriesItem> = emptyList(),
    val openSeries: SeriesItem? = null,
    val openSeriesDetails: SeriesDetails? = null,
    val openSeriesProgress: Map<Long, WatchHistoryEntry> = emptyMap(),
    val loadingSeriesDetails: Boolean = false,
)

class KovanViewModel(app: Application) : AndroidViewModel(app) {

    private val db: KovanDatabase = (app as KovanApplication).db
    private val _state = MutableStateFlow(KovanUiState())
    val state: StateFlow<KovanUiState> = _state.asStateFlow()

    private var liveQueryJob: Job? = null
    private var vodQueryJob: Job? = null
    private var seriesQueryJob: Job? = null

    init {
        loadInitialState()
    }

    private fun loadInitialState() {
        viewModelScope.launch(Dispatchers.IO) {
            val settings = db.loadSettings()
            val accounts = db.listAccounts()
            val active = db.getActiveAccount()
            _state.update {
                it.copy(
                    initialized = true,
                    settings = settings,
                    savedAccounts = accounts,
                    activeAccount = active,
                )
            }
            if (active != null) {
                loadAccountData(active, checkStaleSync = true)
            }
        }
    }

    fun refreshHistoryAndFavorites() {
        val acc = _state.value.activeAccount ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val favs = db.listFavorites(acc.id)
            val cont = db.listContinueWatching(acc.id, 20)
            val recLive = db.listWatchHistory(acc.id, ContentKind.LIVE, 24)
            val allHist = db.listWatchHistory(acc.id, null, 100)
            _state.update {
                it.copy(
                    favorites = favs,
                    favoriteKeys = favs.map { f -> f.kind to f.itemId }.toSet(),
                    continueWatching = cont,
                    recentLive = recLive,
                    allHistory = allHist,
                )
            }
            _state.value.openSeries?.let { ser ->
                val epMap = db.episodeProgressMap(acc.id, ser.seriesId)
                _state.update { it.copy(openSeriesProgress = epMap) }
            }
            _state.value.openVod?.let { vod ->
                val hist = db.getWatchHistoryItem(acc.id, ContentKind.VOD, vod.streamId)
                _state.update { it.copy(openVodHistory = hist) }
            }
        }
    }

    private suspend fun loadAccountData(account: Account, checkStaleSync: Boolean) {
        val settings = _state.value.settings
        val counts = db.getCatalogCounts(account.id)
        val liveCats = db.loadCategories(account.id, ContentKind.LIVE)
        val vodCats = db.loadCategories(account.id, ContentKind.VOD)
        val seriesCats = db.loadCategories(account.id, ContentKind.SERIES)
        val liveCatCounts = db.loadCategoryCounts(account.id, ContentKind.LIVE, settings.hideAdult)
        val vodCatCounts = db.loadCategoryCounts(account.id, ContentKind.VOD, settings.hideAdult)
        val seriesCatCounts = db.loadCategoryCounts(account.id, ContentKind.SERIES, settings.hideAdult)
        val favs = db.listFavorites(account.id)
        val cont = db.listContinueWatching(account.id, 20)
        val recLive = db.listWatchHistory(account.id, ContentKind.LIVE, 24)
        val allHist = db.listWatchHistory(account.id, null, 100)
        val liveList = db.queryLiveStreams(account.id, "", "", settings.hideAdult, limit = 600)
        val vodList = db.queryVodStreams(account.id, "", "", SortOrder.RECENTLY_ADDED, settings.hideAdult, limit = 360)
        val serList = db.querySeriesItems(account.id, "", "", SortOrder.RECENTLY_ADDED, settings.hideAdult, limit = 360)

        _state.update {
            it.copy(
                activeAccount = account,
                savedAccounts = db.listAccounts(),
                showAddAccount = false,
                counts = counts,
                liveCategories = liveCats,
                liveCategoryCounts = liveCatCounts,
                vodCategories = vodCats,
                vodCategoryCounts = vodCatCounts,
                seriesCategories = seriesCats,
                seriesCategoryCounts = seriesCatCounts,
                selectedLiveCat = "",
                selectedVodCat = "",
                selectedSeriesCat = "",
                liveSearch = "",
                vodSearch = "",
                seriesSearch = "",
                liveChannels = liveList,
                vodList = vodList,
                seriesList = serList,
                homeRecentMovies = vodList.take(16),
                homeRecentSeries = serList.take(16),
                favorites = favs,
                favoriteKeys = favs.map { f -> f.kind to f.itemId }.toSet(),
                continueWatching = cont,
                recentLive = recLive,
                allHistory = allHist,
            )
        }

        if (checkStaleSync) {
            val nowSec = System.currentTimeMillis() / 1000L
            val syncInterval = settings.autoSyncHours.coerceAtLeast(1) * 3600L
            val isEmpty = counts.live == 0 && counts.vod == 0 && counts.series == 0
            val isStale = account.lastSyncAt == null || (nowSec - account.lastSyncAt > syncInterval)
            if (isEmpty || isStale) {
                syncCatalog()
            } else {
                silentCheckAccount(account)
            }
        }
    }

    private fun silentCheckAccount(account: Account) {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                val client = XtreamClient(_state.value.settings.userAgent)
                val fresh = client.authenticate(account)
                val saved = db.upsertAccount(fresh, makeActive = true)
                _state.update { it.copy(activeAccount = saved, savedAccounts = db.listAccounts()) }
            }
        }
    }

    fun loginAndSync(profileName: String, serverUrl: String, username: String, password: String) {
        if (_state.value.isSyncing) return
        viewModelScope.launch(Dispatchers.IO) {
            _state.update {
                it.copy(
                    isSyncing = true,
                    loginError = null,
                    syncMessage = "Sunucuya bağlanılıyor ve hesap doğrulanıyor...",
                    syncFraction = 0.08f,
                )
            }
            try {
                val client = XtreamClient(_state.value.settings.userAgent)
                val draft = Account(
                    name = profileName.trim().ifEmpty { "IPTV Hesabım" },
                    serverUrl = TextUtil.normalizeServerUrl(serverUrl),
                    username = username.trim(),
                    password = password.trim(),
                )
                val authed = client.authenticate(draft)
                val saved = db.upsertAccount(authed, makeActive = true)
                val snap = client.fetchFullCatalog(saved) { prog ->
                    _state.update {
                        it.copy(syncMessage = prog.message, syncFraction = prog.fraction)
                    }
                }
                val syncedAt = db.replaceCatalog(saved.id, snap)
                val finalAcc = saved.copy(lastSyncAt = syncedAt)
                _state.update {
                    it.copy(
                        isSyncing = false,
                        syncMessage = "",
                        syncFraction = 1f,
                        toastMessage = "Hoş geldiniz! ${snap.liveStreams.size} kanal, ${snap.vodStreams.size} film, ${snap.seriesItems.size} dizi yüklendi.",
                    )
                }
                loadAccountData(finalAcc, checkStaleSync = false)
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSyncing = false,
                        syncMessage = "",
                        loginError = e.message ?: "Giriş başarısız oldu.",
                    )
                }
            }
        }
    }

    fun syncCatalog() {
        val acc = _state.value.activeAccount ?: return
        if (_state.value.isSyncing) return
        viewModelScope.launch(Dispatchers.IO) {
            _state.update {
                it.copy(
                    isSyncing = true,
                    syncMessage = "Liste güncelleniyor...",
                    syncFraction = 0.1f,
                )
            }
            try {
                val client = XtreamClient(_state.value.settings.userAgent)
                val freshAcc = runCatching { db.upsertAccount(client.authenticate(acc), makeActive = true) }
                    .getOrDefault(acc)
                val snap = client.fetchFullCatalog(freshAcc) { prog ->
                    _state.update { it.copy(syncMessage = prog.message, syncFraction = prog.fraction) }
                }
                val syncedAt = db.replaceCatalog(freshAcc.id, snap)
                _state.update {
                    it.copy(
                        isSyncing = false,
                        syncMessage = "",
                        toastMessage = "Katalog güncellendi (${snap.liveStreams.size} kanal, ${snap.vodStreams.size} film, ${snap.seriesItems.size} dizi).",
                    )
                }
                loadAccountData(freshAcc.copy(lastSyncAt = syncedAt), checkStaleSync = false)
            } catch (e: Exception) {
                _state.update {
                    it.copy(
                        isSyncing = false,
                        syncMessage = "",
                        toastMessage = "Güncelleme hatası: ${e.message}",
                    )
                }
            }
        }
    }

    fun switchAccount(accountId: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            db.setActiveAccount(accountId)
            val acc = db.getActiveAccount() ?: return@launch
            loadAccountData(acc, checkStaleSync = true)
        }
    }

    fun deleteAccount(accountId: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            db.deleteAccount(accountId)
            val remaining = db.listAccounts()
            val next = db.getActiveAccount()
            if (next != null) {
                loadAccountData(next, checkStaleSync = false)
            } else {
                _state.update {
                    it.copy(
                        activeAccount = null,
                        savedAccounts = remaining,
                        showAddAccount = false,
                    )
                }
            }
        }
    }

    fun setShowAddAccount(show: Boolean) {
        _state.update { it.copy(showAddAccount = show, loginError = null) }
    }

    fun consumeToast() {
        _state.update { it.copy(toastMessage = null) }
    }

    // =========================================================================
    // Live TV Filtering & EPG
    // =========================================================================

    fun selectLiveCategory(catId: String) {
        _state.update { it.copy(selectedLiveCat = catId) }
        requeryLive()
    }

    fun updateLiveSearch(q: String) {
        _state.update { it.copy(liveSearch = q) }
        requeryLive()
    }

    private fun requeryLive() {
        val st = _state.value
        val acc = st.activeAccount ?: return
        liveQueryJob?.cancel()
        liveQueryJob = viewModelScope.launch(Dispatchers.IO) {
            val norm = TextUtil.normalizeSearchText(st.liveSearch)
            val rows = db.queryLiveStreams(acc.id, st.selectedLiveCat, norm, st.settings.hideAdult, limit = 800)
            _state.update { it.copy(liveChannels = rows) }
        }
    }

    fun openChannelEpg(channel: LiveStream) {
        val acc = _state.value.activeAccount ?: return
        _state.update { it.copy(epgSheetChannel = channel, epgEntries = emptyList(), loadingEpg = true) }
        viewModelScope.launch(Dispatchers.IO) {
            val entries = runCatching {
                XtreamClient(_state.value.settings.userAgent).fetchShortEpg(acc, channel.streamId, 12)
            }.getOrDefault(emptyList())
            _state.update {
                if (it.epgSheetChannel?.streamId == channel.streamId) {
                    it.copy(epgEntries = entries, loadingEpg = false)
                } else {
                    it
                }
            }
        }
    }

    fun closeChannelEpg() {
        _state.update { it.copy(epgSheetChannel = null) }
    }

    // =========================================================================
    // Movies Filtering & Details
    // =========================================================================

    fun selectVodCategory(catId: String) {
        _state.update { it.copy(selectedVodCat = catId) }
        requeryVod()
    }

    fun updateVodSearch(q: String) {
        _state.update { it.copy(vodSearch = q) }
        requeryVod()
    }

    fun updateVodSort(sort: SortOrder) {
        _state.update { it.copy(vodSort = sort) }
        requeryVod()
    }

    private fun requeryVod() {
        val st = _state.value
        val acc = st.activeAccount ?: return
        vodQueryJob?.cancel()
        vodQueryJob = viewModelScope.launch(Dispatchers.IO) {
            val norm = TextUtil.normalizeSearchText(st.vodSearch)
            val rows = db.queryVodStreams(acc.id, st.selectedVodCat, norm, st.vodSort, st.settings.hideAdult, limit = 300)
            _state.update { it.copy(vodList = rows) }
        }
    }

    fun openVodDetail(vod: VodStream) {
        val acc = _state.value.activeAccount ?: return
        _state.update {
            it.copy(
                openVod = vod,
                openVodDetails = null,
                openVodHistory = null,
                loadingVodDetails = true,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            val hist = db.getWatchHistoryItem(acc.id, ContentKind.VOD, vod.streamId)
            _state.update { it.copy(openVodHistory = hist) }
            val details = runCatching {
                XtreamClient(_state.value.settings.userAgent).fetchVodInfo(acc, vod.streamId)
            }.getOrNull()
            _state.update {
                if (it.openVod?.streamId == vod.streamId) {
                    it.copy(openVodDetails = details, loadingVodDetails = false)
                } else {
                    it
                }
            }
        }
    }

    fun closeVodDetail() {
        _state.update { it.copy(openVod = null, openVodDetails = null) }
    }

    // =========================================================================
    // Series Filtering & Details
    // =========================================================================

    fun selectSeriesCategory(catId: String) {
        _state.update { it.copy(selectedSeriesCat = catId) }
        requerySeries()
    }

    fun updateSeriesSearch(q: String) {
        _state.update { it.copy(seriesSearch = q) }
        requerySeries()
    }

    fun updateSeriesSort(sort: SortOrder) {
        _state.update { it.copy(seriesSort = sort) }
        requerySeries()
    }

    private fun requerySeries() {
        val st = _state.value
        val acc = st.activeAccount ?: return
        seriesQueryJob?.cancel()
        seriesQueryJob = viewModelScope.launch(Dispatchers.IO) {
            val norm = TextUtil.normalizeSearchText(st.seriesSearch)
            val rows = db.querySeriesItems(acc.id, st.selectedSeriesCat, norm, st.seriesSort, st.settings.hideAdult, limit = 300)
            _state.update { it.copy(seriesList = rows) }
        }
    }

    fun openSeriesDetail(series: SeriesItem) {
        val acc = _state.value.activeAccount ?: return
        _state.update {
            it.copy(
                openSeries = series,
                openSeriesDetails = null,
                openSeriesProgress = emptyMap(),
                loadingSeriesDetails = true,
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            val epMap = db.episodeProgressMap(acc.id, series.seriesId)
            val cached = db.loadSeriesDetailsCache(acc.id, series.seriesId)
            _state.update {
                it.copy(
                    openSeriesProgress = epMap,
                    openSeriesDetails = cached,
                    loadingSeriesDetails = cached == null,
                )
            }
            val fresh = runCatching {
                XtreamClient(_state.value.settings.userAgent).fetchSeriesInfo(acc, series.seriesId)
            }.getOrNull()
            if (fresh != null) {
                db.saveSeriesDetailsCache(acc.id, fresh)
                _state.update {
                    if (it.openSeries?.seriesId == series.seriesId) {
                        it.copy(openSeriesDetails = fresh, loadingSeriesDetails = false)
                    } else {
                        it
                    }
                }
            } else {
                _state.update { it.copy(loadingSeriesDetails = false) }
            }
        }
    }

    fun closeSeriesDetail() {
        _state.update { it.copy(openSeries = null, openSeriesDetails = null) }
    }

    // =========================================================================
    // Playback Payload Builders
    // =========================================================================

    fun buildLivePayload(ch: LiveStream): PlayLaunchPayload? {
        val acc = _state.value.activeAccount ?: return null
        val settings = _state.value.settings
        val primary = settings.liveFormat
        val fallback = if (primary == LiveFormat.TS) LiveFormat.HLS else LiveFormat.TS
        return PlayLaunchPayload(
            accountId = acc.id,
            kind = ContentKind.LIVE,
            itemId = ch.streamId,
            title = ch.name,
            subtitle = _state.value.liveCategories.firstOrNull { it.categoryId == ch.categoryId }?.categoryName.orEmpty(),
            posterUrl = ch.streamIcon,
            streamUrl = XtreamClient.liveStreamUrl(acc, ch.streamId, primary),
            fallbackUrl = XtreamClient.liveStreamUrl(acc, ch.streamId, fallback),
            containerExt = primary.ext,
            userAgent = settings.userAgent,
        )
    }

    fun buildTimeshiftPayload(ch: LiveStream, epg: EpgEntry): PlayLaunchPayload? {
        val acc = _state.value.activeAccount ?: return null
        val durMins = ((epg.stopTs - epg.startTs) / 60L).coerceAtLeast(5L)
        return PlayLaunchPayload(
            accountId = acc.id,
            kind = ContentKind.VOD,
            itemId = ch.streamId,
            title = "${epg.title} (Arşiv)",
            subtitle = "${ch.name} • ${TextUtil.formatUnixHm(epg.startTs)}",
            posterUrl = ch.streamIcon,
            streamUrl = XtreamClient.timeshiftStreamUrl(acc, ch.streamId, epg.startTs, durMins),
            containerExt = "ts",
            knownDurationSecs = (durMins * 60L).toDouble(),
            userAgent = _state.value.settings.userAgent,
        )
    }

    fun buildVodPayload(vod: VodStream, details: VodDetails?, startSecs: Double): PlayLaunchPayload? {
        val acc = _state.value.activeAccount ?: return null
        val ext = details?.containerExtension?.ifBlank { vod.containerExtension } ?: vod.containerExtension
        return PlayLaunchPayload(
            accountId = acc.id,
            kind = ContentKind.VOD,
            itemId = vod.streamId,
            title = vod.name,
            subtitle = vod.year ?: "Film",
            posterUrl = details?.posterUrl?.ifBlank { vod.streamIcon } ?: vod.streamIcon,
            streamUrl = XtreamClient.vodStreamUrl(acc, vod.streamId, ext),
            containerExt = ext,
            startSecs = startSecs,
            knownDurationSecs = details?.durationSecs ?: 0.0,
            userAgent = _state.value.settings.userAgent,
        )
    }

    fun buildEpisodePayload(series: SeriesItem, ep: Episode, startSecs: Double): PlayLaunchPayload? {
        val acc = _state.value.activeAccount ?: return null
        return PlayLaunchPayload(
            accountId = acc.id,
            kind = ContentKind.SERIES,
            itemId = ep.id,
            parentSeriesId = series.seriesId,
            seasonNum = ep.season,
            episodeNum = ep.episodeNum,
            title = "${series.name} — ${ep.title}",
            subtitle = "Sezon ${ep.season} • Bölüm ${ep.episodeNum}",
            posterUrl = ep.movieImage.ifBlank { series.cover },
            streamUrl = XtreamClient.seriesEpisodeUrl(acc, ep.id, ep.containerExtension),
            containerExt = ep.containerExtension,
            startSecs = startSecs,
            knownDurationSecs = ep.durationSecs,
            userAgent = _state.value.settings.userAgent,
        )
    }

    fun buildResumePayload(entry: WatchHistoryEntry): PlayLaunchPayload? {
        val acc = _state.value.activeAccount ?: return null
        val settings = _state.value.settings
        val start = if (entry.kind == ContentKind.LIVE || entry.completed) 0.0 else entry.positionSecs
        val fallback = if (entry.kind == ContentKind.LIVE) {
            val alt = if (settings.liveFormat == LiveFormat.TS) LiveFormat.HLS else LiveFormat.TS
            XtreamClient.liveStreamUrl(acc, entry.itemId, alt)
        } else {
            null
        }
        return PlayLaunchPayload(
            accountId = acc.id,
            kind = entry.kind,
            itemId = entry.itemId,
            parentSeriesId = entry.parentSeriesId,
            seasonNum = entry.seasonNum,
            episodeNum = entry.episodeNum,
            title = entry.title,
            subtitle = entry.subtitle,
            posterUrl = entry.posterUrl,
            streamUrl = entry.streamUrl,
            fallbackUrl = fallback,
            containerExt = entry.containerExt,
            startSecs = start,
            knownDurationSecs = entry.durationSecs,
            userAgent = settings.userAgent,
        )
    }

    // =========================================================================
    // Favorites, History & Settings Actions
    // =========================================================================

    fun toggleFavorite(kind: ContentKind, itemId: Long, title: String, posterUrl: String, catName: String) {
        val acc = _state.value.activeAccount ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val added = db.toggleFavorite(acc.id, kind, itemId, title, posterUrl, catName)
            val favs = db.listFavorites(acc.id)
            _state.update {
                it.copy(
                    favorites = favs,
                    favoriteKeys = favs.map { f -> f.kind to f.itemId }.toSet(),
                    toastMessage = if (added) "★ '$title' favorilere eklendi" else "'$title' favorilerden çıkarıldı",
                )
            }
        }
    }

    fun openFavorite(fav: FavoriteEntry, onPlayLive: (PlayLaunchPayload) -> Unit) {
        val acc = _state.value.activeAccount ?: return
        viewModelScope.launch(Dispatchers.IO) {
            when (fav.kind) {
                ContentKind.LIVE -> {
                    val ch = db.findLiveStreamById(acc.id, fav.itemId)
                    if (ch != null) {
                        val payload = buildLivePayload(ch)
                        if (payload != null) {
                            withContext(Dispatchers.Main) { onPlayLive(payload) }
                        }
                    }
                }
                ContentKind.VOD -> {
                    db.findVodById(acc.id, fav.itemId)?.let { openVodDetail(it) }
                }
                ContentKind.SERIES -> {
                    db.findSeriesById(acc.id, fav.itemId)?.let { openSeriesDetail(it) }
                }
            }
        }
    }

    fun removeHistoryItem(entry: WatchHistoryEntry) {
        viewModelScope.launch(Dispatchers.IO) {
            db.removeHistoryItem(entry.accountId, entry.kind, entry.itemId)
            refreshHistoryAndFavorites()
        }
    }

    fun clearHistory() {
        val acc = _state.value.activeAccount ?: return
        viewModelScope.launch(Dispatchers.IO) {
            db.clearWatchHistory(acc.id)
            refreshHistoryAndFavorites()
            _state.update { it.copy(toastMessage = "İzleme geçmişi temizlendi.") }
        }
    }

    fun updateSettings(transform: (AppSettings) -> AppSettings) {
        val prev = _state.value.settings
        val updated = transform(prev)
        _state.update { it.copy(settings = updated) }
        viewModelScope.launch(Dispatchers.IO) {
            db.saveSettings(updated)
            if (prev.hideAdult != updated.hideAdult) {
                _state.value.activeAccount?.let { acc ->
                    val liveCounts = db.loadCategoryCounts(acc.id, ContentKind.LIVE, updated.hideAdult)
                    val vodCounts = db.loadCategoryCounts(acc.id, ContentKind.VOD, updated.hideAdult)
                    val seriesCounts = db.loadCategoryCounts(acc.id, ContentKind.SERIES, updated.hideAdult)
                    _state.update {
                        it.copy(
                            liveCategoryCounts = liveCounts,
                            vodCategoryCounts = vodCounts,
                            seriesCategoryCounts = seriesCounts,
                        )
                    }
                }
            }
            requeryLive()
            requeryVod()
            requerySeries()
        }
    }
}
