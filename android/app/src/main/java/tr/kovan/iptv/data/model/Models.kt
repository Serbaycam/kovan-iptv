package tr.kovan.iptv.data.model

enum class ContentKind(val dbValue: String, val labelTr: String) {
    LIVE("live", "Canlı TV"),
    VOD("vod", "Film"),
    SERIES("series", "Dizi");

    companion object {
        fun fromDb(v: String?): ContentKind = when (v) {
            "vod" -> VOD
            "series" -> SERIES
            else -> LIVE
        }
    }
}

enum class LiveFormat(val ext: String, val labelTr: String) {
    TS("ts", "MPEG-TS (.ts - En Hızlı)"),
    HLS("m3u8", "HLS (.m3u8)");

    companion object {
        fun fromDb(v: String?): LiveFormat = if (v == "hls" || v == "m3u8") HLS else TS
    }
}

enum class SortOrder(val labelTr: String) {
    RECENTLY_ADDED("Son Eklenenler"),
    NAME_ASC("İsme Göre (A-Z)"),
    RATING_DESC("Puana Göre"),
    YEAR_DESC("Yıla Göre"),
}

data class Account(
    val id: Long = 0L,
    val name: String,
    val serverUrl: String,
    val username: String,
    val password: String,
    val isActive: Boolean = true,
    val expDate: Long? = null,
    val status: String = "Active",
    val maxConnections: Int = 1,
    val activeCons: Int = 0,
    val isTrial: Boolean = false,
    val serverTimezone: String = "",
    val lastSyncAt: Long? = null,
)

data class Category(
    val accountId: Long,
    val kind: ContentKind,
    val categoryId: String,
    val categoryName: String,
    val parentId: Long = 0L,
    val position: Int = 0,
)

data class LiveStream(
    val accountId: Long,
    val streamId: Long,
    val num: Long,
    val name: String,
    val searchKey: String,
    val categoryId: String,
    val streamIcon: String,
    val epgChannelId: String,
    val added: Long,
    val tvArchive: Boolean,
    val tvArchiveDuration: Long,
    val qualityBadge: String?,
    val isAdult: Boolean,
)

data class VodStream(
    val accountId: Long,
    val streamId: Long,
    val num: Long,
    val name: String,
    val searchKey: String,
    val categoryId: String,
    val streamIcon: String,
    val rating: String,
    val rating5Based: Double,
    val added: Long,
    val containerExtension: String,
    val qualityBadge: String?,
    val isAdult: Boolean,
    val year: String?,
)

data class VodDetails(
    val streamId: Long,
    val name: String = "",
    val plot: String = "",
    val cast: String = "",
    val director: String = "",
    val genre: String = "",
    val releaseDate: String = "",
    val duration: String = "",
    val durationSecs: Double = 0.0,
    val rating: String = "",
    val youtubeTrailer: String = "",
    val backdropUrl: String = "",
    val posterUrl: String = "",
    val containerExtension: String = "mp4",
)

data class SeriesItem(
    val accountId: Long,
    val seriesId: Long,
    val num: Long,
    val name: String,
    val searchKey: String,
    val categoryId: String,
    val cover: String,
    val plot: String,
    val cast: String,
    val director: String,
    val genre: String,
    val releaseDate: String,
    val lastModified: Long,
    val rating: String,
    val rating5Based: Double,
    val youtubeTrailer: String,
    val backdropUrl: String,
    val isAdult: Boolean,
)

data class Episode(
    val id: Long,
    val episodeNum: Int,
    val season: Int,
    val title: String,
    val containerExtension: String,
    val plot: String = "",
    val durationSecs: Double = 0.0,
    val durationStr: String = "",
    val movieImage: String = "",
    val rating: String = "",
)

data class SeriesDetails(
    val seriesId: Long,
    val name: String = "",
    val cover: String = "",
    val plot: String = "",
    val cast: String = "",
    val director: String = "",
    val genre: String = "",
    val releaseDate: String = "",
    val rating: String = "",
    val youtubeTrailer: String = "",
    val backdropUrl: String = "",
    val episodesBySeason: Map<Int, List<Episode>> = emptyMap(),
)

data class EpgEntry(
    val id: String,
    val title: String,
    val description: String,
    val startTs: Long,
    val stopTs: Long,
    val hasArchive: Boolean,
) {
    fun isNow(nowSec: Long): Boolean = nowSec in startTs until stopTs

    fun progress(nowSec: Long): Float? {
        if (stopTs <= startTs || nowSec < startTs || nowSec > stopTs) return null
        return ((nowSec - startTs).toFloat() / (stopTs - startTs).toFloat()).coerceIn(0f, 1f)
    }
}

data class WatchHistoryEntry(
    val accountId: Long,
    val kind: ContentKind,
    val itemId: Long,
    val parentSeriesId: Long? = null,
    val seasonNum: Int? = null,
    val episodeNum: Int? = null,
    val title: String,
    val subtitle: String = "",
    val posterUrl: String = "",
    val streamUrl: String = "",
    val containerExt: String = "mp4",
    val positionSecs: Double = 0.0,
    val durationSecs: Double = 0.0,
    val completed: Boolean = false,
    val watchCount: Int = 1,
    val lastWatchedAt: Long = System.currentTimeMillis() / 1000L,
) {
    val progressRatio: Float
        get() = if (durationSecs <= 1.0) 0f else (positionSecs / durationSecs).toFloat().coerceIn(0f, 1f)

    val remainingMins: Long
        get() = kotlin.math.ceil((durationSecs - positionSecs).coerceAtLeast(0.0) / 60.0).toLong()
}

data class FavoriteEntry(
    val accountId: Long,
    val kind: ContentKind,
    val itemId: Long,
    val title: String,
    val posterUrl: String,
    val categoryName: String,
    val addedAt: Long,
)

data class AppSettings(
    val liveFormat: LiveFormat = LiveFormat.TS,
    val userAgent: String = "VLC/3.0.20 LibVLC/3.0.20",
    val autoSyncHours: Int = 12,
    val hideAdult: Boolean = true,
    val autoResume: Boolean = true,
    val preferHardwareDecoder: Boolean = true,
)

data class CatalogSnapshot(
    val liveCategories: List<Category> = emptyList(),
    val vodCategories: List<Category> = emptyList(),
    val seriesCategories: List<Category> = emptyList(),
    val liveStreams: List<LiveStream> = emptyList(),
    val vodStreams: List<VodStream> = emptyList(),
    val seriesItems: List<SeriesItem> = emptyList(),
)

data class SyncProgress(
    val message: String,
    val fraction: Float,
)

data class PlayLaunchPayload(
    val accountId: Long,
    val kind: ContentKind,
    val itemId: Long,
    val parentSeriesId: Long? = null,
    val seasonNum: Int? = null,
    val episodeNum: Int? = null,
    val title: String,
    val subtitle: String,
    val posterUrl: String,
    val streamUrl: String,
    val fallbackUrl: String? = null,
    val containerExt: String = "mp4",
    val startSecs: Double = 0.0,
    val knownDurationSecs: Double = 0.0,
    val userAgent: String = "VLC/3.0.20 LibVLC/3.0.20",
)
