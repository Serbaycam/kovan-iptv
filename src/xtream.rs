use crate::models::{
    Account, CatalogSnapshot, Category, ContentKind, EpgEntry, Episode, LiveFormat, LiveStream,
    SeriesDetails, SeriesItem, SeriesSeasonInfo, VodDetails, VodStream,
};
use crate::util::{
    decode_epg_text, detect_quality_badge, extract_year, is_adult_name, normalize_search_text,
    normalize_server_url, parse_duration_secs,
};
use crate::xtream_serde::{
    de_bool_loose, de_episodes_map, de_f64_loose, de_i64_loose, de_opt_i64_loose,
    de_opt_obj_or_empty_seq, de_str_loose, de_string_vec_loose, de_vec_or_map, parse_xtream_list,
};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::time::Duration;
use thiserror::Error;
use tokio::sync::mpsc;

#[derive(Debug, Error)]
pub enum XtreamError {
    #[error("Sunucu adresi geçersiz: {0}")]
    InvalidUrl(String),
    #[error("Sunucuya bağlanılamadı: {0}")]
    Network(String),
    #[error("Sunucu hata döndürdü (HTTP {0})")]
    HttpStatus(u16),
    #[error("Kullanıcı adı veya şifre hatalı.")]
    AuthFailed,
    #[error("Hesap aktif değil (Durum: {0}).")]
    AccountInactive(String),
    #[error("Sunucudan gelen veri ayrıştırılamadı: {0}")]
    ParseError(String),
}

#[derive(Debug, Clone)]
pub struct SyncProgress {
    pub message: String,
    pub fraction: f32,
}

#[derive(Debug, Clone)]
pub struct XtreamClient {
    http: reqwest::Client,
    user_agent: String,
}

impl XtreamClient {
    pub fn new(user_agent: &str) -> Result<Self, XtreamError> {
        let ua = if user_agent.trim().is_empty() {
            "VLC/3.0.20 LibVLC/3.0.20".to_string()
        } else {
            user_agent.trim().to_string()
        };
        let http = reqwest::Client::builder()
            .user_agent(&ua)
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(90))
            .gzip(true)
            .build()
            .map_err(|e| XtreamError::Network(e.to_string()))?;
        Ok(Self {
            http,
            user_agent: ua,
        })
    }

    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    fn api_url(account: &Account) -> Result<String, XtreamError> {
        let base = normalize_server_url(&account.server_url);
        if base.is_empty() {
            return Err(XtreamError::InvalidUrl(
                "Sunucu adresi boş olamaz".to_string(),
            ));
        }
        Ok(format!("{base}/player_api.php"))
    }

    async fn get_text(
        &self,
        account: &Account,
        extra_params: &[(&str, &str)],
    ) -> Result<String, XtreamError> {
        let url = Self::api_url(account)?;
        let mut params: Vec<(&str, &str)> = vec![
            ("username", account.username.as_str()),
            ("password", account.password.as_str()),
        ];
        params.extend_from_slice(extra_params);

        let resp = self
            .http
            .get(&url)
            .query(&params)
            .send()
            .await
            .map_err(|e| XtreamError::Network(e.to_string()))?;

        let status = resp.status();
        if !status.is_success() {
            return Err(XtreamError::HttpStatus(status.as_u16()));
        }

        resp.text()
            .await
            .map_err(|e| XtreamError::Network(e.to_string()))
    }

    /// Authenticates an account against `player_api.php` and returns enriched account metadata.
    pub async fn authenticate(&self, account: &Account) -> Result<Account, XtreamError> {
        let raw = self.get_text(account, &[]).await?;
        let parsed: RawAuthResponse =
            serde_json::from_str(&raw).map_err(|e| XtreamError::ParseError(e.to_string()))?;

        let user = parsed.user_info.ok_or(XtreamError::AuthFailed)?;
        if user.auth == 0 {
            return Err(XtreamError::AuthFailed);
        }

        let status_clean = if user.status.trim().is_empty() {
            "Active".to_string()
        } else {
            user.status.trim().to_string()
        };

        let status_lower = status_clean.to_ascii_lowercase();
        if status_lower == "expired" || status_lower == "banned" || status_lower == "disabled" {
            return Err(XtreamError::AccountInactive(status_clean));
        }

        let mut updated = account.clone();
        updated.server_url = normalize_server_url(&account.server_url);
        updated.status = status_clean;
        updated.exp_date = user.exp_date;
        updated.max_connections = user.max_connections.max(1);
        updated.active_cons = user.active_cons.max(0);
        updated.is_trial = user.is_trial;
        if let Some(srv) = parsed.server_info {
            updated.server_timezone = srv.timezone;
        }
        Ok(updated)
    }

    /// Fetches all categories and Live/VOD/Series streams for an account with progress reporting.
    pub async fn fetch_full_catalog(
        &self,
        account: &Account,
        progress_tx: Option<mpsc::UnboundedSender<SyncProgress>>,
    ) -> Result<CatalogSnapshot, XtreamError> {
        let send_progress = |msg: &str, frac: f32| {
            if let Some(tx) = &progress_tx {
                let _ = tx.send(SyncProgress {
                    message: msg.to_string(),
                    fraction: frac,
                });
            }
        };

        send_progress("Kategoriler indiriliyor...", 0.12);

        let (live_cat_raw, vod_cat_raw, series_cat_raw) = tokio::try_join!(
            self.get_text(account, &[("action", "get_live_categories")]),
            self.get_text(account, &[("action", "get_vod_categories")]),
            self.get_text(account, &[("action", "get_series_categories")]),
        )?;

        let live_categories =
            parse_categories(account.id, ContentKind::Live, &live_cat_raw).unwrap_or_default();
        let vod_categories =
            parse_categories(account.id, ContentKind::Vod, &vod_cat_raw).unwrap_or_default();
        let series_categories =
            parse_categories(account.id, ContentKind::Series, &series_cat_raw).unwrap_or_default();

        let adult_live_cats: HashSet<String> = live_categories
            .iter()
            .filter(|c| is_adult_name(&c.category_name))
            .map(|c| c.category_id.clone())
            .collect();
        let adult_vod_cats: HashSet<String> = vod_categories
            .iter()
            .filter(|c| is_adult_name(&c.category_name))
            .map(|c| c.category_id.clone())
            .collect();
        let adult_series_cats: HashSet<String> = series_categories
            .iter()
            .filter(|c| is_adult_name(&c.category_name))
            .map(|c| c.category_id.clone())
            .collect();

        send_progress("Canlı TV, Film ve Dizi listeleri indiriliyor...", 0.35);

        let (live_raw, vod_raw, series_raw) = tokio::try_join!(
            self.get_text(account, &[("action", "get_live_streams")]),
            self.get_text(account, &[("action", "get_vod_streams")]),
            self.get_text(account, &[("action", "get_series")]),
        )?;

        send_progress("Canlı TV kanalları işleniyor...", 0.65);
        let live_streams = parse_live_streams(account.id, &live_raw, &adult_live_cats)
            .map_err(|e| XtreamError::ParseError(format!("Canlı TV: {e}")))?;

        send_progress("Film arşivi işleniyor...", 0.78);
        let vod_streams = parse_vod_streams(account.id, &vod_raw, &adult_vod_cats)
            .map_err(|e| XtreamError::ParseError(format!("Filmler: {e}")))?;

        send_progress("Dizi kataloğu işleniyor...", 0.88);
        let series_items = parse_series_items(account.id, &series_raw, &adult_series_cats)
            .map_err(|e| XtreamError::ParseError(format!("Diziler: {e}")))?;

        send_progress("Katalog veritabanına kaydediliyor...", 0.94);

        Ok(CatalogSnapshot {
            live_categories,
            vod_categories,
            series_categories,
            live_streams,
            vod_streams,
            series_items,
        })
    }

    /// Fast series-only sync (~2s) used to auto-repair accounts missing cached series without re-downloading 70k+ VODs.
    pub async fn fetch_series_catalog_only(
        &self,
        account: &Account,
    ) -> Result<(Vec<Category>, Vec<SeriesItem>), XtreamError> {
        let (series_cat_raw, series_raw) = tokio::try_join!(
            self.get_text(account, &[("action", "get_series_categories")]),
            self.get_text(account, &[("action", "get_series")]),
        )?;
        let series_categories =
            parse_categories(account.id, ContentKind::Series, &series_cat_raw).unwrap_or_default();
        let adult_series_cats: HashSet<String> = series_categories
            .iter()
            .filter(|c| is_adult_name(&c.category_name))
            .map(|c| c.category_id.clone())
            .collect();
        let series_items = parse_series_items(account.id, &series_raw, &adult_series_cats)
            .map_err(|e| XtreamError::ParseError(format!("Diziler: {e}")))?;
        Ok((series_categories, series_items))
    }

    pub async fn fetch_vod_info(
        &self,
        account: &Account,
        vod_id: i64,
    ) -> Result<VodDetails, XtreamError> {
        let vod_id_s = vod_id.to_string();
        let raw = self
            .get_text(
                account,
                &[("action", "get_vod_info"), ("vod_id", vod_id_s.as_str())],
            )
            .await?;
        parse_vod_info(vod_id, &raw).map_err(|e| XtreamError::ParseError(e.to_string()))
    }

    pub async fn fetch_series_info(
        &self,
        account: &Account,
        series_id: i64,
    ) -> Result<SeriesDetails, XtreamError> {
        let series_id_s = series_id.to_string();
        let raw = self
            .get_text(
                account,
                &[
                    ("action", "get_series_info"),
                    ("series_id", series_id_s.as_str()),
                ],
            )
            .await?;
        parse_series_info(series_id, &raw).map_err(|e| XtreamError::ParseError(e.to_string()))
    }

    pub async fn fetch_short_epg(
        &self,
        account: &Account,
        stream_id: i64,
        limit: usize,
    ) -> Result<Vec<EpgEntry>, XtreamError> {
        let stream_id_s = stream_id.to_string();
        let limit_s = limit.to_string();
        let raw = self
            .get_text(
                account,
                &[
                    ("action", "get_short_epg"),
                    ("stream_id", stream_id_s.as_str()),
                    ("limit", limit_s.as_str()),
                ],
            )
            .await?;
        parse_short_epg(&raw).map_err(|e| XtreamError::ParseError(e.to_string()))
    }

    pub fn live_stream_url(account: &Account, stream_id: i64, format: LiveFormat) -> String {
        let base = normalize_server_url(&account.server_url);
        let ext = match format {
            LiveFormat::Ts => "ts",
            LiveFormat::Hls => "m3u8",
        };
        format!(
            "{base}/live/{}/{}/{stream_id}.{ext}",
            account.username, account.password
        )
    }

    pub fn timeshift_stream_url(
        account: &Account,
        stream_id: i64,
        start_utc_ts: i64,
        duration_mins: i64,
    ) -> String {
        let base = normalize_server_url(&account.server_url);
        let start_str = chrono::DateTime::from_timestamp(start_utc_ts, 0)
            .map(|dt| dt.format("%Y-%m-%d:%H-%M").to_string())
            .unwrap_or_else(|| "2026-01-01:00-00".to_string());
        let dur = duration_mins.max(1);
        format!(
            "{base}/timeshift/{}/{}/{dur}/{start_str}/{stream_id}.ts",
            account.username, account.password
        )
    }

    pub fn vod_stream_url(account: &Account, stream_id: i64, container_ext: &str) -> String {
        let base = normalize_server_url(&account.server_url);
        let ext = if container_ext.trim().is_empty() {
            "mp4"
        } else {
            container_ext.trim().trim_start_matches('.')
        };
        format!(
            "{base}/movie/{}/{}/{stream_id}.{ext}",
            account.username, account.password
        )
    }

    pub fn series_episode_url(account: &Account, episode_id: i64, container_ext: &str) -> String {
        let base = normalize_server_url(&account.server_url);
        let ext = if container_ext.trim().is_empty() {
            "mp4"
        } else {
            container_ext.trim().trim_start_matches('.')
        };
        format!(
            "{base}/series/{}/{}/{episode_id}.{ext}",
            account.username, account.password
        )
    }
}

// ============================================================================
// Raw Xtream JSON DTOs & Public Parsers (also directly unit-testable!)
// ============================================================================

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawAuthResponse {
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    user_info: Option<RawUserInfo>,
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    server_info: Option<RawServerInfo>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawUserInfo {
    #[serde(deserialize_with = "de_i64_loose")]
    auth: i64,
    #[serde(deserialize_with = "de_str_loose")]
    status: String,
    #[serde(deserialize_with = "de_opt_i64_loose")]
    exp_date: Option<i64>,
    #[serde(deserialize_with = "de_bool_loose")]
    is_trial: bool,
    #[serde(deserialize_with = "de_i64_loose")]
    active_cons: i64,
    #[serde(deserialize_with = "de_i64_loose")]
    max_connections: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawServerInfo {
    #[serde(deserialize_with = "de_str_loose")]
    timezone: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawCategory {
    #[serde(deserialize_with = "de_str_loose")]
    category_id: String,
    #[serde(deserialize_with = "de_str_loose")]
    category_name: String,
    #[serde(deserialize_with = "de_i64_loose")]
    parent_id: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawLiveStream {
    #[serde(deserialize_with = "de_i64_loose")]
    num: i64,
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_i64_loose")]
    stream_id: i64,
    #[serde(deserialize_with = "de_str_loose")]
    stream_icon: String,
    #[serde(deserialize_with = "de_str_loose")]
    epg_channel_id: String,
    #[serde(deserialize_with = "de_i64_loose")]
    added: i64,
    #[serde(deserialize_with = "de_bool_loose")]
    is_adult: bool,
    #[serde(deserialize_with = "de_str_loose")]
    category_id: String,
    #[serde(deserialize_with = "de_bool_loose")]
    tv_archive: bool,
    #[serde(deserialize_with = "de_i64_loose")]
    tv_archive_duration: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawVodStream {
    #[serde(deserialize_with = "de_i64_loose")]
    num: i64,
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_i64_loose")]
    stream_id: i64,
    #[serde(deserialize_with = "de_str_loose")]
    stream_icon: String,
    #[serde(deserialize_with = "de_str_loose")]
    rating: String,
    #[serde(deserialize_with = "de_f64_loose")]
    rating_5based: f64,
    #[serde(deserialize_with = "de_i64_loose")]
    added: i64,
    #[serde(deserialize_with = "de_bool_loose")]
    is_adult: bool,
    #[serde(deserialize_with = "de_str_loose")]
    category_id: String,
    #[serde(deserialize_with = "de_str_loose")]
    container_extension: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawSeriesItem {
    #[serde(deserialize_with = "de_i64_loose")]
    num: i64,
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_str_loose")]
    title: String,
    #[serde(deserialize_with = "de_str_loose")]
    year: String,
    #[serde(deserialize_with = "de_i64_loose")]
    series_id: i64,
    #[serde(deserialize_with = "de_str_loose")]
    cover: String,
    #[serde(deserialize_with = "de_str_loose")]
    plot: String,
    #[serde(deserialize_with = "de_str_loose")]
    cast: String,
    #[serde(deserialize_with = "de_str_loose")]
    director: String,
    #[serde(deserialize_with = "de_str_loose")]
    genre: String,
    #[serde(deserialize_with = "de_str_loose")]
    release_date: String,
    #[serde(rename = "releaseDate", deserialize_with = "de_str_loose")]
    release_date_camel: String,
    #[serde(rename = "releasedate", deserialize_with = "de_str_loose")]
    release_date_compact: String,
    #[serde(deserialize_with = "de_i64_loose")]
    last_modified: i64,
    #[serde(deserialize_with = "de_str_loose")]
    rating: String,
    #[serde(deserialize_with = "de_f64_loose")]
    rating_5based: f64,
    #[serde(deserialize_with = "de_string_vec_loose")]
    backdrop_path: Vec<String>,
    #[serde(deserialize_with = "de_str_loose")]
    youtube_trailer: String,
    #[serde(deserialize_with = "de_str_loose")]
    category_id: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawVodInfoResponse {
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    info: Option<RawVodInfo>,
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    movie_data: Option<RawVodMovieData>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawVodInfo {
    #[serde(deserialize_with = "de_str_loose")]
    tmdb_id: String,
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_str_loose")]
    movie_image: String,
    #[serde(deserialize_with = "de_str_loose")]
    cover_big: String,
    #[serde(deserialize_with = "de_str_loose")]
    plot: String,
    #[serde(deserialize_with = "de_str_loose")]
    description: String,
    #[serde(deserialize_with = "de_str_loose")]
    cast: String,
    #[serde(deserialize_with = "de_str_loose")]
    actors: String,
    #[serde(deserialize_with = "de_str_loose")]
    director: String,
    #[serde(deserialize_with = "de_str_loose")]
    genre: String,
    #[serde(deserialize_with = "de_str_loose")]
    release_date: String,
    #[serde(rename = "releaseDate", deserialize_with = "de_str_loose")]
    release_date_camel: String,
    #[serde(rename = "releasedate", deserialize_with = "de_str_loose")]
    release_date_compact: String,
    #[serde(deserialize_with = "de_str_loose")]
    duration: String,
    #[serde(deserialize_with = "de_f64_loose")]
    duration_secs: f64,
    #[serde(deserialize_with = "de_str_loose")]
    rating: String,
    #[serde(deserialize_with = "de_str_loose")]
    youtube_trailer: String,
    #[serde(deserialize_with = "de_string_vec_loose")]
    backdrop_path: Vec<String>,
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    video: Option<RawCodecInfo>,
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    audio: Option<RawCodecInfo>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawCodecInfo {
    #[serde(deserialize_with = "de_str_loose")]
    codec_name: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawVodMovieData {
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_str_loose")]
    container_extension: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawSeriesInfoResponse {
    #[serde(deserialize_with = "de_vec_or_map")]
    seasons: Vec<RawSeason>,
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    info: Option<RawSeriesInfoBody>,
    #[serde(deserialize_with = "de_episodes_map")]
    episodes: BTreeMap<u32, Vec<RawEpisode>>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawSeason {
    #[serde(deserialize_with = "de_i64_loose")]
    season_number: i64,
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_str_loose")]
    cover: String,
    #[serde(deserialize_with = "de_str_loose")]
    cover_big: String,
    #[serde(deserialize_with = "de_i64_loose")]
    episode_count: i64,
    #[serde(deserialize_with = "de_str_loose")]
    air_date: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawSeriesInfoBody {
    #[serde(deserialize_with = "de_str_loose")]
    name: String,
    #[serde(deserialize_with = "de_str_loose")]
    title: String,
    #[serde(deserialize_with = "de_str_loose")]
    year: String,
    #[serde(deserialize_with = "de_str_loose")]
    cover: String,
    #[serde(deserialize_with = "de_str_loose")]
    plot: String,
    #[serde(deserialize_with = "de_str_loose")]
    cast: String,
    #[serde(deserialize_with = "de_str_loose")]
    director: String,
    #[serde(deserialize_with = "de_str_loose")]
    genre: String,
    #[serde(deserialize_with = "de_str_loose")]
    release_date: String,
    #[serde(rename = "releaseDate", deserialize_with = "de_str_loose")]
    release_date_camel: String,
    #[serde(rename = "releasedate", deserialize_with = "de_str_loose")]
    release_date_compact: String,
    #[serde(deserialize_with = "de_str_loose")]
    rating: String,
    #[serde(deserialize_with = "de_str_loose")]
    youtube_trailer: String,
    #[serde(deserialize_with = "de_string_vec_loose")]
    backdrop_path: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawEpisode {
    #[serde(deserialize_with = "de_i64_loose")]
    id: i64,
    #[serde(deserialize_with = "de_i64_loose")]
    episode_num: i64,
    #[serde(deserialize_with = "de_i64_loose")]
    season: i64,
    #[serde(deserialize_with = "de_str_loose")]
    title: String,
    #[serde(deserialize_with = "de_str_loose")]
    container_extension: String,
    #[serde(deserialize_with = "de_i64_loose")]
    added: i64,
    #[serde(deserialize_with = "de_opt_obj_or_empty_seq")]
    info: Option<RawEpisodeInfo>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawEpisodeInfo {
    #[serde(deserialize_with = "de_str_loose")]
    plot: String,
    #[serde(deserialize_with = "de_str_loose")]
    duration: String,
    #[serde(deserialize_with = "de_f64_loose")]
    duration_secs: f64,
    #[serde(deserialize_with = "de_str_loose")]
    movie_image: String,
    #[serde(deserialize_with = "de_str_loose")]
    rating: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawEpgResponse {
    #[serde(deserialize_with = "de_vec_or_map")]
    epg_listings: Vec<RawEpgListing>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct RawEpgListing {
    #[serde(deserialize_with = "de_str_loose")]
    id: String,
    #[serde(deserialize_with = "de_str_loose")]
    epg_id: String,
    #[serde(deserialize_with = "de_str_loose")]
    title: String,
    #[serde(deserialize_with = "de_str_loose")]
    lang: String,
    #[serde(deserialize_with = "de_str_loose")]
    description: String,
    #[serde(deserialize_with = "de_i64_loose")]
    start_timestamp: i64,
    #[serde(deserialize_with = "de_i64_loose")]
    stop_timestamp: i64,
    #[serde(deserialize_with = "de_bool_loose")]
    has_archive: bool,
}

pub fn parse_categories(
    account_id: i64,
    kind: ContentKind,
    raw_json: &str,
) -> Result<Vec<Category>, serde_json::Error> {
    let raw_list: Vec<RawCategory> = parse_xtream_list(raw_json)?;
    Ok(raw_list
        .into_iter()
        .enumerate()
        .filter(|(_, c)| !c.category_id.is_empty())
        .map(|(idx, c)| Category {
            account_id,
            kind,
            category_id: c.category_id,
            category_name: c.category_name.trim().to_string(),
            parent_id: c.parent_id,
            position: idx as i64,
        })
        .collect())
}

pub fn parse_live_streams(
    account_id: i64,
    raw_json: &str,
    adult_categories: &HashSet<String>,
) -> Result<Vec<LiveStream>, serde_json::Error> {
    let raw_list: Vec<RawLiveStream> = parse_xtream_list(raw_json)?;
    Ok(raw_list
        .into_iter()
        .filter(|s| s.stream_id > 0)
        .map(|s| {
            let name = s.name.trim().to_string();
            let search_key = normalize_search_text(&name);
            let quality_badge = detect_quality_badge(&name);
            let is_adult =
                s.is_adult || is_adult_name(&name) || adult_categories.contains(&s.category_id);
            LiveStream {
                account_id,
                stream_id: s.stream_id,
                num: s.num,
                name,
                search_key,
                category_id: s.category_id,
                stream_icon: s.stream_icon.trim().to_string(),
                epg_channel_id: s.epg_channel_id.trim().to_string(),
                added: s.added,
                tv_archive: s.tv_archive,
                tv_archive_duration: s.tv_archive_duration,
                quality_badge,
                is_adult,
            }
        })
        .collect())
}

pub fn parse_vod_streams(
    account_id: i64,
    raw_json: &str,
    adult_categories: &HashSet<String>,
) -> Result<Vec<VodStream>, serde_json::Error> {
    let raw_list: Vec<RawVodStream> = parse_xtream_list(raw_json)?;
    Ok(raw_list
        .into_iter()
        .filter(|s| s.stream_id > 0)
        .map(|s| {
            let name = s.name.trim().to_string();
            let search_key = normalize_search_text(&name);
            let quality_badge = detect_quality_badge(&name);
            let year = extract_year(&name);
            let is_adult =
                s.is_adult || is_adult_name(&name) || adult_categories.contains(&s.category_id);
            let ext = if s.container_extension.trim().is_empty() {
                "mp4".to_string()
            } else {
                s.container_extension.trim().to_string()
            };
            VodStream {
                account_id,
                stream_id: s.stream_id,
                num: s.num,
                name,
                search_key,
                category_id: s.category_id,
                stream_icon: s.stream_icon.trim().to_string(),
                rating: s.rating.trim().to_string(),
                rating_5based: s.rating_5based,
                added: s.added,
                container_extension: ext,
                quality_badge,
                is_adult,
                year,
            }
        })
        .collect())
}

pub fn parse_series_items(
    account_id: i64,
    raw_json: &str,
    adult_categories: &HashSet<String>,
) -> Result<Vec<SeriesItem>, serde_json::Error> {
    let raw_list: Vec<RawSeriesItem> = parse_xtream_list(raw_json)?;
    Ok(raw_list
        .into_iter()
        .filter(|s| s.series_id > 0)
        .map(|s| {
            let name = first_non_empty(&[&s.name, &s.title]);
            let search_key = normalize_search_text(&name);
            let is_adult = is_adult_name(&name) || adult_categories.contains(&s.category_id);
            let release_date = first_non_empty(&[
                &s.release_date,
                &s.release_date_camel,
                &s.release_date_compact,
                &s.year,
            ]);
            SeriesItem {
                account_id,
                series_id: s.series_id,
                num: s.num,
                name,
                search_key,
                category_id: s.category_id,
                cover: s.cover.trim().to_string(),
                plot: s.plot.trim().to_string(),
                cast: s.cast.trim().to_string(),
                director: s.director.trim().to_string(),
                genre: s.genre.trim().to_string(),
                release_date,
                last_modified: s.last_modified,
                rating: s.rating.trim().to_string(),
                rating_5based: s.rating_5based,
                youtube_trailer: s.youtube_trailer.trim().to_string(),
                backdrop_paths: s.backdrop_path,
                is_adult,
            }
        })
        .collect())
}

pub fn parse_vod_info(vod_id: i64, raw_json: &str) -> Result<VodDetails, serde_json::Error> {
    let parsed: RawVodInfoResponse = serde_json::from_str(raw_json)?;
    let info = parsed.info.unwrap_or_default();
    let movie_data = parsed.movie_data.unwrap_or_default();

    let plot = if !info.plot.trim().is_empty() {
        info.plot.trim().to_string()
    } else {
        info.description.trim().to_string()
    };
    let cast = if !info.cast.trim().is_empty() {
        info.cast.trim().to_string()
    } else {
        info.actors.trim().to_string()
    };
    let poster_url = if !info.cover_big.trim().is_empty() {
        info.cover_big.trim().to_string()
    } else {
        info.movie_image.trim().to_string()
    };
    let duration_secs = if info.duration_secs > 0.0 {
        info.duration_secs
    } else {
        parse_duration_secs(&info.duration).unwrap_or(0.0)
    };
    let name = if !info.name.trim().is_empty() {
        info.name.trim().to_string()
    } else {
        movie_data.name.trim().to_string()
    };
    let container_extension = if !movie_data.container_extension.trim().is_empty() {
        movie_data.container_extension.trim().to_string()
    } else {
        "mp4".to_string()
    };

    Ok(VodDetails {
        stream_id: vod_id,
        name,
        plot,
        cast,
        director: info.director.trim().to_string(),
        genre: info.genre.trim().to_string(),
        release_date: first_non_empty(&[
            &info.release_date,
            &info.release_date_camel,
            &info.release_date_compact,
        ]),
        duration: info.duration.trim().to_string(),
        duration_secs,
        rating: info.rating.trim().to_string(),
        youtube_trailer: info.youtube_trailer.trim().to_string(),
        backdrop_paths: info.backdrop_path,
        poster_url,
        tmdb_id: info.tmdb_id.trim().to_string(),
        container_extension,
        video_codec: info.video.map(|v| v.codec_name).unwrap_or_default(),
        audio_codec: info.audio.map(|a| a.codec_name).unwrap_or_default(),
    })
}

pub fn parse_series_info(
    series_id: i64,
    raw_json: &str,
) -> Result<SeriesDetails, serde_json::Error> {
    let parsed: RawSeriesInfoResponse = serde_json::from_str(raw_json)?;
    let info = parsed.info.unwrap_or_default();

    let mut episodes_by_season: BTreeMap<u32, Vec<Episode>> = BTreeMap::new();
    for (season_key, raw_eps) in parsed.episodes {
        let mut eps: Vec<Episode> = raw_eps
            .into_iter()
            .filter(|e| e.id > 0)
            .map(|e| {
                let season_num = if e.season > 0 {
                    e.season as u32
                } else {
                    season_key
                };
                let ep_info = e.info.unwrap_or_default();
                let duration_secs = if ep_info.duration_secs > 0.0 {
                    ep_info.duration_secs
                } else {
                    parse_duration_secs(&ep_info.duration).unwrap_or(0.0)
                };
                let ext = if e.container_extension.trim().is_empty() {
                    "mp4".to_string()
                } else {
                    e.container_extension.trim().to_string()
                };
                Episode {
                    id: e.id,
                    episode_num: e.episode_num.max(0) as u32,
                    season: season_num,
                    title: if e.title.trim().is_empty() {
                        format!("S{season_num:02}E{:02}", e.episode_num.max(1))
                    } else {
                        e.title.trim().to_string()
                    },
                    container_extension: ext,
                    plot: ep_info.plot.trim().to_string(),
                    duration_secs,
                    duration_str: ep_info.duration.trim().to_string(),
                    movie_image: ep_info.movie_image.trim().to_string(),
                    rating: ep_info.rating.trim().to_string(),
                    added: e.added,
                }
            })
            .collect();
        eps.sort_by_key(|e| (e.episode_num, e.id));
        if !eps.is_empty() {
            let bucket_season = eps[0].season;
            episodes_by_season
                .entry(bucket_season)
                .or_default()
                .extend(eps);
        }
    }

    let mut seasons: Vec<SeriesSeasonInfo> = parsed
        .seasons
        .into_iter()
        .map(|s| SeriesSeasonInfo {
            season_number: s.season_number.max(0) as u32,
            name: if s.name.trim().is_empty() {
                format!("Sezon {}", s.season_number.max(1))
            } else {
                s.name.trim().to_string()
            },
            cover: if !s.cover_big.trim().is_empty() {
                s.cover_big.trim().to_string()
            } else {
                s.cover.trim().to_string()
            },
            episode_count: s.episode_count.max(0) as u32,
            air_date: s.air_date.trim().to_string(),
        })
        .collect();

    if seasons.is_empty() {
        for (&s_num, eps) in &episodes_by_season {
            seasons.push(SeriesSeasonInfo {
                season_number: s_num,
                name: format!("Sezon {s_num}"),
                cover: String::new(),
                episode_count: eps.len() as u32,
                air_date: String::new(),
            });
        }
    }
    seasons.sort_by_key(|s| s.season_number);

    Ok(SeriesDetails {
        series_id,
        name: first_non_empty(&[&info.name, &info.title]),
        cover: info.cover.trim().to_string(),
        plot: info.plot.trim().to_string(),
        cast: info.cast.trim().to_string(),
        director: info.director.trim().to_string(),
        genre: info.genre.trim().to_string(),
        release_date: first_non_empty(&[
            &info.release_date,
            &info.release_date_camel,
            &info.release_date_compact,
            &info.year,
        ]),
        rating: info.rating.trim().to_string(),
        youtube_trailer: info.youtube_trailer.trim().to_string(),
        backdrop_paths: info.backdrop_path,
        seasons,
        episodes_by_season,
    })
}

fn first_non_empty(candidates: &[&str]) -> String {
    for &c in candidates {
        let t = c.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    String::new()
}

pub fn parse_short_epg(raw_json: &str) -> Result<Vec<EpgEntry>, serde_json::Error> {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() || trimmed == "null" || trimmed == "false" || trimmed == "[]" {
        return Ok(Vec::new());
    }
    let parsed: RawEpgResponse = serde_json::from_str(trimmed)?;
    let mut list: Vec<EpgEntry> = parsed
        .epg_listings
        .into_iter()
        .map(|e| EpgEntry {
            id: e.id,
            epg_id: e.epg_id,
            title: decode_epg_text(&e.title),
            description: decode_epg_text(&e.description),
            lang: e.lang,
            start_ts: e.start_timestamp,
            stop_ts: e.stop_timestamp,
            has_archive: e.has_archive,
        })
        .filter(|e| !e.title.is_empty())
        .collect();
    list.sort_by_key(|e| e.start_ts);
    Ok(list)
}
