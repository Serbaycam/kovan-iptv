package tr.kovan.iptv.data.api

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.model.CatalogSnapshot
import tr.kovan.iptv.data.model.Category
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.EpgEntry
import tr.kovan.iptv.data.model.Episode
import tr.kovan.iptv.data.model.LiveFormat
import tr.kovan.iptv.data.model.LiveStream
import tr.kovan.iptv.data.model.SeriesDetails
import tr.kovan.iptv.data.model.SeriesItem
import tr.kovan.iptv.data.model.SyncProgress
import tr.kovan.iptv.data.model.VodDetails
import tr.kovan.iptv.data.model.VodStream
import tr.kovan.iptv.data.util.TextUtil
import java.io.BufferedReader
import java.io.IOException
import java.io.Reader
import java.io.StringReader
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.TimeUnit

class XtreamException(message: String) : Exception(message)

class XtreamClient(
    private val userAgent: String = "VLC/3.0.20 LibVLC/3.0.20",
) {
    private val http = OkHttpClient.Builder()
        .connectTimeout(12, TimeUnit.SECONDS)
        .readTimeout(90, TimeUnit.SECONDS)
        .followRedirects(true)
        .followSslRedirects(true)
        .build()

    private fun buildApiUrl(account: Account, extra: Map<String, String> = emptyMap()): String {
        val base = TextUtil.normalizeServerUrl(account.serverUrl)
        if (base.isEmpty()) throw XtreamException("Sunucu adresi boş olamaz.")
        val builder = "$base/player_api.php".toHttpUrlOrNull()?.newBuilder()
            ?: throw XtreamException("Geçersiz sunucu adresi: $base")
        builder.addQueryParameter("username", account.username)
        builder.addQueryParameter("password", account.password)
        for ((k, v) in extra) {
            builder.addQueryParameter(k, v)
        }
        return builder.build().toString()
    }

    private suspend fun <T> getStream(
        account: Account,
        extra: Map<String, String> = emptyMap(),
        parser: (Reader) -> T,
    ): T = withContext(Dispatchers.IO) {
        val url = buildApiUrl(account, extra)
        val req = Request.Builder()
            .url(url)
            .header("User-Agent", userAgent.ifBlank { "VLC/3.0.20 LibVLC/3.0.20" })
            .build()
        try {
            http.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    throw XtreamException("Sunucu hata döndürdü (HTTP ${resp.code})")
                }
                val body = resp.body ?: throw XtreamException("Sunucudan boş yanıt geldi.")
                BufferedReader(body.charStream(), 32 * 1024).use { reader ->
                    parser(reader)
                }
            }
        } catch (e: XtreamException) {
            throw e
        } catch (e: IOException) {
            throw XtreamException("Sunucuya bağlanılamadı: ${e.message ?: "Ağ hatası"}")
        }
    }

    suspend fun authenticate(account: Account): Account = getStream(account) { reader ->
        val raw = reader.readText().trim()
        val root = runCatching { JSONObject(raw) }.getOrNull()
            ?: throw XtreamException("Sunucudan geçersiz kimlik doğrulama yanıtı geldi.")
        val userInfo = root.optJSONObject("user_info")
            ?: throw XtreamException("Kullanıcı adı veya şifre hatalı.")
        val auth = optLongLoose(userInfo, "auth")
        if (auth == 0L) {
            throw XtreamException("Kullanıcı adı veya şifre hatalı.")
        }
        val status = optStrLoose(userInfo, "status").ifBlank { "Active" }
        val lower = status.lowercase(Locale.ROOT)
        if (lower == "expired" || lower == "banned" || lower == "disabled") {
            throw XtreamException("Hesap aktif değil (Durum: $status).")
        }
        val serverInfo = root.optJSONObject("server_info")
        val expDate = optNullableLongLoose(userInfo, "exp_date")
        account.copy(
            serverUrl = TextUtil.normalizeServerUrl(account.serverUrl),
            status = status,
            expDate = expDate,
            maxConnections = optLongLoose(userInfo, "max_connections", 1L).toInt().coerceAtLeast(1),
            activeCons = optLongLoose(userInfo, "active_cons", 0L).toInt().coerceAtLeast(0),
            isTrial = optBoolLoose(userInfo, "is_trial"),
            serverTimezone = if (serverInfo != null) optStrLoose(serverInfo, "timezone") else "",
        )
    }

    suspend fun fetchFullCatalog(
        account: Account,
        onProgress: (SyncProgress) -> Unit = {},
    ): CatalogSnapshot = coroutineScope {
        onProgress(SyncProgress("Kategoriler indiriliyor...", 0.12f))

        val liveCatsDef = async {
            getStream(account, mapOf("action" to "get_live_categories")) { r ->
                parseCategories(account.id, ContentKind.LIVE, r)
            }
        }
        val vodCatsDef = async {
            getStream(account, mapOf("action" to "get_vod_categories")) { r ->
                parseCategories(account.id, ContentKind.VOD, r)
            }
        }
        val seriesCatsDef = async {
            getStream(account, mapOf("action" to "get_series_categories")) { r ->
                parseCategories(account.id, ContentKind.SERIES, r)
            }
        }

        val liveCats = liveCatsDef.await()
        val vodCats = vodCatsDef.await()
        val seriesCats = seriesCatsDef.await()

        val adultLiveCats = liveCats.filter { TextUtil.isAdultName(it.categoryName) }.map { it.categoryId }.toSet()
        val adultVodCats = vodCats.filter { TextUtil.isAdultName(it.categoryName) }.map { it.categoryId }.toSet()
        val adultSeriesCats = seriesCats.filter { TextUtil.isAdultName(it.categoryName) }.map { it.categoryId }.toSet()

        onProgress(SyncProgress("Canlı TV ve Dizi listeleri indiriliyor...", 0.35f))

        val liveDef = async {
            getStream(account, mapOf("action" to "get_live_streams")) { r ->
                parseLiveStreams(account.id, r, adultLiveCats)
            }
        }
        val seriesDef = async {
            getStream(account, mapOf("action" to "get_series")) { r ->
                parseSeriesItems(account.id, r, adultSeriesCats)
            }
        }

        val liveStreams = liveDef.await()
        val seriesItems = seriesDef.await()

        onProgress(SyncProgress("Film arşivi indiriliyor...", 0.62f))
        val vodStreams = getStream(account, mapOf("action" to "get_vod_streams")) { r ->
            parseVodStreams(account.id, r, adultVodCats)
        }

        onProgress(SyncProgress("Veritabanına kaydediliyor...", 0.90f))

        CatalogSnapshot(
            liveCategories = liveCats,
            vodCategories = vodCats,
            seriesCategories = seriesCats,
            liveStreams = liveStreams,
            vodStreams = vodStreams,
            seriesItems = seriesItems,
        )
    }

    suspend fun fetchVodInfo(account: Account, vodId: Long): VodDetails =
        getStream(account, mapOf("action" to "get_vod_info", "vod_id" to vodId.toString())) { r ->
            parseVodInfo(vodId, r.readText())
        }

    suspend fun fetchSeriesInfo(account: Account, seriesId: Long): SeriesDetails =
        getStream(account, mapOf("action" to "get_series_info", "series_id" to seriesId.toString())) { r ->
            parseSeriesInfo(seriesId, r.readText())
        }

    suspend fun fetchShortEpg(account: Account, streamId: Long, limit: Int = 12): List<EpgEntry> =
        getStream(
            account,
            mapOf(
                "action" to "get_short_epg",
                "stream_id" to streamId.toString(),
                "limit" to limit.toString(),
            ),
        ) { r ->
            parseShortEpg(r.readText())
        }

    companion object {
        fun liveStreamUrl(account: Account, streamId: Long, format: LiveFormat): String {
            val base = TextUtil.normalizeServerUrl(account.serverUrl)
            return "$base/live/${account.username}/${account.password}/$streamId.${format.ext}"
        }

        fun timeshiftStreamUrl(account: Account, streamId: Long, startUtcSec: Long, durationMins: Long): String {
            val base = TextUtil.normalizeServerUrl(account.serverUrl)
            val fmt = SimpleDateFormat("yyyy-MM-dd:HH-mm", Locale.US).apply {
                timeZone = TimeZone.getTimeZone("UTC")
            }
            val startStr = fmt.format(Date(startUtcSec * 1000L))
            val dur = durationMins.coerceAtLeast(1L)
            return "$base/timeshift/${account.username}/${account.password}/$dur/$startStr/$streamId.ts"
        }

        fun vodStreamUrl(account: Account, streamId: Long, ext: String): String {
            val base = TextUtil.normalizeServerUrl(account.serverUrl)
            val cleanExt = ext.trim().trimStart('.').ifEmpty { "mp4" }
            return "$base/movie/${account.username}/${account.password}/$streamId.$cleanExt"
        }

        fun seriesEpisodeUrl(account: Account, episodeId: Long, ext: String): String {
            val base = TextUtil.normalizeServerUrl(account.serverUrl)
            val cleanExt = ext.trim().trimStart('.').ifEmpty { "mp4" }
            return "$base/series/${account.username}/${account.password}/$episodeId.$cleanExt"
        }

        // =====================================================================
        // Streaming Zero-OOM Parsers (handles 24MB+ 73,553 VODs smoothly on phone!)
        // =====================================================================

        fun parseCategories(accountId: Long, kind: ContentKind, rawJson: String): List<Category> =
            parseCategories(accountId, kind, StringReader(rawJson))

        fun parseCategories(accountId: Long, kind: ContentKind, reader: Reader): List<Category> {
            val out = ArrayList<Category>(64)
            var idx = 0
            streamObjectElements(reader) { obj ->
                val catId = optStrLoose(obj, "category_id")
                if (catId.isNotEmpty()) {
                    out.add(
                        Category(
                            accountId = accountId,
                            kind = kind,
                            categoryId = catId,
                            categoryName = optStrLoose(obj, "category_name").trim(),
                            parentId = optLongLoose(obj, "parent_id"),
                            position = idx++,
                        ),
                    )
                }
            }
            return out
        }

        fun parseLiveStreams(
            accountId: Long,
            rawJson: String,
            adultCats: Set<String>,
        ): List<LiveStream> = parseLiveStreams(accountId, StringReader(rawJson), adultCats)

        fun parseLiveStreams(
            accountId: Long,
            reader: Reader,
            adultCats: Set<String>,
        ): List<LiveStream> {
            val out = ArrayList<LiveStream>(2048)
            streamObjectElements(reader) { obj ->
                val id = optLongLoose(obj, "stream_id")
                if (id <= 0L) return@streamObjectElements
                val name = optStrLoose(obj, "name").trim()
                val catId = optStrLoose(obj, "category_id")
                val adult = optBoolLoose(obj, "is_adult") || TextUtil.isAdultName(name) || catId in adultCats
                out.add(
                    LiveStream(
                        accountId = accountId,
                        streamId = id,
                        num = optLongLoose(obj, "num"),
                        name = name,
                        searchKey = TextUtil.normalizeSearchText(name),
                        categoryId = catId,
                        streamIcon = optStrLoose(obj, "stream_icon").trim(),
                        epgChannelId = optStrLoose(obj, "epg_channel_id").trim(),
                        added = optLongLoose(obj, "added"),
                        tvArchive = optBoolLoose(obj, "tv_archive"),
                        tvArchiveDuration = optLongLoose(obj, "tv_archive_duration"),
                        qualityBadge = TextUtil.detectQualityBadge(name),
                        isAdult = adult,
                    ),
                )
            }
            return out
        }

        fun parseVodStreams(
            accountId: Long,
            rawJson: String,
            adultCats: Set<String>,
        ): List<VodStream> = parseVodStreams(accountId, StringReader(rawJson), adultCats)

        fun parseVodStreams(
            accountId: Long,
            reader: Reader,
            adultCats: Set<String>,
        ): List<VodStream> {
            val out = ArrayList<VodStream>(4096)
            streamObjectElements(reader) { obj ->
                val id = optLongLoose(obj, "stream_id")
                if (id <= 0L) return@streamObjectElements
                val name = optStrLoose(obj, "name").trim()
                val catId = optStrLoose(obj, "category_id")
                val adult = optBoolLoose(obj, "is_adult") || TextUtil.isAdultName(name) || catId in adultCats
                val ext = optStrLoose(obj, "container_extension").trim().ifEmpty { "mp4" }
                out.add(
                    VodStream(
                        accountId = accountId,
                        streamId = id,
                        num = optLongLoose(obj, "num"),
                        name = name,
                        searchKey = TextUtil.normalizeSearchText(name),
                        categoryId = catId,
                        streamIcon = optStrLoose(obj, "stream_icon").trim(),
                        rating = optStrLoose(obj, "rating").trim(),
                        rating5Based = optDoubleLoose(obj, "rating_5based"),
                        added = optLongLoose(obj, "added"),
                        containerExtension = ext,
                        qualityBadge = TextUtil.detectQualityBadge(name),
                        isAdult = adult,
                        year = TextUtil.extractYear(name),
                    ),
                )
            }
            return out
        }

        fun parseSeriesItems(
            accountId: Long,
            rawJson: String,
            adultCats: Set<String>,
        ): List<SeriesItem> = parseSeriesItems(accountId, StringReader(rawJson), adultCats)

        fun parseSeriesItems(
            accountId: Long,
            reader: Reader,
            adultCats: Set<String>,
        ): List<SeriesItem> {
            val out = ArrayList<SeriesItem>(2048)
            streamObjectElements(reader) { obj ->
                val id = optLongLoose(obj, "series_id")
                if (id <= 0L) return@streamObjectElements
                val name = TextUtil.firstNonEmpty(optStrLoose(obj, "name"), optStrLoose(obj, "title"))
                val catId = optStrLoose(obj, "category_id")
                val adult = TextUtil.isAdultName(name) || catId in adultCats
                // Handles simultaneous XUI.ONE release_date + releaseDate + releasedate + year safely!
                val releaseDate = TextUtil.firstNonEmpty(
                    optStrLoose(obj, "release_date"),
                    optStrLoose(obj, "releaseDate"),
                    optStrLoose(obj, "releasedate"),
                    optStrLoose(obj, "year"),
                )
                out.add(
                    SeriesItem(
                        accountId = accountId,
                        seriesId = id,
                        num = optLongLoose(obj, "num"),
                        name = name,
                        searchKey = TextUtil.normalizeSearchText(name),
                        categoryId = catId,
                        cover = optStrLoose(obj, "cover").trim(),
                        plot = optStrLoose(obj, "plot").trim(),
                        cast = optStrLoose(obj, "cast").trim(),
                        director = optStrLoose(obj, "director").trim(),
                        genre = optStrLoose(obj, "genre").trim(),
                        releaseDate = releaseDate,
                        lastModified = optLongLoose(obj, "last_modified"),
                        rating = optStrLoose(obj, "rating").trim(),
                        rating5Based = optDoubleLoose(obj, "rating_5based"),
                        youtubeTrailer = optStrLoose(obj, "youtube_trailer").trim(),
                        backdropUrl = optFirstBackdrop(obj),
                        isAdult = adult,
                    ),
                )
            }
            return out
        }

        fun parseVodInfo(vodId: Long, rawJson: String): VodDetails {
            val root = runCatching { JSONObject(rawJson.trim()) }.getOrNull() ?: return VodDetails(vodId)
            val info = root.optJSONObject("info")
            val movieData = root.optJSONObject("movie_data")

            val name = TextUtil.firstNonEmpty(
                info?.let { optStrLoose(it, "name") },
                movieData?.let { optStrLoose(it, "name") },
            )
            val plot = TextUtil.firstNonEmpty(
                info?.let { optStrLoose(it, "plot") },
                info?.let { optStrLoose(it, "description") },
            )
            val cast = TextUtil.firstNonEmpty(
                info?.let { optStrLoose(it, "cast") },
                info?.let { optStrLoose(it, "actors") },
            )
            val poster = TextUtil.firstNonEmpty(
                info?.let { optStrLoose(it, "cover_big") },
                info?.let { optStrLoose(it, "movie_image") },
            )
            val durationStr = info?.let { optStrLoose(it, "duration") }.orEmpty()
            val durationSecs = info?.let { optDoubleLoose(it, "duration_secs") }
                ?.takeIf { it > 0.0 }
                ?: TextUtil.parseDurationSecs(durationStr)
            val releaseDate = TextUtil.firstNonEmpty(
                info?.let { optStrLoose(it, "release_date") },
                info?.let { optStrLoose(it, "releaseDate") },
                info?.let { optStrLoose(it, "releasedate") },
            )
            val ext = movieData?.let { optStrLoose(it, "container_extension") }
                ?.trim()
                ?.ifEmpty { "mp4" }
                ?: "mp4"

            return VodDetails(
                streamId = vodId,
                name = name,
                plot = plot,
                cast = cast,
                director = info?.let { optStrLoose(it, "director") }.orEmpty().trim(),
                genre = info?.let { optStrLoose(it, "genre") }.orEmpty().trim(),
                releaseDate = releaseDate,
                duration = durationStr,
                durationSecs = durationSecs,
                rating = info?.let { optStrLoose(it, "rating") }.orEmpty().trim(),
                youtubeTrailer = info?.let { optStrLoose(it, "youtube_trailer") }.orEmpty().trim(),
                backdropUrl = info?.let { optFirstBackdrop(it) }.orEmpty(),
                posterUrl = poster,
                containerExtension = ext,
            )
        }

        fun parseSeriesInfo(seriesId: Long, rawJson: String): SeriesDetails {
            val root = runCatching { JSONObject(rawJson.trim()) }.getOrNull() ?: return SeriesDetails(seriesId)
            val info = root.optJSONObject("info")
            val episodesMap = sortedMapOf<Int, MutableList<Episode>>()

            val episodesRaw = root.opt("episodes")
            when (episodesRaw) {
                is JSONObject -> {
                    val keys = episodesRaw.keys()
                    while (keys.hasNext()) {
                        val seasonKey = keys.next()
                        val defaultSeason = seasonKey.trim().toIntOrNull() ?: 1
                        val listVal = episodesRaw.opt(seasonKey)
                        collectEpisodesFromAny(listVal, defaultSeason, episodesMap)
                    }
                }
                is JSONArray -> {
                    for (i in 0 until episodesRaw.length()) {
                        collectEpisodesFromAny(episodesRaw.opt(i), i + 1, episodesMap)
                    }
                }
            }

            for (list in episodesMap.values) {
                list.sortWith(compareBy<Episode>({ it.episodeNum }, { it.id }))
            }

            return SeriesDetails(
                seriesId = seriesId,
                name = TextUtil.firstNonEmpty(
                    info?.let { optStrLoose(it, "name") },
                    info?.let { optStrLoose(it, "title") },
                ),
                cover = info?.let { optStrLoose(it, "cover") }.orEmpty().trim(),
                plot = info?.let { optStrLoose(it, "plot") }.orEmpty().trim(),
                cast = info?.let { optStrLoose(it, "cast") }.orEmpty().trim(),
                director = info?.let { optStrLoose(it, "director") }.orEmpty().trim(),
                genre = info?.let { optStrLoose(it, "genre") }.orEmpty().trim(),
                releaseDate = TextUtil.firstNonEmpty(
                    info?.let { optStrLoose(it, "release_date") },
                    info?.let { optStrLoose(it, "releaseDate") },
                    info?.let { optStrLoose(it, "releasedate") },
                    info?.let { optStrLoose(it, "year") },
                ),
                rating = info?.let { optStrLoose(it, "rating") }.orEmpty().trim(),
                youtubeTrailer = info?.let { optStrLoose(it, "youtube_trailer") }.orEmpty().trim(),
                backdropUrl = info?.let { optFirstBackdrop(it) }.orEmpty(),
                episodesBySeason = episodesMap,
            )
        }

        private fun collectEpisodesFromAny(
            value: Any?,
            defaultSeason: Int,
            out: MutableMap<Int, MutableList<Episode>>,
        ) {
            when (value) {
                is JSONArray -> {
                    for (i in 0 until value.length()) {
                        val epObj = value.optJSONObject(i) ?: continue
                        parseSingleEpisode(epObj, defaultSeason)?.let { ep ->
                            out.getOrPut(ep.season) { mutableListOf() }.add(ep)
                        }
                    }
                }
                is JSONObject -> {
                    if (value.has("id")) {
                        parseSingleEpisode(value, defaultSeason)?.let { ep ->
                            out.getOrPut(ep.season) { mutableListOf() }.add(ep)
                        }
                    } else {
                        val keys = value.keys()
                        while (keys.hasNext()) {
                            val epObj = value.optJSONObject(keys.next()) ?: continue
                            parseSingleEpisode(epObj, defaultSeason)?.let { ep ->
                                out.getOrPut(ep.season) { mutableListOf() }.add(ep)
                            }
                        }
                    }
                }
            }
        }

        private fun parseSingleEpisode(obj: JSONObject, defaultSeason: Int): Episode? {
            val id = optLongLoose(obj, "id")
            if (id <= 0L) return null
            val epNum = optLongLoose(obj, "episode_num").toInt().coerceAtLeast(1)
            val season = optLongLoose(obj, "season").toInt().takeIf { it > 0 } ?: defaultSeason
            val epInfo = obj.optJSONObject("info")
            val durationStr = epInfo?.let { optStrLoose(it, "duration") }.orEmpty()
            val durationSecs = epInfo?.let { optDoubleLoose(it, "duration_secs") }
                ?.takeIf { it > 0.0 }
                ?: TextUtil.parseDurationSecs(durationStr)
            val ext = optStrLoose(obj, "container_extension").trim().ifEmpty { "mp4" }
            val title = optStrLoose(obj, "title").trim().ifEmpty {
                String.format(Locale.US, "S%02dE%02d", season, epNum)
            }
            return Episode(
                id = id,
                episodeNum = epNum,
                season = season,
                title = title,
                containerExtension = ext,
                plot = epInfo?.let { optStrLoose(it, "plot") }.orEmpty().trim(),
                durationSecs = durationSecs,
                durationStr = durationStr,
                movieImage = epInfo?.let { optStrLoose(it, "movie_image") }.orEmpty().trim(),
                rating = epInfo?.let { optStrLoose(it, "rating") }.orEmpty().trim(),
            )
        }

        fun parseShortEpg(rawJson: String): List<EpgEntry> {
            val trimmed = rawJson.trim()
            if (trimmed.isEmpty() || trimmed == "null" || trimmed == "false" || trimmed == "[]") {
                return emptyList()
            }
            val root = runCatching { JSONObject(trimmed) }.getOrNull() ?: return emptyList()
            val listings = root.optJSONArray("epg_listings") ?: return emptyList()
            val out = ArrayList<EpgEntry>(listings.length())
            for (i in 0 until listings.length()) {
                val obj = listings.optJSONObject(i) ?: continue
                val title = TextUtil.decodeEpgText(optStrLoose(obj, "title"))
                if (title.isEmpty()) continue
                out.add(
                    EpgEntry(
                        id = optStrLoose(obj, "id"),
                        title = title,
                        description = TextUtil.decodeEpgText(optStrLoose(obj, "description")),
                        startTs = optLongLoose(obj, "start_timestamp"),
                        stopTs = optLongLoose(obj, "stop_timestamp"),
                        hasArchive = optBoolLoose(obj, "has_archive"),
                    ),
                )
            }
            out.sortBy { it.startTs }
            return out
        }

        // =====================================================================
        // Lightweight Streaming Object Extractor for Huge JSON Lists/Maps
        // =====================================================================

        /**
         * Streams top-level JSON objects from either `[ {..}, {..} ]` or `{ "0": {..}, "1": {..} }`
         * one object at a time without loading a 24 MB JSONArray DOM tree into mobile heap!
         */
        private fun streamObjectElements(reader: Reader, onObject: (JSONObject) -> Unit) {
            val br = if (reader is BufferedReader) reader else BufferedReader(reader, 16 * 1024)
            var first = skipWhitespace(br)
            if (first != '['.code && first != '{'.code) return

            val isMap = first == '{'.code
            val objBuf = StringBuilder(512)

            while (true) {
                var ch = skipWhitespace(br)
                if (ch == -1) return
                if ((isMap && ch == '}'.code) || (!isMap && ch == ']'.code)) return
                if (ch == ','.code) continue

                if (isMap) {
                    // Expect key string "0":
                    if (ch != '"'.code) return
                    skipJsonString(br)
                    val colon = skipWhitespace(br)
                    if (colon != ':'.code) return
                    ch = skipWhitespace(br)
                }

                if (ch == '{'.code) {
                    objBuf.setLength(0)
                    objBuf.append('{')
                    if (!readBalancedBraces(br, objBuf)) return
                    runCatching { JSONObject(objBuf.toString()) }.getOrNull()?.let(onObject)
                } else if (ch == -1) {
                    return
                } else {
                    // Unexpected non-object value; skip gracefully
                    skipAnyJsonValue(br, ch)
                }
            }
        }

        private fun skipWhitespace(br: BufferedReader): Int {
            while (true) {
                val c = br.read()
                if (c == -1) return -1
                if (c > ' '.code) return c
            }
        }

        private fun skipJsonString(br: BufferedReader) {
            var escaped = false
            while (true) {
                val c = br.read()
                if (c == -1) return
                if (escaped) {
                    escaped = false
                } else if (c == '\\'.code) {
                    escaped = true
                } else if (c == '"'.code) {
                    return
                }
            }
        }

        private fun readBalancedBraces(br: BufferedReader, out: StringBuilder): Boolean {
            var depth = 1
            var inString = false
            var escaped = false
            while (depth > 0) {
                val c = br.read()
                if (c == -1) return false
                out.append(c.toChar())
                if (inString) {
                    if (escaped) {
                        escaped = false
                    } else if (c == '\\'.code) {
                        escaped = true
                    } else if (c == '"'.code) {
                        inString = false
                    }
                } else {
                    when (c) {
                        '"'.code -> inString = true
                        '{'.code -> depth++
                        '}'.code -> depth--
                    }
                }
            }
            return true
        }

        private fun skipAnyJsonValue(br: BufferedReader, firstChar: Int) {
            when (firstChar) {
                '"'.code -> skipJsonString(br)
                '['.code -> {
                    var depth = 1
                    var inStr = false
                    var esc = false
                    while (depth > 0) {
                        val c = br.read()
                        if (c == -1) return
                        if (inStr) {
                            if (esc) esc = false
                            else if (c == '\\'.code) esc = true
                            else if (c == '"'.code) inStr = false
                        } else {
                            when (c) {
                                '"'.code -> inStr = true
                                '['.code -> depth++
                                ']'.code -> depth--
                            }
                        }
                    }
                }
                else -> {
                    while (true) {
                        br.mark(1)
                        val c = br.read()
                        if (c == -1 || c == ','.code || c == ']'.code || c == '}'.code) {
                            if (c != -1) br.reset()
                            return
                        }
                    }
                }
            }
        }

        // =====================================================================
        // Loose PHP JSON Field Helpers
        // =====================================================================

        private fun optStrLoose(obj: JSONObject, key: String): String {
            if (!obj.has(key) || obj.isNull(key)) return ""
            return when (val v = obj.opt(key)) {
                null, JSONObject.NULL -> ""
                is String -> v
                is Number -> v.toString()
                is Boolean -> if (v) "1" else "0"
                else -> ""
            }
        }

        private fun optLongLoose(obj: JSONObject, key: String, default: Long = 0L): Long =
            optNullableLongLoose(obj, key) ?: default

        private fun optNullableLongLoose(obj: JSONObject, key: String): Long? {
            if (!obj.has(key) || obj.isNull(key)) return null
            return when (val v = obj.opt(key)) {
                is Number -> v.toLong()
                is Boolean -> if (v) 1L else 0L
                is String -> {
                    val t = v.trim()
                    t.toLongOrNull() ?: t.toDoubleOrNull()?.toLong()
                }
                else -> null
            }
        }

        private fun optDoubleLoose(obj: JSONObject, key: String): Double {
            if (!obj.has(key) || obj.isNull(key)) return 0.0
            return when (val v = obj.opt(key)) {
                is Number -> v.toDouble().takeIf { it.isFinite() } ?: 0.0
                is String -> v.trim().replace(',', '.').toDoubleOrNull()?.takeIf { it.isFinite() } ?: 0.0
                else -> 0.0
            }
        }

        private fun optBoolLoose(obj: JSONObject, key: String): Boolean {
            if (!obj.has(key) || obj.isNull(key)) return false
            return when (val v = obj.opt(key)) {
                is Boolean -> v
                is Number -> v.toLong() != 0L
                is String -> v.trim().lowercase(Locale.ROOT) in setOf("1", "true", "yes", "active")
                else -> false
            }
        }

        private fun optFirstBackdrop(obj: JSONObject): String {
            if (!obj.has("backdrop_path") || obj.isNull("backdrop_path")) return ""
            return when (val v = obj.opt("backdrop_path")) {
                is String -> v.trim()
                is JSONArray -> {
                    for (i in 0 until v.length()) {
                        val s = v.optString(i, "").trim()
                        if (s.isNotEmpty()) return s
                    }
                    ""
                }
                else -> ""
            }
        }
    }
}
