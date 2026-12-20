package tr.kovan.iptv.data.db

import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import org.json.JSONArray
import org.json.JSONObject
import tr.kovan.iptv.data.model.Account
import tr.kovan.iptv.data.model.AppSettings
import tr.kovan.iptv.data.model.CatalogSnapshot
import tr.kovan.iptv.data.model.Category
import tr.kovan.iptv.data.model.ContentKind
import tr.kovan.iptv.data.model.Episode
import tr.kovan.iptv.data.model.FavoriteEntry
import tr.kovan.iptv.data.model.LiveFormat
import tr.kovan.iptv.data.model.LiveStream
import tr.kovan.iptv.data.model.SeriesDetails
import tr.kovan.iptv.data.model.SeriesItem
import tr.kovan.iptv.data.model.SortOrder
import tr.kovan.iptv.data.model.VodDetails
import tr.kovan.iptv.data.model.VodStream
import tr.kovan.iptv.data.model.WatchHistoryEntry

private const val DB_NAME = "kovan_iptv.db"
private const val DB_VERSION = 1
private const val COMPLETION_THRESHOLD = 0.92

class KovanDatabase(context: Context) : SQLiteOpenHelper(context, DB_NAME, null, DB_VERSION) {

    init {
        setWriteAheadLoggingEnabled(true)
    }

    override fun onConfigure(db: SQLiteDatabase) {
        super.onConfigure(db)
        db.setForeignKeyConstraintsEnabled(true)
    }

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS accounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                server_url TEXT NOT NULL,
                username TEXT NOT NULL,
                password TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 0,
                exp_date INTEGER,
                status TEXT NOT NULL DEFAULT 'Active',
                max_connections INTEGER NOT NULL DEFAULT 1,
                active_cons INTEGER NOT NULL DEFAULT 0,
                is_trial INTEGER NOT NULL DEFAULT 0,
                server_timezone TEXT NOT NULL DEFAULT '',
                last_sync_at INTEGER,
                UNIQUE(server_url, username)
            )
            """.trimIndent(),
        )

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS categories (
                account_id INTEGER NOT NULL,
                kind TEXT NOT NULL,
                category_id TEXT NOT NULL,
                category_name TEXT NOT NULL,
                parent_id INTEGER NOT NULL DEFAULT 0,
                position INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (account_id, kind, category_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS live_streams (
                account_id INTEGER NOT NULL,
                stream_id INTEGER NOT NULL,
                num INTEGER NOT NULL DEFAULT 0,
                name TEXT NOT NULL,
                search_key TEXT NOT NULL,
                category_id TEXT NOT NULL,
                stream_icon TEXT NOT NULL DEFAULT '',
                epg_channel_id TEXT NOT NULL DEFAULT '',
                added INTEGER NOT NULL DEFAULT 0,
                tv_archive INTEGER NOT NULL DEFAULT 0,
                tv_archive_duration INTEGER NOT NULL DEFAULT 0,
                quality_badge TEXT,
                is_adult INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (account_id, stream_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_live_cat ON live_streams(account_id, category_id)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_live_search ON live_streams(account_id, search_key)")

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS vod_streams (
                account_id INTEGER NOT NULL,
                stream_id INTEGER NOT NULL,
                num INTEGER NOT NULL DEFAULT 0,
                name TEXT NOT NULL,
                search_key TEXT NOT NULL,
                category_id TEXT NOT NULL,
                stream_icon TEXT NOT NULL DEFAULT '',
                rating TEXT NOT NULL DEFAULT '',
                rating_5based REAL NOT NULL DEFAULT 0.0,
                added INTEGER NOT NULL DEFAULT 0,
                container_extension TEXT NOT NULL DEFAULT 'mp4',
                quality_badge TEXT,
                is_adult INTEGER NOT NULL DEFAULT 0,
                year TEXT,
                PRIMARY KEY (account_id, stream_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_vod_cat ON vod_streams(account_id, category_id)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_vod_added ON vod_streams(account_id, added DESC)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_vod_search ON vod_streams(account_id, search_key)")

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS series_items (
                account_id INTEGER NOT NULL,
                series_id INTEGER NOT NULL,
                num INTEGER NOT NULL DEFAULT 0,
                name TEXT NOT NULL,
                search_key TEXT NOT NULL,
                category_id TEXT NOT NULL,
                cover TEXT NOT NULL DEFAULT '',
                plot TEXT NOT NULL DEFAULT '',
                cast_members TEXT NOT NULL DEFAULT '',
                director TEXT NOT NULL DEFAULT '',
                genre TEXT NOT NULL DEFAULT '',
                release_date TEXT NOT NULL DEFAULT '',
                last_modified INTEGER NOT NULL DEFAULT 0,
                rating TEXT NOT NULL DEFAULT '',
                rating_5based REAL NOT NULL DEFAULT 0.0,
                youtube_trailer TEXT NOT NULL DEFAULT '',
                backdrop_url TEXT NOT NULL DEFAULT '',
                is_adult INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (account_id, series_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_series_cat ON series_items(account_id, category_id)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_series_mod ON series_items(account_id, last_modified DESC)")

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS detail_cache (
                account_id INTEGER NOT NULL,
                kind TEXT NOT NULL,
                item_id INTEGER NOT NULL,
                payload_json TEXT NOT NULL,
                fetched_at INTEGER NOT NULL,
                PRIMARY KEY (account_id, kind, item_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS watch_history (
                account_id INTEGER NOT NULL,
                kind TEXT NOT NULL,
                item_id INTEGER NOT NULL,
                parent_series_id INTEGER,
                season_num INTEGER,
                episode_num INTEGER,
                title TEXT NOT NULL,
                subtitle TEXT NOT NULL DEFAULT '',
                poster_url TEXT NOT NULL DEFAULT '',
                stream_url TEXT NOT NULL DEFAULT '',
                container_ext TEXT NOT NULL DEFAULT 'mp4',
                position_secs REAL NOT NULL DEFAULT 0.0,
                duration_secs REAL NOT NULL DEFAULT 0.0,
                completed INTEGER NOT NULL DEFAULT 0,
                watch_count INTEGER NOT NULL DEFAULT 1,
                last_watched_at INTEGER NOT NULL,
                PRIMARY KEY (account_id, kind, item_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_hist_recent ON watch_history(account_id, last_watched_at DESC)")
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_hist_series ON watch_history(account_id, parent_series_id)")

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS favorites (
                account_id INTEGER NOT NULL,
                kind TEXT NOT NULL,
                item_id INTEGER NOT NULL,
                title TEXT NOT NULL,
                poster_url TEXT NOT NULL DEFAULT '',
                category_name TEXT NOT NULL DEFAULT '',
                added_at INTEGER NOT NULL,
                PRIMARY KEY (account_id, kind, item_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            )
            """.trimIndent(),
        )

        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            )
            """.trimIndent(),
        )
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        // Initial version 1
    }

    // =========================================================================
    // Accounts (Multi-Account + Instant Auto-Login)
    // =========================================================================

    fun upsertAccount(account: Account, makeActive: Boolean = true): Account {
        val db = writableDatabase
        db.beginTransactionNonExclusive()
        try {
            if (makeActive) {
                db.execSQL("UPDATE accounts SET is_active = 0")
            }
            val existingId = if (account.id > 0L) {
                account.id
            } else {
                db.rawQuery(
                    "SELECT id FROM accounts WHERE server_url = ? AND username = ?",
                    arrayOf(account.serverUrl, account.username),
                ).use { c -> if (c.moveToFirst()) c.getLong(0) else null }
            }

            val cv = ContentValues().apply {
                put("name", account.name)
                put("server_url", account.serverUrl)
                put("username", account.username)
                put("password", account.password)
                if (makeActive) put("is_active", 1)
                if (account.expDate != null) put("exp_date", account.expDate) else putNull("exp_date")
                put("status", account.status)
                put("max_connections", account.maxConnections)
                put("active_cons", account.activeCons)
                put("is_trial", if (account.isTrial) 1 else 0)
                put("server_timezone", account.serverTimezone)
                if (account.lastSyncAt != null) put("last_sync_at", account.lastSyncAt)
            }

            val finalId = if (existingId != null) {
                db.update("accounts", cv, "id = ?", arrayOf(existingId.toString()))
                existingId
            } else {
                if (!makeActive) cv.put("is_active", 0)
                db.insertOrThrow("accounts", null, cv)
            }

            db.setTransactionSuccessful()
            return account.copy(id = finalId, isActive = if (makeActive) true else account.isActive)
        } finally {
            db.endTransaction()
        }
    }

    fun getActiveAccount(): Account? {
        val db = readableDatabase
        db.rawQuery("SELECT * FROM accounts WHERE is_active = 1 LIMIT 1", null).use { c ->
            if (c.moveToFirst()) return readAccount(c)
        }
        db.rawQuery("SELECT * FROM accounts ORDER BY id ASC LIMIT 1", null).use { c ->
            if (c.moveToFirst()) return readAccount(c)
        }
        return null
    }

    fun listAccounts(): List<Account> {
        val out = mutableListOf<Account>()
        readableDatabase.rawQuery("SELECT * FROM accounts ORDER BY is_active DESC, id ASC", null).use { c ->
            while (c.moveToNext()) out.add(readAccount(c))
        }
        return out
    }

    fun setActiveAccount(accountId: Long) {
        val db = writableDatabase
        db.beginTransactionNonExclusive()
        try {
            db.execSQL("UPDATE accounts SET is_active = 0")
            db.execSQL("UPDATE accounts SET is_active = 1 WHERE id = ?", arrayOf(accountId))
            db.setTransactionSuccessful()
        } finally {
            db.endTransaction()
        }
    }

    fun deleteAccount(accountId: Long) {
        writableDatabase.delete("accounts", "id = ?", arrayOf(accountId.toString()))
    }

    private fun readAccount(c: Cursor): Account = Account(
        id = c.getLong(c.getColumnIndexOrThrow("id")),
        name = c.getString(c.getColumnIndexOrThrow("name")),
        serverUrl = c.getString(c.getColumnIndexOrThrow("server_url")),
        username = c.getString(c.getColumnIndexOrThrow("username")),
        password = c.getString(c.getColumnIndexOrThrow("password")),
        isActive = c.getInt(c.getColumnIndexOrThrow("is_active")) != 0,
        expDate = c.getColumnIndexOrThrow("exp_date").let { if (c.isNull(it)) null else c.getLong(it) },
        status = c.getString(c.getColumnIndexOrThrow("status")),
        maxConnections = c.getInt(c.getColumnIndexOrThrow("max_connections")),
        activeCons = c.getInt(c.getColumnIndexOrThrow("active_cons")),
        isTrial = c.getInt(c.getColumnIndexOrThrow("is_trial")) != 0,
        serverTimezone = c.getString(c.getColumnIndexOrThrow("server_timezone")),
        lastSyncAt = c.getColumnIndexOrThrow("last_sync_at").let { if (c.isNull(it)) null else c.getLong(it) },
    )

    // =========================================================================
    // Bulk Catalog Sync (Compiled SQLiteStatements: 80,000+ rows in <1.5s!)
    // =========================================================================

    fun replaceCatalog(accountId: Long, snap: CatalogSnapshot): Long {
        val now = System.currentTimeMillis() / 1000L
        val db = writableDatabase
        db.beginTransactionNonExclusive()
        try {
            val idArg = arrayOf(accountId.toString())
            db.delete("categories", "account_id = ?", idArg)
            db.delete("live_streams", "account_id = ?", idArg)
            db.delete("vod_streams", "account_id = ?", idArg)
            db.delete("series_items", "account_id = ?", idArg)

            val catStmt = db.compileStatement(
                "INSERT OR REPLACE INTO categories(account_id, kind, category_id, category_name, parent_id, position) VALUES (?,?,?,?,?,?)",
            )
            for (c in snap.liveCategories + snap.vodCategories + snap.seriesCategories) {
                catStmt.clearBindings()
                catStmt.bindLong(1, accountId)
                catStmt.bindString(2, c.kind.dbValue)
                catStmt.bindString(3, c.categoryId)
                catStmt.bindString(4, c.categoryName)
                catStmt.bindLong(5, c.parentId)
                catStmt.bindLong(6, c.position.toLong())
                catStmt.executeInsert()
            }
            catStmt.close()

            val liveStmt = db.compileStatement(
                """INSERT OR REPLACE INTO live_streams(
                    account_id, stream_id, num, name, search_key, category_id,
                    stream_icon, epg_channel_id, added, tv_archive, tv_archive_duration,
                    quality_badge, is_adult
                ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)""",
            )
            for (s in snap.liveStreams) {
                liveStmt.clearBindings()
                liveStmt.bindLong(1, accountId)
                liveStmt.bindLong(2, s.streamId)
                liveStmt.bindLong(3, s.num)
                liveStmt.bindString(4, s.name)
                liveStmt.bindString(5, s.searchKey)
                liveStmt.bindString(6, s.categoryId)
                liveStmt.bindString(7, s.streamIcon)
                liveStmt.bindString(8, s.epgChannelId)
                liveStmt.bindLong(9, s.added)
                liveStmt.bindLong(10, if (s.tvArchive) 1L else 0L)
                liveStmt.bindLong(11, s.tvArchiveDuration)
                if (s.qualityBadge != null) liveStmt.bindString(12, s.qualityBadge) else liveStmt.bindNull(12)
                liveStmt.bindLong(13, if (s.isAdult) 1L else 0L)
                liveStmt.executeInsert()
            }
            liveStmt.close()

            val vodStmt = db.compileStatement(
                """INSERT OR REPLACE INTO vod_streams(
                    account_id, stream_id, num, name, search_key, category_id,
                    stream_icon, rating, rating_5based, added, container_extension,
                    quality_badge, is_adult, year
                ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)""",
            )
            for (v in snap.vodStreams) {
                vodStmt.clearBindings()
                vodStmt.bindLong(1, accountId)
                vodStmt.bindLong(2, v.streamId)
                vodStmt.bindLong(3, v.num)
                vodStmt.bindString(4, v.name)
                vodStmt.bindString(5, v.searchKey)
                vodStmt.bindString(6, v.categoryId)
                vodStmt.bindString(7, v.streamIcon)
                vodStmt.bindString(8, v.rating)
                vodStmt.bindDouble(9, v.rating5Based)
                vodStmt.bindLong(10, v.added)
                vodStmt.bindString(11, v.containerExtension)
                if (v.qualityBadge != null) vodStmt.bindString(12, v.qualityBadge) else vodStmt.bindNull(12)
                vodStmt.bindLong(13, if (v.isAdult) 1L else 0L)
                if (v.year != null) vodStmt.bindString(14, v.year) else vodStmt.bindNull(14)
                vodStmt.executeInsert()
            }
            vodStmt.close()

            val serStmt = db.compileStatement(
                """INSERT OR REPLACE INTO series_items(
                    account_id, series_id, num, name, search_key, category_id,
                    cover, plot, cast_members, director, genre, release_date,
                    last_modified, rating, rating_5based, youtube_trailer,
                    backdrop_url, is_adult
                ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)""",
            )
            for (s in snap.seriesItems) {
                serStmt.clearBindings()
                serStmt.bindLong(1, accountId)
                serStmt.bindLong(2, s.seriesId)
                serStmt.bindLong(3, s.num)
                serStmt.bindString(4, s.name)
                serStmt.bindString(5, s.searchKey)
                serStmt.bindString(6, s.categoryId)
                serStmt.bindString(7, s.cover)
                serStmt.bindString(8, s.plot)
                serStmt.bindString(9, s.cast)
                serStmt.bindString(10, s.director)
                serStmt.bindString(11, s.genre)
                serStmt.bindString(12, s.releaseDate)
                serStmt.bindLong(13, s.lastModified)
                serStmt.bindString(14, s.rating)
                serStmt.bindDouble(15, s.rating5Based)
                serStmt.bindString(16, s.youtubeTrailer)
                serStmt.bindString(17, s.backdropUrl)
                serStmt.bindLong(18, if (s.isAdult) 1L else 0L)
                serStmt.executeInsert()
            }
            serStmt.close()

            db.execSQL("UPDATE accounts SET last_sync_at = ? WHERE id = ?", arrayOf(now, accountId))
            db.setTransactionSuccessful()
            return now
        } finally {
            db.endTransaction()
        }
    }

    data class CatalogCounts(val live: Int, val vod: Int, val series: Int)

    fun getCatalogCounts(accountId: Long): CatalogCounts {
        fun countTable(table: String): Int = readableDatabase.rawQuery(
            "SELECT COUNT(*) FROM $table WHERE account_id = ?",
            arrayOf(accountId.toString()),
        ).use { c -> if (c.moveToFirst()) c.getInt(0) else 0 }
        return CatalogCounts(
            live = countTable("live_streams"),
            vod = countTable("vod_streams"),
            series = countTable("series_items"),
        )
    }

    fun loadCategories(accountId: Long, kind: ContentKind): List<Category> {
        val out = mutableListOf<Category>()
        readableDatabase.rawQuery(
            "SELECT category_id, category_name, parent_id, position FROM categories WHERE account_id = ? AND kind = ? ORDER BY position ASC",
            arrayOf(accountId.toString(), kind.dbValue),
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    Category(
                        accountId = accountId,
                        kind = kind,
                        categoryId = c.getString(0),
                        categoryName = c.getString(1),
                        parentId = c.getLong(2),
                        position = c.getInt(3),
                    ),
                )
            }
        }
        return out
    }

    fun loadCategoryCounts(accountId: Long, kind: ContentKind, hideAdult: Boolean): Map<String, Int> {
        val table = when (kind) {
            ContentKind.LIVE -> "live_streams"
            ContentKind.VOD -> "vod_streams"
            ContentKind.SERIES -> "series_items"
        }
        val adultFilter = if (hideAdult) " AND is_adult = 0" else ""
        val out = HashMap<String, Int>()
        readableDatabase.rawQuery(
            "SELECT category_id, COUNT(*) FROM $table WHERE account_id = ?$adultFilter GROUP BY category_id",
            arrayOf(accountId.toString()),
        ).use { c ->
            while (c.moveToNext()) {
                out[c.getString(0)] = c.getInt(1)
            }
        }
        return out
    }

    fun queryLiveStreams(
        accountId: Long,
        categoryId: String,
        normalizedSearch: String,
        hideAdult: Boolean,
        limit: Int = 500,
    ): List<LiveStream> {
        val where = StringBuilder("account_id = ?")
        val args = mutableListOf(accountId.toString())
        if (hideAdult) where.append(" AND is_adult = 0")
        when (categoryId) {
            "" -> {}
            "__fav__" -> {
                where.append(" AND stream_id IN (SELECT item_id FROM favorites WHERE account_id = ? AND kind = 'live')")
                args.add(accountId.toString())
            }
            "__recent__" -> {
                where.append(" AND stream_id IN (SELECT item_id FROM watch_history WHERE account_id = ? AND kind = 'live')")
                args.add(accountId.toString())
            }
            else -> {
                where.append(" AND category_id = ?")
                args.add(categoryId)
            }
        }
        if (normalizedSearch.isNotEmpty()) {
            where.append(" AND search_key LIKE ?")
            args.add("%$normalizedSearch%")
        }
        val out = ArrayList<LiveStream>()
        readableDatabase.rawQuery(
            "SELECT stream_id, num, name, search_key, category_id, stream_icon, epg_channel_id, added, tv_archive, tv_archive_duration, quality_badge, is_adult FROM live_streams WHERE $where ORDER BY num ASC, stream_id ASC LIMIT $limit",
            args.toTypedArray(),
        ).use { c ->
            while (c.moveToNext()) {
                out.add(readLiveStream(accountId, c))
            }
        }
        return out
    }

    fun findLiveStreamById(accountId: Long, streamId: Long): LiveStream? =
        readableDatabase.rawQuery(
            "SELECT stream_id, num, name, search_key, category_id, stream_icon, epg_channel_id, added, tv_archive, tv_archive_duration, quality_badge, is_adult FROM live_streams WHERE account_id = ? AND stream_id = ? LIMIT 1",
            arrayOf(accountId.toString(), streamId.toString()),
        ).use { c -> if (c.moveToFirst()) readLiveStream(accountId, c) else null }

    private fun readLiveStream(accountId: Long, c: Cursor): LiveStream = LiveStream(
        accountId = accountId,
        streamId = c.getLong(0),
        num = c.getLong(1),
        name = c.getString(2),
        searchKey = c.getString(3),
        categoryId = c.getString(4),
        streamIcon = c.getString(5),
        epgChannelId = c.getString(6),
        added = c.getLong(7),
        tvArchive = c.getInt(8) != 0,
        tvArchiveDuration = c.getLong(9),
        qualityBadge = if (c.isNull(10)) null else c.getString(10),
        isAdult = c.getInt(11) != 0,
    )

    fun queryVodStreams(
        accountId: Long,
        categoryId: String,
        normalizedSearch: String,
        sort: SortOrder,
        hideAdult: Boolean,
        limit: Int = 240,
    ): List<VodStream> {
        val where = StringBuilder("account_id = ?")
        val args = mutableListOf(accountId.toString())
        if (hideAdult) where.append(" AND is_adult = 0")
        when (categoryId) {
            "" -> {}
            "__fav__" -> {
                where.append(" AND stream_id IN (SELECT item_id FROM favorites WHERE account_id = ? AND kind = 'vod')")
                args.add(accountId.toString())
            }
            else -> {
                where.append(" AND category_id = ?")
                args.add(categoryId)
            }
        }
        if (normalizedSearch.isNotEmpty()) {
            where.append(" AND search_key LIKE ?")
            args.add("%$normalizedSearch%")
        }
        val orderBy = when (sort) {
            SortOrder.RECENTLY_ADDED -> "added DESC, num ASC"
            SortOrder.NAME_ASC -> "search_key ASC"
            SortOrder.RATING_DESC -> "rating_5based DESC, added DESC"
            SortOrder.YEAR_DESC -> "year DESC, added DESC"
        }
        val out = ArrayList<VodStream>()
        readableDatabase.rawQuery(
            "SELECT stream_id, num, name, search_key, category_id, stream_icon, rating, rating_5based, added, container_extension, quality_badge, is_adult, year FROM vod_streams WHERE $where ORDER BY $orderBy LIMIT $limit",
            args.toTypedArray(),
        ).use { c ->
            while (c.moveToNext()) out.add(readVodStream(accountId, c))
        }
        return out
    }

    fun findVodById(accountId: Long, streamId: Long): VodStream? =
        readableDatabase.rawQuery(
            "SELECT stream_id, num, name, search_key, category_id, stream_icon, rating, rating_5based, added, container_extension, quality_badge, is_adult, year FROM vod_streams WHERE account_id = ? AND stream_id = ? LIMIT 1",
            arrayOf(accountId.toString(), streamId.toString()),
        ).use { c -> if (c.moveToFirst()) readVodStream(accountId, c) else null }

    private fun readVodStream(accountId: Long, c: Cursor): VodStream = VodStream(
        accountId = accountId,
        streamId = c.getLong(0),
        num = c.getLong(1),
        name = c.getString(2),
        searchKey = c.getString(3),
        categoryId = c.getString(4),
        streamIcon = c.getString(5),
        rating = c.getString(6),
        rating5Based = c.getDouble(7),
        added = c.getLong(8),
        containerExtension = c.getString(9),
        qualityBadge = if (c.isNull(10)) null else c.getString(10),
        isAdult = c.getInt(11) != 0,
        year = if (c.isNull(12)) null else c.getString(12),
    )

    fun querySeriesItems(
        accountId: Long,
        categoryId: String,
        normalizedSearch: String,
        sort: SortOrder,
        hideAdult: Boolean,
        limit: Int = 240,
    ): List<SeriesItem> {
        val where = StringBuilder("account_id = ?")
        val args = mutableListOf(accountId.toString())
        if (hideAdult) where.append(" AND is_adult = 0")
        when (categoryId) {
            "" -> {}
            "__fav__" -> {
                where.append(" AND series_id IN (SELECT item_id FROM favorites WHERE account_id = ? AND kind = 'series')")
                args.add(accountId.toString())
            }
            else -> {
                where.append(" AND category_id = ?")
                args.add(categoryId)
            }
        }
        if (normalizedSearch.isNotEmpty()) {
            where.append(" AND search_key LIKE ?")
            args.add("%$normalizedSearch%")
        }
        val orderBy = when (sort) {
            SortOrder.RECENTLY_ADDED -> "last_modified DESC, num ASC"
            SortOrder.NAME_ASC -> "search_key ASC"
            SortOrder.RATING_DESC -> "rating_5based DESC, last_modified DESC"
            SortOrder.YEAR_DESC -> "release_date DESC, last_modified DESC"
        }
        val out = ArrayList<SeriesItem>()
        readableDatabase.rawQuery(
            "SELECT series_id, num, name, search_key, category_id, cover, plot, cast_members, director, genre, release_date, last_modified, rating, rating_5based, youtube_trailer, backdrop_url, is_adult FROM series_items WHERE $where ORDER BY $orderBy LIMIT $limit",
            args.toTypedArray(),
        ).use { c ->
            while (c.moveToNext()) out.add(readSeriesItem(accountId, c))
        }
        return out
    }

    fun findSeriesById(accountId: Long, seriesId: Long): SeriesItem? =
        readableDatabase.rawQuery(
            "SELECT series_id, num, name, search_key, category_id, cover, plot, cast_members, director, genre, release_date, last_modified, rating, rating_5based, youtube_trailer, backdrop_url, is_adult FROM series_items WHERE account_id = ? AND series_id = ? LIMIT 1",
            arrayOf(accountId.toString(), seriesId.toString()),
        ).use { c -> if (c.moveToFirst()) readSeriesItem(accountId, c) else null }

    private fun readSeriesItem(accountId: Long, c: Cursor): SeriesItem = SeriesItem(
        accountId = accountId,
        seriesId = c.getLong(0),
        num = c.getLong(1),
        name = c.getString(2),
        searchKey = c.getString(3),
        categoryId = c.getString(4),
        cover = c.getString(5),
        plot = c.getString(6),
        cast = c.getString(7),
        director = c.getString(8),
        genre = c.getString(9),
        releaseDate = c.getString(10),
        lastModified = c.getLong(11),
        rating = c.getString(12),
        rating5Based = c.getDouble(13),
        youtubeTrailer = c.getString(14),
        backdropUrl = c.getString(15),
        isAdult = c.getInt(16) != 0,
    )

    // =========================================================================
    // Detail Caches
    // =========================================================================

    fun saveSeriesDetailsCache(accountId: Long, details: SeriesDetails) {
        val obj = JSONObject().apply {
            put("seriesId", details.seriesId)
            put("name", details.name)
            put("cover", details.cover)
            put("plot", details.plot)
            put("cast", details.cast)
            put("director", details.director)
            put("genre", details.genre)
            put("releaseDate", details.releaseDate)
            put("rating", details.rating)
            put("youtubeTrailer", details.youtubeTrailer)
            put("backdropUrl", details.backdropUrl)
            val epsObj = JSONObject()
            for ((season, eps) in details.episodesBySeason) {
                val arr = JSONArray()
                for (e in eps) {
                    arr.put(
                        JSONObject().apply {
                            put("id", e.id)
                            put("episodeNum", e.episodeNum)
                            put("season", e.season)
                            put("title", e.title)
                            put("ext", e.containerExtension)
                            put("plot", e.plot)
                            put("durationSecs", e.durationSecs)
                            put("durationStr", e.durationStr)
                            put("movieImage", e.movieImage)
                            put("rating", e.rating)
                        },
                    )
                }
                epsObj.put(season.toString(), arr)
            }
            put("episodes", epsObj)
        }
        val cv = ContentValues().apply {
            put("account_id", accountId)
            put("kind", "series")
            put("item_id", details.seriesId)
            put("payload_json", obj.toString())
            put("fetched_at", System.currentTimeMillis() / 1000L)
        }
        writableDatabase.insertWithOnConflict("detail_cache", null, cv, SQLiteDatabase.CONFLICT_REPLACE)
    }

    fun loadSeriesDetailsCache(accountId: Long, seriesId: Long): SeriesDetails? {
        val raw = readableDatabase.rawQuery(
            "SELECT payload_json FROM detail_cache WHERE account_id = ? AND kind = 'series' AND item_id = ?",
            arrayOf(accountId.toString(), seriesId.toString()),
        ).use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: return null

        return runCatching {
            val obj = JSONObject(raw)
            val map = sortedMapOf<Int, List<Episode>>()
            val epsObj = obj.optJSONObject("episodes")
            if (epsObj != null) {
                val keys = epsObj.keys()
                while (keys.hasNext()) {
                    val k = keys.next()
                    val sNum = k.toIntOrNull() ?: 1
                    val arr = epsObj.optJSONArray(k) ?: continue
                    val list = mutableListOf<Episode>()
                    for (i in 0 until arr.length()) {
                        val eo = arr.getJSONObject(i)
                        list.add(
                            Episode(
                                id = eo.getLong("id"),
                                episodeNum = eo.getInt("episodeNum"),
                                season = eo.getInt("season"),
                                title = eo.getString("title"),
                                containerExtension = eo.optString("ext", "mp4"),
                                plot = eo.optString("plot", ""),
                                durationSecs = eo.optDouble("durationSecs", 0.0),
                                durationStr = eo.optString("durationStr", ""),
                                movieImage = eo.optString("movieImage", ""),
                                rating = eo.optString("rating", ""),
                            ),
                        )
                    }
                    map[sNum] = list
                }
            }
            SeriesDetails(
                seriesId = seriesId,
                name = obj.optString("name"),
                cover = obj.optString("cover"),
                plot = obj.optString("plot"),
                cast = obj.optString("cast"),
                director = obj.optString("director"),
                genre = obj.optString("genre"),
                releaseDate = obj.optString("releaseDate"),
                rating = obj.optString("rating"),
                youtubeTrailer = obj.optString("youtubeTrailer"),
                backdropUrl = obj.optString("backdropUrl"),
                episodesBySeason = map,
            )
        }.getOrNull()
    }

    // =========================================================================
    // Watch History & Resume Playback (92% completion rule)
    // =========================================================================

    fun upsertWatchHistory(entry: WatchHistoryEntry) {
        val completed = when {
            entry.kind == ContentKind.LIVE -> false
            entry.durationSecs > 10.0 -> (entry.positionSecs / entry.durationSecs) >= COMPLETION_THRESHOLD
            else -> entry.completed
        }
        writableDatabase.execSQL(
            """
            INSERT INTO watch_history (
                account_id, kind, item_id, parent_series_id, season_num, episode_num,
                title, subtitle, poster_url, stream_url, container_ext,
                position_secs, duration_secs, completed, watch_count, last_watched_at
            ) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
            ON CONFLICT(account_id, kind, item_id) DO UPDATE SET
                parent_series_id = COALESCE(excluded.parent_series_id, watch_history.parent_series_id),
                season_num = COALESCE(excluded.season_num, watch_history.season_num),
                episode_num = COALESCE(excluded.episode_num, watch_history.episode_num),
                title = excluded.title,
                subtitle = excluded.subtitle,
                poster_url = CASE WHEN excluded.poster_url != '' THEN excluded.poster_url ELSE watch_history.poster_url END,
                stream_url = CASE WHEN excluded.stream_url != '' THEN excluded.stream_url ELSE watch_history.stream_url END,
                container_ext = excluded.container_ext,
                position_secs = excluded.position_secs,
                duration_secs = CASE WHEN excluded.duration_secs > 0 THEN excluded.duration_secs ELSE watch_history.duration_secs END,
                completed = excluded.completed,
                watch_count = watch_history.watch_count + CASE WHEN excluded.last_watched_at - watch_history.last_watched_at > 60 THEN 1 ELSE 0 END,
                last_watched_at = excluded.last_watched_at
            """.trimIndent(),
            arrayOf<Any?>(
                entry.accountId,
                entry.kind.dbValue,
                entry.itemId,
                entry.parentSeriesId,
                entry.seasonNum,
                entry.episodeNum,
                entry.title,
                entry.subtitle,
                entry.posterUrl,
                entry.streamUrl,
                entry.containerExt,
                entry.positionSecs.coerceAtLeast(0.0),
                entry.durationSecs.coerceAtLeast(0.0),
                if (completed) 1 else 0,
                entry.watchCount.coerceAtLeast(1),
                entry.lastWatchedAt,
            ),
        )
    }

    fun getWatchHistoryItem(accountId: Long, kind: ContentKind, itemId: Long): WatchHistoryEntry? =
        readableDatabase.rawQuery(
            "SELECT * FROM watch_history WHERE account_id = ? AND kind = ? AND item_id = ?",
            arrayOf(accountId.toString(), kind.dbValue, itemId.toString()),
        ).use { c -> if (c.moveToFirst()) readHistory(c) else null }

    fun listContinueWatching(accountId: Long, limit: Int = 20): List<WatchHistoryEntry> {
        val out = mutableListOf<WatchHistoryEntry>()
        readableDatabase.rawQuery(
            "SELECT * FROM watch_history WHERE account_id = ? AND kind IN ('vod','series') AND completed = 0 AND position_secs >= 2.0 ORDER BY last_watched_at DESC LIMIT ?",
            arrayOf(accountId.toString(), limit.toString()),
        ).use { c -> while (c.moveToNext()) out.add(readHistory(c)) }
        return out
    }

    fun listWatchHistory(accountId: Long, kind: ContentKind? = null, limit: Int = 80): List<WatchHistoryEntry> {
        val out = mutableListOf<WatchHistoryEntry>()
        val sql = if (kind != null) {
            "SELECT * FROM watch_history WHERE account_id = ? AND kind = ? ORDER BY last_watched_at DESC LIMIT ?"
        } else {
            "SELECT * FROM watch_history WHERE account_id = ? ORDER BY last_watched_at DESC LIMIT ?"
        }
        val args = if (kind != null) {
            arrayOf(accountId.toString(), kind.dbValue, limit.toString())
        } else {
            arrayOf(accountId.toString(), limit.toString())
        }
        readableDatabase.rawQuery(sql, args).use { c ->
            while (c.moveToNext()) out.add(readHistory(c))
        }
        return out
    }

    fun episodeProgressMap(accountId: Long, seriesId: Long): Map<Long, WatchHistoryEntry> {
        val map = HashMap<Long, WatchHistoryEntry>()
        readableDatabase.rawQuery(
            "SELECT * FROM watch_history WHERE account_id = ? AND kind = 'series' AND parent_series_id = ?",
            arrayOf(accountId.toString(), seriesId.toString()),
        ).use { c ->
            while (c.moveToNext()) {
                val e = readHistory(c)
                map[e.itemId] = e
            }
        }
        return map
    }

    fun removeHistoryItem(accountId: Long, kind: ContentKind, itemId: Long) {
        writableDatabase.delete(
            "watch_history",
            "account_id = ? AND kind = ? AND item_id = ?",
            arrayOf(accountId.toString(), kind.dbValue, itemId.toString()),
        )
    }

    fun clearWatchHistory(accountId: Long) {
        writableDatabase.delete("watch_history", "account_id = ?", arrayOf(accountId.toString()))
    }

    private fun readHistory(c: Cursor): WatchHistoryEntry = WatchHistoryEntry(
        accountId = c.getLong(c.getColumnIndexOrThrow("account_id")),
        kind = ContentKind.fromDb(c.getString(c.getColumnIndexOrThrow("kind"))),
        itemId = c.getLong(c.getColumnIndexOrThrow("item_id")),
        parentSeriesId = c.getColumnIndexOrThrow("parent_series_id").let { if (c.isNull(it)) null else c.getLong(it) },
        seasonNum = c.getColumnIndexOrThrow("season_num").let { if (c.isNull(it)) null else c.getInt(it) },
        episodeNum = c.getColumnIndexOrThrow("episode_num").let { if (c.isNull(it)) null else c.getInt(it) },
        title = c.getString(c.getColumnIndexOrThrow("title")),
        subtitle = c.getString(c.getColumnIndexOrThrow("subtitle")),
        posterUrl = c.getString(c.getColumnIndexOrThrow("poster_url")),
        streamUrl = c.getString(c.getColumnIndexOrThrow("stream_url")),
        containerExt = c.getString(c.getColumnIndexOrThrow("container_ext")),
        positionSecs = c.getDouble(c.getColumnIndexOrThrow("position_secs")),
        durationSecs = c.getDouble(c.getColumnIndexOrThrow("duration_secs")),
        completed = c.getInt(c.getColumnIndexOrThrow("completed")) != 0,
        watchCount = c.getInt(c.getColumnIndexOrThrow("watch_count")),
        lastWatchedAt = c.getLong(c.getColumnIndexOrThrow("last_watched_at")),
    )

    // =========================================================================
    // Favorites & Settings
    // =========================================================================

    fun toggleFavorite(
        accountId: Long,
        kind: ContentKind,
        itemId: Long,
        title: String,
        posterUrl: String,
        categoryName: String,
    ): Boolean {
        val db = writableDatabase
        val exists = db.rawQuery(
            "SELECT 1 FROM favorites WHERE account_id = ? AND kind = ? AND item_id = ?",
            arrayOf(accountId.toString(), kind.dbValue, itemId.toString()),
        ).use { it.moveToFirst() }
        return if (exists) {
            db.delete(
                "favorites",
                "account_id = ? AND kind = ? AND item_id = ?",
                arrayOf(accountId.toString(), kind.dbValue, itemId.toString()),
            )
            false
        } else {
            val cv = ContentValues().apply {
                put("account_id", accountId)
                put("kind", kind.dbValue)
                put("item_id", itemId)
                put("title", title)
                put("poster_url", posterUrl)
                put("category_name", categoryName)
                put("added_at", System.currentTimeMillis() / 1000L)
            }
            db.insert("favorites", null, cv)
            true
        }
    }

    fun listFavorites(accountId: Long): List<FavoriteEntry> {
        val out = mutableListOf<FavoriteEntry>()
        readableDatabase.rawQuery(
            "SELECT account_id, kind, item_id, title, poster_url, category_name, added_at FROM favorites WHERE account_id = ? ORDER BY added_at DESC",
            arrayOf(accountId.toString()),
        ).use { c ->
            while (c.moveToNext()) {
                out.add(
                    FavoriteEntry(
                        accountId = c.getLong(0),
                        kind = ContentKind.fromDb(c.getString(1)),
                        itemId = c.getLong(2),
                        title = c.getString(3),
                        posterUrl = c.getString(4),
                        categoryName = c.getString(5),
                        addedAt = c.getLong(6),
                    ),
                )
            }
        }
        return out
    }

    fun loadSettings(): AppSettings {
        val raw = readableDatabase.rawQuery(
            "SELECT value_json FROM settings WHERE key = 'app_settings'",
            null,
        ).use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: return AppSettings()
        return runCatching {
            val o = JSONObject(raw)
            AppSettings(
                liveFormat = LiveFormat.fromDb(o.optString("liveFormat", "ts")),
                userAgent = o.optString("userAgent", "VLC/3.0.20 LibVLC/3.0.20"),
                autoSyncHours = o.optInt("autoSyncHours", 12),
                hideAdult = o.optBoolean("hideAdult", true),
                autoResume = o.optBoolean("autoResume", true),
                preferHardwareDecoder = o.optBoolean("preferHardwareDecoder", true),
            )
        }.getOrDefault(AppSettings())
    }

    fun saveSettings(s: AppSettings) {
        val o = JSONObject().apply {
            put("liveFormat", if (s.liveFormat == LiveFormat.HLS) "hls" else "ts")
            put("userAgent", s.userAgent)
            put("autoSyncHours", s.autoSyncHours)
            put("hideAdult", s.hideAdult)
            put("autoResume", s.autoResume)
            put("preferHardwareDecoder", s.preferHardwareDecoder)
        }
        val cv = ContentValues().apply {
            put("key", "app_settings")
            put("value_json", o.toString())
        }
        writableDatabase.insertWithOnConflict("settings", null, cv, SQLiteDatabase.CONFLICT_REPLACE)
    }
}
