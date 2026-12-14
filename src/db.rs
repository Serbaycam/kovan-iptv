use crate::models::{
    Account, AppSettings, CatalogSnapshot, Category, ContentKind, FavoriteEntry, LiveStream,
    SeriesDetails, SeriesItem, VodDetails, VodStream, WatchHistoryEntry,
};
use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const COMPLETION_THRESHOLD_RATIO: f64 = 0.92;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl Database {
    pub fn open_at(db_path: impl AsRef<Path>) -> Result<Self> {
        let path = db_path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Veritabanı klasörü oluşturulamadı: {parent:?}"))?;
        }

        let conn = Connection::open(&path)
            .with_context(|| format!("SQLite veritabanı açılamadı: {path:?}"))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA temp_store = MEMORY;
            PRAGMA cache_size = -16000;
            ",
        )?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            path,
        };
        db.migrate()?;
        Ok(db)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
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
            );

            CREATE TABLE IF NOT EXISTS categories (
                account_id INTEGER NOT NULL,
                kind TEXT NOT NULL,
                category_id TEXT NOT NULL,
                category_name TEXT NOT NULL,
                parent_id INTEGER NOT NULL DEFAULT 0,
                position INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (account_id, kind, category_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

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
            );
            CREATE INDEX IF NOT EXISTS idx_live_cat ON live_streams(account_id, category_id);
            CREATE INDEX IF NOT EXISTS idx_live_search ON live_streams(account_id, search_key);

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
            );
            CREATE INDEX IF NOT EXISTS idx_vod_cat ON vod_streams(account_id, category_id);
            CREATE INDEX IF NOT EXISTS idx_vod_search ON vod_streams(account_id, search_key);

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
                backdrop_paths_json TEXT NOT NULL DEFAULT '[]',
                is_adult INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (account_id, series_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_series_cat ON series_items(account_id, category_id);
            CREATE INDEX IF NOT EXISTS idx_series_search ON series_items(account_id, search_key);

            CREATE TABLE IF NOT EXISTS vod_details_cache (
                account_id INTEGER NOT NULL,
                stream_id INTEGER NOT NULL,
                details_json TEXT NOT NULL,
                fetched_at INTEGER NOT NULL,
                PRIMARY KEY (account_id, stream_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS series_details_cache (
                account_id INTEGER NOT NULL,
                series_id INTEGER NOT NULL,
                details_json TEXT NOT NULL,
                fetched_at INTEGER NOT NULL,
                PRIMARY KEY (account_id, series_id),
                FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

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
            );
            CREATE INDEX IF NOT EXISTS idx_history_recent ON watch_history(account_id, last_watched_at DESC);
            CREATE INDEX IF NOT EXISTS idx_history_series ON watch_history(account_id, parent_series_id);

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
            );

            CREATE TABLE IF NOT EXISTS search_history (
                query TEXT PRIMARY KEY,
                used_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    // =========================================================================
    // Accounts (Multi-Account + Auto-Login)
    // =========================================================================

    pub fn upsert_account(&self, account: &Account, make_active: bool) -> Result<Account> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        if make_active {
            tx.execute("UPDATE accounts SET is_active = 0", [])?;
        }

        let existing_id: Option<i64> = if account.id > 0 {
            Some(account.id)
        } else {
            tx.query_row(
                "SELECT id FROM accounts WHERE server_url = ?1 AND username = ?2",
                params![account.server_url, account.username],
                |row| row.get(0),
            )
            .optional()?
        };

        let final_id = if let Some(id) = existing_id {
            tx.execute(
                "UPDATE accounts
                 SET name = ?1, server_url = ?2, username = ?3, password = ?4,
                     is_active = CASE WHEN ?5 = 1 THEN 1 ELSE is_active END,
                     exp_date = ?6, status = ?7, max_connections = ?8,
                     active_cons = ?9, is_trial = ?10, server_timezone = ?11,
                     last_sync_at = COALESCE(?12, last_sync_at)
                 WHERE id = ?13",
                params![
                    account.name,
                    account.server_url,
                    account.username,
                    account.password,
                    if make_active { 1 } else { 0 },
                    account.exp_date,
                    account.status,
                    account.max_connections,
                    account.active_cons,
                    if account.is_trial { 1 } else { 0 },
                    account.server_timezone,
                    account.last_sync_at,
                    id,
                ],
            )?;
            id
        } else {
            tx.execute(
                "INSERT INTO accounts (
                    name, server_url, username, password, is_active,
                    exp_date, status, max_connections, active_cons,
                    is_trial, server_timezone, last_sync_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    account.name,
                    account.server_url,
                    account.username,
                    account.password,
                    if make_active { 1 } else { 0 },
                    account.exp_date,
                    account.status,
                    account.max_connections,
                    account.active_cons,
                    if account.is_trial { 1 } else { 0 },
                    account.server_timezone,
                    account.last_sync_at,
                ],
            )?;
            tx.last_insert_rowid()
        };

        tx.commit()?;

        let mut saved = account.clone();
        saved.id = final_id;
        if make_active {
            saved.is_active = true;
        }
        Ok(saved)
    }

    pub fn list_accounts(&self) -> Result<Vec<Account>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, server_url, username, password, is_active, exp_date,
                    status, max_connections, active_cons, is_trial, server_timezone, last_sync_at
             FROM accounts
             ORDER BY is_active DESC, id ASC",
        )?;
        let rows = stmt.query_map([], map_account_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_active_account(&self) -> Result<Option<Account>> {
        let conn = self.conn.lock().unwrap();
        let active: Option<Account> = conn
            .query_row(
                "SELECT id, name, server_url, username, password, is_active, exp_date,
                        status, max_connections, active_cons, is_trial, server_timezone, last_sync_at
                 FROM accounts WHERE is_active = 1 LIMIT 1",
                [],
                map_account_row,
            )
            .optional()?;
        if active.is_some() {
            return Ok(active);
        }
        // Fallback to first saved account if none flagged active
        conn.query_row(
            "SELECT id, name, server_url, username, password, is_active, exp_date,
                    status, max_connections, active_cons, is_trial, server_timezone, last_sync_at
             FROM accounts ORDER BY id ASC LIMIT 1",
            [],
            map_account_row,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn set_active_account(&self, account_id: i64) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("UPDATE accounts SET is_active = 0", [])?;
        tx.execute(
            "UPDATE accounts SET is_active = 1 WHERE id = ?1",
            params![account_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_account(&self, account_id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![account_id])?;
        Ok(())
    }

    pub fn update_account_sync_timestamp(&self, account_id: i64, ts: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE accounts SET last_sync_at = ?1 WHERE id = ?2",
            params![ts, account_id],
        )?;
        Ok(())
    }

    // =========================================================================
    // Catalog Bulk Save & Instant Startup Load
    // =========================================================================

    pub fn replace_catalog(&self, account_id: i64, snapshot: &CatalogSnapshot) -> Result<i64> {
        let now = chrono::Utc::now().timestamp();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;

        tx.execute(
            "DELETE FROM categories WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM live_streams WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM vod_streams WHERE account_id = ?1",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM series_items WHERE account_id = ?1",
            params![account_id],
        )?;

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO categories (account_id, kind, category_id, category_name, parent_id, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for c in snapshot
                .live_categories
                .iter()
                .chain(snapshot.vod_categories.iter())
                .chain(snapshot.series_categories.iter())
            {
                stmt.execute(params![
                    account_id,
                    c.kind.as_str(),
                    c.category_id,
                    c.category_name,
                    c.parent_id,
                    c.position,
                ])?;
            }
        }

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO live_streams (
                    account_id, stream_id, num, name, search_key, category_id,
                    stream_icon, epg_channel_id, added, tv_archive, tv_archive_duration,
                    quality_badge, is_adult
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            )?;
            for s in &snapshot.live_streams {
                stmt.execute(params![
                    account_id,
                    s.stream_id,
                    s.num,
                    s.name,
                    s.search_key,
                    s.category_id,
                    s.stream_icon,
                    s.epg_channel_id,
                    s.added,
                    if s.tv_archive { 1 } else { 0 },
                    s.tv_archive_duration,
                    s.quality_badge,
                    if s.is_adult { 1 } else { 0 },
                ])?;
            }
        }

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO vod_streams (
                    account_id, stream_id, num, name, search_key, category_id,
                    stream_icon, rating, rating_5based, added, container_extension,
                    quality_badge, is_adult, year
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            )?;
            for s in &snapshot.vod_streams {
                stmt.execute(params![
                    account_id,
                    s.stream_id,
                    s.num,
                    s.name,
                    s.search_key,
                    s.category_id,
                    s.stream_icon,
                    s.rating,
                    s.rating_5based,
                    s.added,
                    s.container_extension,
                    s.quality_badge,
                    if s.is_adult { 1 } else { 0 },
                    s.year,
                ])?;
            }
        }

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO series_items (
                    account_id, series_id, num, name, search_key, category_id,
                    cover, plot, cast_members, director, genre, release_date,
                    last_modified, rating, rating_5based, youtube_trailer,
                    backdrop_paths_json, is_adult
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            )?;
            for s in &snapshot.series_items {
                let backdrops =
                    serde_json::to_string(&s.backdrop_paths).unwrap_or_else(|_| "[]".to_string());
                stmt.execute(params![
                    account_id,
                    s.series_id,
                    s.num,
                    s.name,
                    s.search_key,
                    s.category_id,
                    s.cover,
                    s.plot,
                    s.cast,
                    s.director,
                    s.genre,
                    s.release_date,
                    s.last_modified,
                    s.rating,
                    s.rating_5based,
                    s.youtube_trailer,
                    backdrops,
                    if s.is_adult { 1 } else { 0 },
                ])?;
            }
        }

        tx.execute(
            "UPDATE accounts SET last_sync_at = ?1 WHERE id = ?2",
            params![now, account_id],
        )?;

        tx.commit()?;
        Ok(now)
    }

    pub fn load_catalog(&self, account_id: i64) -> Result<CatalogSnapshot> {
        let conn = self.conn.lock().unwrap();

        let mut live_categories = Vec::new();
        let mut vod_categories = Vec::new();
        let mut series_categories = Vec::new();

        {
            let mut stmt = conn.prepare(
                "SELECT kind, category_id, category_name, parent_id, position
                 FROM categories WHERE account_id = ?1 ORDER BY position ASC",
            )?;
            let rows = stmt.query_map(params![account_id], |row| {
                let kind_str: String = row.get(0)?;
                let kind = ContentKind::from_db_str(&kind_str);
                Ok(Category {
                    account_id,
                    kind,
                    category_id: row.get(1)?,
                    category_name: row.get(2)?,
                    parent_id: row.get(3)?,
                    position: row.get(4)?,
                })
            })?;
            for r in rows {
                let c = r?;
                match c.kind {
                    ContentKind::Live => live_categories.push(c),
                    ContentKind::Vod => vod_categories.push(c),
                    ContentKind::Series => series_categories.push(c),
                }
            }
        }

        let mut live_streams = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT stream_id, num, name, search_key, category_id, stream_icon,
                        epg_channel_id, added, tv_archive, tv_archive_duration,
                        quality_badge, is_adult
                 FROM live_streams WHERE account_id = ?1 ORDER BY num ASC, stream_id ASC",
            )?;
            let rows = stmt.query_map(params![account_id], |row| {
                Ok(LiveStream {
                    account_id,
                    stream_id: row.get(0)?,
                    num: row.get(1)?,
                    name: row.get(2)?,
                    search_key: row.get(3)?,
                    category_id: row.get(4)?,
                    stream_icon: row.get(5)?,
                    epg_channel_id: row.get(6)?,
                    added: row.get(7)?,
                    tv_archive: row.get::<_, i64>(8)? != 0,
                    tv_archive_duration: row.get(9)?,
                    quality_badge: row.get(10)?,
                    is_adult: row.get::<_, i64>(11)? != 0,
                })
            })?;
            for r in rows {
                live_streams.push(r?);
            }
        }

        let mut vod_streams = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT stream_id, num, name, search_key, category_id, stream_icon,
                        rating, rating_5based, added, container_extension,
                        quality_badge, is_adult, year
                 FROM vod_streams WHERE account_id = ?1 ORDER BY added DESC, num ASC",
            )?;
            let rows = stmt.query_map(params![account_id], |row| {
                Ok(VodStream {
                    account_id,
                    stream_id: row.get(0)?,
                    num: row.get(1)?,
                    name: row.get(2)?,
                    search_key: row.get(3)?,
                    category_id: row.get(4)?,
                    stream_icon: row.get(5)?,
                    rating: row.get(6)?,
                    rating_5based: row.get(7)?,
                    added: row.get(8)?,
                    container_extension: row.get(9)?,
                    quality_badge: row.get(10)?,
                    is_adult: row.get::<_, i64>(11)? != 0,
                    year: row.get(12)?,
                })
            })?;
            for r in rows {
                vod_streams.push(r?);
            }
        }

        let mut series_items = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT series_id, num, name, search_key, category_id, cover, plot,
                        cast_members, director, genre, release_date, last_modified,
                        rating, rating_5based, youtube_trailer, backdrop_paths_json, is_adult
                 FROM series_items WHERE account_id = ?1 ORDER BY last_modified DESC, num ASC",
            )?;
            let rows = stmt.query_map(params![account_id], |row| {
                let backdrops_json: String = row.get(15)?;
                let backdrop_paths: Vec<String> =
                    serde_json::from_str(&backdrops_json).unwrap_or_default();
                Ok(SeriesItem {
                    account_id,
                    series_id: row.get(0)?,
                    num: row.get(1)?,
                    name: row.get(2)?,
                    search_key: row.get(3)?,
                    category_id: row.get(4)?,
                    cover: row.get(5)?,
                    plot: row.get(6)?,
                    cast: row.get(7)?,
                    director: row.get(8)?,
                    genre: row.get(9)?,
                    release_date: row.get(10)?,
                    last_modified: row.get(11)?,
                    rating: row.get(12)?,
                    rating_5based: row.get(13)?,
                    youtube_trailer: row.get(14)?,
                    backdrop_paths,
                    is_adult: row.get::<_, i64>(16)? != 0,
                })
            })?;
            for r in rows {
                series_items.push(r?);
            }
        }

        Ok(CatalogSnapshot {
            live_categories,
            vod_categories,
            series_categories,
            live_streams,
            vod_streams,
            series_items,
        })
    }

    /// Fast update of only Series categories and Series items (preserving Live/VOD cache).
    pub fn replace_series_only(
        &self,
        account_id: i64,
        categories: &[Category],
        series: &[SeriesItem],
    ) -> Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM categories WHERE account_id = ?1 AND kind = 'series'",
            params![account_id],
        )?;
        tx.execute(
            "DELETE FROM series_items WHERE account_id = ?1",
            params![account_id],
        )?;

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO categories (account_id, kind, category_id, category_name, parent_id, position)
                 VALUES (?1, 'series', ?2, ?3, ?4, ?5)",
            )?;
            for c in categories {
                stmt.execute(params![
                    account_id,
                    c.category_id,
                    c.category_name,
                    c.parent_id,
                    c.position,
                ])?;
            }
        }

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO series_items (
                    account_id, series_id, num, name, search_key, category_id,
                    cover, plot, cast_members, director, genre, release_date,
                    last_modified, rating, rating_5based, youtube_trailer,
                    backdrop_paths_json, is_adult
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            )?;
            for s in series {
                let backdrops =
                    serde_json::to_string(&s.backdrop_paths).unwrap_or_else(|_| "[]".to_string());
                stmt.execute(params![
                    account_id,
                    s.series_id,
                    s.num,
                    s.name,
                    s.search_key,
                    s.category_id,
                    s.cover,
                    s.plot,
                    s.cast,
                    s.director,
                    s.genre,
                    s.release_date,
                    s.last_modified,
                    s.rating,
                    s.rating_5based,
                    s.youtube_trailer,
                    backdrops,
                    if s.is_adult { 1 } else { 0 },
                ])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    // =========================================================================
    // Detail Caches (Movies & Series)
    // =========================================================================

    pub fn save_vod_details(&self, account_id: i64, details: &VodDetails) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(details)?;
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT OR REPLACE INTO vod_details_cache (account_id, stream_id, details_json, fetched_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![account_id, details.stream_id, json, now],
        )?;
        Ok(())
    }

    pub fn get_vod_details(&self, account_id: i64, stream_id: i64) -> Result<Option<VodDetails>> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT details_json FROM vod_details_cache WHERE account_id = ?1 AND stream_id = ?2",
                params![account_id, stream_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub fn save_series_details(&self, account_id: i64, details: &SeriesDetails) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(details)?;
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT OR REPLACE INTO series_details_cache (account_id, series_id, details_json, fetched_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![account_id, details.series_id, json, now],
        )?;
        Ok(())
    }

    pub fn get_series_details(
        &self,
        account_id: i64,
        series_id: i64,
    ) -> Result<Option<SeriesDetails>> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT details_json FROM series_details_cache WHERE account_id = ?1 AND series_id = ?2",
                params![account_id, series_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
    }

    // =========================================================================
    // Watch History & Resume Playback Progress
    // =========================================================================

    pub fn upsert_watch_history(&self, entry: &WatchHistoryEntry) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let completed = if entry.kind == ContentKind::Live {
            false
        } else if entry.duration_secs > 10.0 {
            (entry.position_secs / entry.duration_secs) >= COMPLETION_THRESHOLD_RATIO
        } else {
            entry.completed
        };

        conn.execute(
            "INSERT INTO watch_history (
                account_id, kind, item_id, parent_series_id, season_num, episode_num,
                title, subtitle, poster_url, stream_url, container_ext,
                position_secs, duration_secs, completed, watch_count, last_watched_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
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
                last_watched_at = excluded.last_watched_at",
            params![
                entry.account_id,
                entry.kind.as_str(),
                entry.item_id,
                entry.parent_series_id,
                entry.season_num.map(i64::from),
                entry.episode_num.map(i64::from),
                entry.title,
                entry.subtitle,
                entry.poster_url,
                entry.stream_url,
                entry.container_ext,
                entry.position_secs.max(0.0),
                entry.duration_secs.max(0.0),
                if completed { 1 } else { 0 },
                entry.watch_count.max(1),
                entry.last_watched_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_watch_history_item(
        &self,
        account_id: i64,
        kind: ContentKind,
        item_id: i64,
    ) -> Result<Option<WatchHistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT account_id, kind, item_id, parent_series_id, season_num, episode_num,
                    title, subtitle, poster_url, stream_url, container_ext,
                    position_secs, duration_secs, completed, watch_count, last_watched_at
             FROM watch_history
             WHERE account_id = ?1 AND kind = ?2 AND item_id = ?3",
            params![account_id, kind.as_str(), item_id],
            map_history_row,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_watch_history(
        &self,
        account_id: i64,
        kind_filter: Option<ContentKind>,
        limit: usize,
    ) -> Result<Vec<WatchHistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut out = Vec::new();
        if let Some(kind) = kind_filter {
            let mut stmt = conn.prepare(
                "SELECT account_id, kind, item_id, parent_series_id, season_num, episode_num,
                        title, subtitle, poster_url, stream_url, container_ext,
                        position_secs, duration_secs, completed, watch_count, last_watched_at
                 FROM watch_history
                 WHERE account_id = ?1 AND kind = ?2
                 ORDER BY last_watched_at DESC
                 LIMIT ?3",
            )?;
            let rows = stmt.query_map(
                params![account_id, kind.as_str(), limit as i64],
                map_history_row,
            )?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT account_id, kind, item_id, parent_series_id, season_num, episode_num,
                        title, subtitle, poster_url, stream_url, container_ext,
                        position_secs, duration_secs, completed, watch_count, last_watched_at
                 FROM watch_history
                 WHERE account_id = ?1
                 ORDER BY last_watched_at DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![account_id, limit as i64], map_history_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    /// Returns incomplete Movies and Series episodes with progress > 15s (or any saved progress) for "İzlemeye Devam Et".
    pub fn list_continue_watching(
        &self,
        account_id: i64,
        limit: usize,
    ) -> Result<Vec<WatchHistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT account_id, kind, item_id, parent_series_id, season_num, episode_num,
                    title, subtitle, poster_url, stream_url, container_ext,
                    position_secs, duration_secs, completed, watch_count, last_watched_at
             FROM watch_history
             WHERE account_id = ?1
               AND kind IN ('vod', 'series')
               AND completed = 0
               AND position_secs >= 1.0
             ORDER BY last_watched_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![account_id, limit as i64], map_history_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn episode_progress_map(
        &self,
        account_id: i64,
        series_id: i64,
    ) -> Result<HashMap<i64, WatchHistoryEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT account_id, kind, item_id, parent_series_id, season_num, episode_num,
                    title, subtitle, poster_url, stream_url, container_ext,
                    position_secs, duration_secs, completed, watch_count, last_watched_at
             FROM watch_history
             WHERE account_id = ?1 AND kind = 'series' AND parent_series_id = ?2",
        )?;
        let rows = stmt.query_map(params![account_id, series_id], map_history_row)?;
        let mut map = HashMap::new();
        for r in rows {
            let e = r?;
            map.insert(e.item_id, e);
        }
        Ok(map)
    }

    pub fn remove_history_item(
        &self,
        account_id: i64,
        kind: ContentKind,
        item_id: i64,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM watch_history WHERE account_id = ?1 AND kind = ?2 AND item_id = ?3",
            params![account_id, kind.as_str(), item_id],
        )?;
        Ok(())
    }

    pub fn clear_watch_history(&self, account_id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM watch_history WHERE account_id = ?1",
            params![account_id],
        )?;
        Ok(())
    }

    // =========================================================================
    // Favorites
    // =========================================================================

    pub fn toggle_favorite(
        &self,
        account_id: i64,
        kind: ContentKind,
        item_id: i64,
        title: &str,
        poster_url: &str,
        category_name: &str,
    ) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM favorites WHERE account_id = ?1 AND kind = ?2 AND item_id = ?3",
                params![account_id, kind.as_str(), item_id],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false);

        if exists {
            conn.execute(
                "DELETE FROM favorites WHERE account_id = ?1 AND kind = ?2 AND item_id = ?3",
                params![account_id, kind.as_str(), item_id],
            )?;
            Ok(false)
        } else {
            let now = chrono::Utc::now().timestamp();
            conn.execute(
                "INSERT INTO favorites (account_id, kind, item_id, title, poster_url, category_name, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![account_id, kind.as_str(), item_id, title, poster_url, category_name, now],
            )?;
            Ok(true)
        }
    }

    pub fn list_favorites(&self, account_id: i64) -> Result<Vec<FavoriteEntry>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT account_id, kind, item_id, title, poster_url, category_name, added_at
             FROM favorites WHERE account_id = ?1 ORDER BY added_at DESC",
        )?;
        let rows = stmt.query_map(params![account_id], |row| {
            let kind_str: String = row.get(1)?;
            Ok(FavoriteEntry {
                account_id: row.get(0)?,
                kind: ContentKind::from_db_str(&kind_str),
                item_id: row.get(2)?,
                title: row.get(3)?,
                poster_url: row.get(4)?,
                category_name: row.get(5)?,
                added_at: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // =========================================================================
    // Search History & App Settings
    // =========================================================================

    pub fn record_search_query(&self, query: &str) -> Result<()> {
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(());
        }
        let conn = self.conn.lock().unwrap();
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT OR REPLACE INTO search_history (query, used_at) VALUES (?1, ?2)",
            params![trimmed, now],
        )?;
        conn.execute(
            "DELETE FROM search_history WHERE query NOT IN (
                SELECT query FROM search_history ORDER BY used_at DESC LIMIT 15
             )",
            [],
        )?;
        Ok(())
    }

    pub fn list_search_history(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT query FROM search_history ORDER BY used_at DESC LIMIT 15")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn clear_search_history(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM search_history", [])?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let mut settings: AppSettings = raw
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();

        // One-time v2 GPU upgrade migration: switch old v1 default Hd720p -> Native GPU scaling
        let migrated: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'gpu_v2_migrated'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        if migrated.is_none() {
            if raw.is_some()
                && settings.resolution_preset == crate::models::ResolutionPreset::Hd720p
            {
                settings.resolution_preset = crate::models::ResolutionPreset::Native;
                settings.hwaccel = crate::models::HwAccelMode::Auto;
                if let Ok(json) = serde_json::to_string(&settings) {
                    let _ = conn.execute(
                        "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('app_settings', ?1)",
                        params![json],
                    );
                }
            }
            let _ = conn.execute(
                "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('gpu_v2_migrated', '1')",
                [],
            );
        }

        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('app_settings', ?1)",
            params![json],
        )?;
        Ok(())
    }
}

fn map_account_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        id: row.get(0)?,
        name: row.get(1)?,
        server_url: row.get(2)?,
        username: row.get(3)?,
        password: row.get(4)?,
        is_active: row.get::<_, i64>(5)? != 0,
        exp_date: row.get(6)?,
        status: row.get(7)?,
        max_connections: row.get(8)?,
        active_cons: row.get(9)?,
        is_trial: row.get::<_, i64>(10)? != 0,
        server_timezone: row.get(11)?,
        last_sync_at: row.get(12)?,
    })
}

fn map_history_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<WatchHistoryEntry> {
    let kind_str: String = row.get(1)?;
    Ok(WatchHistoryEntry {
        account_id: row.get(0)?,
        kind: ContentKind::from_db_str(&kind_str),
        item_id: row.get(2)?,
        parent_series_id: row.get(3)?,
        season_num: row.get::<_, Option<i64>>(4)?.map(|v| v.max(0) as u32),
        episode_num: row.get::<_, Option<i64>>(5)?.map(|v| v.max(0) as u32),
        title: row.get(6)?,
        subtitle: row.get(7)?,
        poster_url: row.get(8)?,
        stream_url: row.get(9)?,
        container_ext: row.get(10)?,
        position_secs: row.get(11)?,
        duration_secs: row.get(12)?,
        completed: row.get::<_, i64>(13)? != 0,
        watch_count: row.get(14)?,
        last_watched_at: row.get(15)?,
    })
}
