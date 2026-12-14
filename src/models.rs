use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    Live,
    Vod,
    Series,
}

impl ContentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentKind::Live => "live",
            ContentKind::Vod => "vod",
            ContentKind::Series => "series",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "vod" => ContentKind::Vod,
            "series" => ContentKind::Series,
            _ => ContentKind::Live,
        }
    }

    pub fn label_tr(&self) -> &'static str {
        match self {
            ContentKind::Live => "Canlı TV",
            ContentKind::Vod => "Film",
            ContentKind::Series => "Dizi",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub server_url: String,
    pub username: String,
    pub password: String,
    pub is_active: bool,
    pub exp_date: Option<i64>,
    pub status: String,
    pub max_connections: i64,
    pub active_cons: i64,
    pub is_trial: bool,
    pub server_timezone: String,
    pub last_sync_at: Option<i64>,
}

impl Account {
    pub fn new_draft(name: String, server_url: String, username: String, password: String) -> Self {
        Self {
            id: 0,
            name,
            server_url,
            username,
            password,
            is_active: true,
            exp_date: None,
            status: "Active".to_string(),
            max_connections: 1,
            active_cons: 0,
            is_trial: false,
            server_timezone: String::new(),
            last_sync_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub account_id: i64,
    pub kind: ContentKind,
    pub category_id: String,
    pub category_name: String,
    pub parent_id: i64,
    pub position: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveStream {
    pub account_id: i64,
    pub stream_id: i64,
    pub num: i64,
    pub name: String,
    pub search_key: String,
    pub category_id: String,
    pub stream_icon: String,
    pub epg_channel_id: String,
    pub added: i64,
    pub tv_archive: bool,
    pub tv_archive_duration: i64,
    pub quality_badge: Option<String>,
    pub is_adult: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VodStream {
    pub account_id: i64,
    pub stream_id: i64,
    pub num: i64,
    pub name: String,
    pub search_key: String,
    pub category_id: String,
    pub stream_icon: String,
    pub rating: String,
    pub rating_5based: f64,
    pub added: i64,
    pub container_extension: String,
    pub quality_badge: Option<String>,
    pub is_adult: bool,
    pub year: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VodDetails {
    pub stream_id: i64,
    pub name: String,
    pub plot: String,
    pub cast: String,
    pub director: String,
    pub genre: String,
    pub release_date: String,
    pub duration: String,
    pub duration_secs: f64,
    pub rating: String,
    pub youtube_trailer: String,
    pub backdrop_paths: Vec<String>,
    pub poster_url: String,
    pub tmdb_id: String,
    pub container_extension: String,
    pub video_codec: String,
    pub audio_codec: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeriesItem {
    pub account_id: i64,
    pub series_id: i64,
    pub num: i64,
    pub name: String,
    pub search_key: String,
    pub category_id: String,
    pub cover: String,
    pub plot: String,
    pub cast: String,
    pub director: String,
    pub genre: String,
    pub release_date: String,
    pub last_modified: i64,
    pub rating: String,
    pub rating_5based: f64,
    pub youtube_trailer: String,
    pub backdrop_paths: Vec<String>,
    pub is_adult: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesSeasonInfo {
    pub season_number: u32,
    pub name: String,
    pub cover: String,
    pub episode_count: u32,
    pub air_date: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Episode {
    pub id: i64,
    pub episode_num: u32,
    pub season: u32,
    pub title: String,
    pub container_extension: String,
    pub plot: String,
    pub duration_secs: f64,
    pub duration_str: String,
    pub movie_image: String,
    pub rating: String,
    pub added: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeriesDetails {
    pub series_id: i64,
    pub name: String,
    pub cover: String,
    pub plot: String,
    pub cast: String,
    pub director: String,
    pub genre: String,
    pub release_date: String,
    pub rating: String,
    pub youtube_trailer: String,
    pub backdrop_paths: Vec<String>,
    pub seasons: Vec<SeriesSeasonInfo>,
    pub episodes_by_season: BTreeMap<u32, Vec<Episode>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpgEntry {
    pub id: String,
    pub epg_id: String,
    pub title: String,
    pub description: String,
    pub lang: String,
    pub start_ts: i64,
    pub stop_ts: i64,
    pub has_archive: bool,
}

impl EpgEntry {
    pub fn progress(&self, now_ts: i64) -> Option<f32> {
        if self.stop_ts <= self.start_ts || now_ts < self.start_ts || now_ts > self.stop_ts {
            return None;
        }
        let elapsed = (now_ts - self.start_ts) as f32;
        let total = (self.stop_ts - self.start_ts) as f32;
        Some((elapsed / total).clamp(0.0, 1.0))
    }

    pub fn is_now(&self, now_ts: i64) -> bool {
        now_ts >= self.start_ts && now_ts < self.stop_ts
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchHistoryEntry {
    pub account_id: i64,
    pub kind: ContentKind,
    pub item_id: i64,
    pub parent_series_id: Option<i64>,
    pub season_num: Option<u32>,
    pub episode_num: Option<u32>,
    pub title: String,
    pub subtitle: String,
    pub poster_url: String,
    pub stream_url: String,
    pub container_ext: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub completed: bool,
    pub watch_count: i64,
    pub last_watched_at: i64,
}

impl WatchHistoryEntry {
    pub fn progress_ratio(&self) -> f32 {
        if self.duration_secs <= 1.0 {
            return 0.0;
        }
        (self.position_secs / self.duration_secs).clamp(0.0, 1.0) as f32
    }

    pub fn remaining_mins(&self) -> u64 {
        let rem = (self.duration_secs - self.position_secs).max(0.0);
        (rem / 60.0).ceil() as u64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteEntry {
    pub account_id: i64,
    pub kind: ContentKind,
    pub item_id: i64,
    pub title: String,
    pub poster_url: String,
    pub category_name: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveFormat {
    Ts,
    Hls,
}

impl LiveFormat {
    pub fn label_tr(&self) -> &'static str {
        match self {
            LiveFormat::Ts => "MPEG-TS (.ts - En Hızlı)",
            LiveFormat::Hls => "HLS (.m3u8)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionPreset {
    Native,
    Auto1080p,
    Hd720p,
    Sd480p,
}

impl ResolutionPreset {
    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            ResolutionPreset::Native => (0, 0),
            ResolutionPreset::Auto1080p => (1920, 1080),
            ResolutionPreset::Hd720p => (1280, 720),
            ResolutionPreset::Sd480p => (854, 480),
        }
    }

    pub fn max_width(&self) -> Option<u32> {
        match self {
            ResolutionPreset::Native => None,
            ResolutionPreset::Auto1080p => Some(1920),
            ResolutionPreset::Hd720p => Some(1280),
            ResolutionPreset::Sd480p => Some(854),
        }
    }

    pub fn label_tr(&self) -> &'static str {
        match self {
            ResolutionPreset::Native => "Orijinal (GPU Doğal - Önerilen)",
            ResolutionPreset::Auto1080p => "Full HD (1080p)",
            ResolutionPreset::Hd720p => "HD (720p)",
            ResolutionPreset::Sd480p => "SD (480p)",
        }
    }
}

/// Raw decoded NV12 frame (Y plane followed by interleaved UV plane) rendered directly on GPU.
#[derive(Debug)]
pub struct Nv12Frame {
    pub width: u32,
    pub height: u32,
    pub seq: u64,
    pub pts: f64,
    pub data: Vec<u8>,
}

impl Nv12Frame {
    #[inline]
    pub fn y_len(width: u32, height: u32) -> usize {
        (width as usize) * (height as usize)
    }

    #[inline]
    pub fn uv_dims(width: u32, height: u32) -> (u32, u32) {
        (width.div_ceil(2), height.div_ceil(2))
    }

    #[inline]
    pub fn byte_len(width: u32, height: u32) -> usize {
        let (uw, uh) = Self::uv_dims(width, height);
        Self::y_len(width, height) + (uw as usize) * (uh as usize) * 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HwAccelMode {
    Auto,
    None,
    Vaapi,
    Nvdec,
}

impl HwAccelMode {
    pub fn label_tr(&self) -> &'static str {
        match self {
            HwAccelMode::Auto => "Otomatik",
            HwAccelMode::None => "Yazılımsal (CPU)",
            HwAccelMode::Vaapi => "Intel/AMD VAAPI",
            HwAccelMode::Nvdec => "NVIDIA NVDEC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AspectMode {
    Fit,
    Fill,
    Force16x9,
}

impl AspectMode {
    pub fn label_tr(&self) -> &'static str {
        match self {
            AspectMode::Fit => "Sığdır",
            AspectMode::Fill => "Doldur",
            AspectMode::Force16x9 => "16:9",
        }
    }

    pub fn next(self) -> Self {
        match self {
            AspectMode::Fit => AspectMode::Fill,
            AspectMode::Fill => AspectMode::Force16x9,
            AspectMode::Force16x9 => AspectMode::Fit,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub volume: f32,
    pub muted: bool,
    pub live_format: LiveFormat,
    pub resolution_preset: ResolutionPreset,
    pub hwaccel: HwAccelMode,
    pub user_agent_preset: String,
    pub auto_sync_hours: u32,
    pub hide_adult: bool,
    pub external_player: String,
    pub auto_resume: bool,
    pub remember_last_channel: bool,
    pub aspect_mode: AspectMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            volume: 0.85,
            muted: false,
            live_format: LiveFormat::Ts,
            resolution_preset: ResolutionPreset::Native,
            hwaccel: HwAccelMode::Auto,
            user_agent_preset: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
            auto_sync_hours: 12,
            hide_adult: true,
            external_player: "auto".to_string(),
            auto_resume: true,
            remember_last_channel: true,
            aspect_mode: AspectMode::Fit,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CatalogSnapshot {
    pub live_categories: Vec<Category>,
    pub vod_categories: Vec<Category>,
    pub series_categories: Vec<Category>,
    pub live_streams: Vec<LiveStream>,
    pub vod_streams: Vec<VodStream>,
    pub series_items: Vec<SeriesItem>,
}
