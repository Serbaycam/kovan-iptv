use crate::db::Database;
use crate::image_cache::{ImageCache, ImageKind};
use crate::models::{
    Account, AppSettings, CatalogSnapshot, Category, ContentKind, EpgEntry, Episode, FavoriteEntry,
    HwAccelMode, LiveFormat, LiveStream, ResolutionPreset, SeriesDetails, SeriesItem, VodDetails,
    VodStream, WatchHistoryEntry,
};
use crate::player::{
    detect_external_players, launch_external_player, MediaPlayer, PlayRequest, PlaybackStatus,
    PlayerSnapshot,
};
use crate::ui::gl_video::GlVideoRenderer;
use crate::ui::login::{show_login_screen, LoginAction, LoginFormState};
use crate::ui::player_view::{show_mini_player, show_video_viewport, PlayerAction, PlayerUiState};
use crate::ui::theme;
use crate::util::{
    format_duration, format_unix_date, format_unix_datetime, format_unix_hm, normalize_search_text,
    normalize_server_url, resolve_data_dir,
};
use crate::xtream::{SyncProgress, XtreamClient};
use egui::{Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    LiveTv,
    Movies,
    Series,
    Favorites,
    History,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    RecentlyAdded,
    NameAsc,
    RatingDesc,
    YearDesc,
}

impl SortOrder {
    fn label_tr(&self) -> &'static str {
        match self {
            SortOrder::RecentlyAdded => "Son Eklenenler",
            SortOrder::NameAsc => "İsme Göre (A-Z)",
            SortOrder::RatingDesc => "Puana Göre",
            SortOrder::YearDesc => "Yıla Göre",
        }
    }
}

enum BgEvent {
    LocalCatalogLoaded {
        account: Account,
        catalog: CatalogSnapshot,
    },
    SeriesRepaired {
        account_id: i64,
        categories: Vec<Category>,
        series: Vec<SeriesItem>,
    },
    LoginAndSyncDone {
        account: Account,
        catalog: CatalogSnapshot,
    },
    LoginFailed(String),
    SyncProgress(SyncProgress),
    CatalogRefreshed {
        account: Account,
        catalog: CatalogSnapshot,
    },
    SyncError(String),
    AccountInfoChecked(Account),
    VodDetailsLoaded {
        vod_id: i64,
        details: VodDetails,
    },
    VodDetailsError(String),
    SeriesDetailsLoaded {
        series_id: i64,
        details: SeriesDetails,
    },
    SeriesDetailsError(String),
    EpgLoaded {
        stream_id: i64,
        entries: Vec<EpgEntry>,
    },
}

#[derive(Clone)]
struct ToastMessage {
    text: String,
    is_error: bool,
    created_at: Instant,
}

#[derive(Clone, PartialEq, Eq, Default)]
struct FilterCacheKey {
    catalog_ver: u64,
    fav_ver: u64,
    category: String,
    search: String,
    hide_adult: bool,
    sort_tag: u8,
}

pub struct KovanApp {
    runtime: Runtime,
    db: Database,
    settings: AppSettings,
    image_cache: ImageCache,
    player: MediaPlayer,
    player_ui: PlayerUiState,
    gl_video: Option<Arc<Mutex<GlVideoRenderer>>>,

    bg_tx: mpsc::UnboundedSender<BgEvent>,
    bg_rx: mpsc::UnboundedReceiver<BgEvent>,

    // Accounts & Catalog
    saved_accounts: Vec<Account>,
    active_account: Option<Account>,
    catalog: CatalogSnapshot,
    catalog_version: u64,
    favorites_version: u64,
    cached_live_indices: Vec<usize>,
    cached_live_key: FilterCacheKey,
    cached_vod_indices: Vec<usize>,
    cached_vod_key: FilterCacheKey,
    cached_series_indices: Vec<usize>,
    cached_series_key: FilterCacheKey,
    favorite_set: HashSet<(ContentKind, i64)>,
    favorites_list: Vec<FavoriteEntry>,
    continue_watching: Vec<WatchHistoryEntry>,
    recent_live: Vec<WatchHistoryEntry>,
    all_history: Vec<WatchHistoryEntry>,
    search_history: Vec<String>,

    // Navigation & UI state
    show_add_account: bool,
    login_form: LoginFormState,
    active_tab: NavTab,
    is_syncing: bool,
    sync_status_text: String,
    sync_fraction: f32,
    global_search: String,
    focus_search_requested: bool,

    // Live TV state
    selected_live_cat: String, // "" = All, "__fav__" = Favorites, "__recent__" = Recent
    live_cat_filter: String,
    live_channel_search: String,
    active_channel_id: Option<i64>,
    previous_channel_id: Option<i64>,
    current_epg: Vec<EpgEntry>,
    epg_stream_id: Option<i64>,

    // Movies state
    selected_vod_cat: String,
    vod_cat_filter: String,
    vod_sort: SortOrder,
    open_vod_modal: Option<VodStream>,
    open_vod_details: Option<VodDetails>,
    loading_vod_details: bool,

    // Series state
    selected_series_cat: String,
    series_cat_filter: String,
    series_sort: SortOrder,
    open_series_modal: Option<SeriesItem>,
    open_series_details: Option<SeriesDetails>,
    selected_season: u32,
    series_episode_progress: HashMap<i64, WatchHistoryEntry>,
    loading_series_details: bool,

    // Favorites & History filter tabs
    fav_filter: Option<ContentKind>,
    history_filter: Option<ContentKind>,

    // Player presentation state
    player_fullscreen: bool,
    player_full_stage: bool, // true = dedicated full-window stage (for VOD/Series); false = embedded Live or Mini-player
    mini_player_active: bool,
    last_history_save: Instant,
    active_series_context: Option<(SeriesDetails, u32, i64)>, // (details, season, episode_id)

    // System & feedback
    external_players: Vec<String>,
    toast: Option<ToastMessage>,
}

impl KovanApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::configure_fonts_and_theme(&cc.egui_ctx);

        let runtime = Runtime::new().expect("Tokio çalışma zamanı başlatılamadı");
        let data_dir = resolve_data_dir();
        let db = Database::open_at(data_dir.join("iptv.db")).expect("SQLite veritabanı açılamadı");
        let settings = db.load_settings().unwrap_or_default();
        let image_cache = ImageCache::new(
            data_dir.join("image_cache"),
            runtime.handle().clone(),
            &settings.user_agent_preset,
        );

        let mut player = MediaPlayer::new(settings.volume, settings.muted);
        player.set_repaint_ctx(cc.egui_ctx.clone());

        let gl_video = cc
            .gl
            .as_ref()
            .and_then(|gl| match GlVideoRenderer::new(gl) {
                Ok(r) => Some(Arc::new(Mutex::new(r))),
                Err(e) => {
                    tracing::warn!("OpenGL NV12 video shader başlatılamadı: {e}");
                    None
                }
            });

        let (bg_tx, bg_rx) = mpsc::unbounded_channel();
        let saved_accounts = db.list_accounts().unwrap_or_default();
        let active_account = db.get_active_account().unwrap_or(None);
        let search_history = db.list_search_history().unwrap_or_default();
        let external_players = detect_external_players();

        let mut app = Self {
            runtime,
            db,
            settings,
            image_cache,
            player,
            player_ui: PlayerUiState::default(),
            gl_video,
            bg_tx,
            bg_rx,
            saved_accounts,
            active_account: None,
            catalog: CatalogSnapshot::default(),
            catalog_version: 1,
            favorites_version: 1,
            cached_live_indices: Vec::new(),
            cached_live_key: FilterCacheKey::default(),
            cached_vod_indices: Vec::new(),
            cached_vod_key: FilterCacheKey::default(),
            cached_series_indices: Vec::new(),
            cached_series_key: FilterCacheKey::default(),
            favorite_set: HashSet::new(),
            favorites_list: Vec::new(),
            continue_watching: Vec::new(),
            recent_live: Vec::new(),
            all_history: Vec::new(),
            search_history,
            show_add_account: false,
            login_form: LoginFormState::new(),
            active_tab: NavTab::Home,
            is_syncing: false,
            sync_status_text: String::new(),
            sync_fraction: 0.0,
            global_search: String::new(),
            focus_search_requested: false,
            selected_live_cat: String::new(),
            live_cat_filter: String::new(),
            live_channel_search: String::new(),
            active_channel_id: None,
            previous_channel_id: None,
            current_epg: Vec::new(),
            epg_stream_id: None,
            selected_vod_cat: String::new(),
            vod_cat_filter: String::new(),
            vod_sort: SortOrder::RecentlyAdded,
            open_vod_modal: None,
            open_vod_details: None,
            loading_vod_details: false,
            selected_series_cat: String::new(),
            series_cat_filter: String::new(),
            series_sort: SortOrder::RecentlyAdded,
            open_series_modal: None,
            open_series_details: None,
            selected_season: 1,
            series_episode_progress: HashMap::new(),
            loading_series_details: false,
            fav_filter: None,
            history_filter: None,
            player_fullscreen: false,
            player_full_stage: false,
            mini_player_active: false,
            last_history_save: Instant::now(),
            active_series_context: None,
            external_players,
            toast: None,
        };

        // Instant Auto-Login from SQLite cache (<50ms!)
        if let Some(acc) = active_account {
            app.activate_loaded_account(acc, &cc.egui_ctx);
        }

        app
    }

    fn activate_loaded_account(&mut self, account: Account, ctx: &egui::Context) {
        let acc_id = account.id;
        self.active_account = Some(account.clone());
        self.show_add_account = false;
        self.catalog = CatalogSnapshot::default();
        self.catalog_version = self.catalog_version.wrapping_add(1);
        self.reload_user_collections();
        if self.settings.remember_last_channel && self.active_channel_id.is_none() {
            if let Some(last_ch) = self.recent_live.first() {
                self.active_channel_id = Some(last_ch.item_id);
            }
        }

        // Load SQLite catalog off UI thread so window opens instantaneously even for 80,000+ items
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();
        self.runtime.spawn(async move {
            let catalog = tokio::task::spawn_blocking(move || db.load_catalog(acc_id))
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            let _ = tx.send(BgEvent::LocalCatalogLoaded { account, catalog });
            ctx_cl.request_repaint();
        });
    }

    fn start_series_repair_sync(&mut self, ctx: &egui::Context) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        if self.is_syncing {
            return;
        }
        self.is_syncing = true;
        self.sync_status_text = "Diziler eşitleniyor...".to_string();
        self.sync_fraction = 0.45;

        let ua = self.settings.user_agent_preset.clone();
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();

        self.runtime.spawn(async move {
            let Ok(client) = XtreamClient::new(&ua) else {
                let _ = tx.send(BgEvent::SyncError(
                    "HTTP istemcisi başlatılamadı".to_string(),
                ));
                ctx_cl.request_repaint();
                return;
            };
            match client.fetch_series_catalog_only(&acc).await {
                Ok((categories, series)) => {
                    let db_cl = db.clone();
                    let acc_id = acc.id;
                    let cats_cl = categories.clone();
                    let ser_cl = series.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        db_cl.replace_series_only(acc_id, &cats_cl, &ser_cl)
                    })
                    .await;
                    let _ = tx.send(BgEvent::SeriesRepaired {
                        account_id: acc.id,
                        categories,
                        series,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::SyncError(format!("Dizi listesi alınamadı: {e}")));
                }
            }
            ctx_cl.request_repaint();
        });
    }

    fn reload_user_collections(&mut self) {
        let Some(acc) = &self.active_account else {
            return;
        };
        let acc_id = acc.id;
        self.favorites_list = self.db.list_favorites(acc_id).unwrap_or_default();
        self.favorite_set = self
            .favorites_list
            .iter()
            .map(|f| (f.kind, f.item_id))
            .collect();
        self.favorites_version = self.favorites_version.wrapping_add(1);
        self.continue_watching = self
            .db
            .list_continue_watching(acc_id, 20)
            .unwrap_or_default();
        self.recent_live = self
            .db
            .list_watch_history(acc_id, Some(ContentKind::Live), 24)
            .unwrap_or_default();
        self.all_history = self
            .db
            .list_watch_history(acc_id, None, 100)
            .unwrap_or_default();
        self.saved_accounts = self.db.list_accounts().unwrap_or_default();
    }

    fn push_toast(&mut self, text: impl Into<String>, is_error: bool) {
        self.toast = Some(ToastMessage {
            text: text.into(),
            is_error,
            created_at: Instant::now(),
        });
    }

    fn spawn_login_and_sync(
        &mut self,
        profile_name: String,
        server_url: String,
        username: String,
        password: String,
        ctx: &egui::Context,
    ) {
        self.login_form.is_busy = true;
        self.login_form.status_error = None;
        self.login_form.sync_message = "Sunucuya bağlanılıyor ve hesap doğrulanıyor...".to_string();
        self.login_form.sync_fraction = 0.08;

        let draft = Account::new_draft(
            profile_name,
            normalize_server_url(&server_url),
            username,
            password,
        );
        let ua = self.settings.user_agent_preset.clone();
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();

        self.runtime.spawn(async move {
            let client = match XtreamClient::new(&ua) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(BgEvent::LoginFailed(e.to_string()));
                    ctx_cl.request_repaint();
                    return;
                }
            };

            let authed = match client.authenticate(&draft).await {
                Ok(a) => a,
                Err(e) => {
                    let _ = tx.send(BgEvent::LoginFailed(e.to_string()));
                    ctx_cl.request_repaint();
                    return;
                }
            };

            let saved = match db.upsert_account(&authed, true) {
                Ok(a) => a,
                Err(e) => {
                    let _ = tx.send(BgEvent::LoginFailed(format!(
                        "Hesap veritabanına kaydedilemedi: {e}"
                    )));
                    ctx_cl.request_repaint();
                    return;
                }
            };

            let (ptx, mut prx) = mpsc::unbounded_channel();
            let tx_prog = tx.clone();
            let ctx_prog = ctx_cl.clone();
            tokio::spawn(async move {
                while let Some(p) = prx.recv().await {
                    let _ = tx_prog.send(BgEvent::SyncProgress(p));
                    ctx_prog.request_repaint();
                }
            });

            match client.fetch_full_catalog(&saved, Some(ptx)).await {
                Ok(catalog) => {
                    let db_cl = db.clone();
                    let saved_id = saved.id;
                    let catalog_for_db = catalog.clone();
                    let save_res = tokio::task::spawn_blocking(move || {
                        db_cl.replace_catalog(saved_id, &catalog_for_db)
                    })
                    .await;
                    match save_res {
                        Ok(Ok(synced_at)) => {
                            let mut final_acc = saved;
                            final_acc.last_sync_at = Some(synced_at);
                            let _ = tx.send(BgEvent::LoginAndSyncDone {
                                account: final_acc,
                                catalog,
                            });
                        }
                        Ok(Err(e)) => {
                            let _ = tx
                                .send(BgEvent::LoginFailed(format!("Katalog kaydedilemedi: {e}")));
                        }
                        Err(e) => {
                            let _ = tx
                                .send(BgEvent::LoginFailed(format!("Arka plan kayıt hatası: {e}")));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::LoginFailed(format!(
                        "Giriş başarılı ancak içerik listesi alınamadı: {e}"
                    )));
                }
            }
            ctx_cl.request_repaint();
        });
    }

    fn start_catalog_sync(&mut self, ctx: &egui::Context) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        if self.is_syncing {
            return;
        }
        self.is_syncing = true;
        self.sync_status_text = "Liste güncelleniyor...".to_string();
        self.sync_fraction = 0.08;

        let ua = self.settings.user_agent_preset.clone();
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();

        self.runtime.spawn(async move {
            let Ok(client) = XtreamClient::new(&ua) else {
                let _ = tx.send(BgEvent::SyncError(
                    "HTTP istemcisi başlatılamadı".to_string(),
                ));
                ctx_cl.request_repaint();
                return;
            };

            let updated_acc = match client.authenticate(&acc).await {
                Ok(a) => {
                    let _ = db.upsert_account(&a, true);
                    a
                }
                Err(_) => acc.clone(),
            };

            let (ptx, mut prx) = mpsc::unbounded_channel();
            let tx_prog = tx.clone();
            let ctx_prog = ctx_cl.clone();
            tokio::spawn(async move {
                while let Some(p) = prx.recv().await {
                    let _ = tx_prog.send(BgEvent::SyncProgress(p));
                    ctx_prog.request_repaint();
                }
            });

            match client.fetch_full_catalog(&updated_acc, Some(ptx)).await {
                Ok(catalog) => {
                    let db_cl = db.clone();
                    let acc_id = updated_acc.id;
                    let catalog_for_db = catalog.clone();
                    match tokio::task::spawn_blocking(move || {
                        db_cl.replace_catalog(acc_id, &catalog_for_db)
                    })
                    .await
                    {
                        Ok(Ok(synced_at)) => {
                            let mut acc_done = updated_acc;
                            acc_done.last_sync_at = Some(synced_at);
                            let _ = tx.send(BgEvent::CatalogRefreshed {
                                account: acc_done,
                                catalog,
                            });
                        }
                        _ => {
                            let _ = tx.send(BgEvent::SyncError(
                                "Veritabanına yazma hatası oluştu.".to_string(),
                            ));
                        }
                    }
                }
                Err(e) => {
                    let _ = tx.send(BgEvent::SyncError(e.to_string()));
                }
            }
            ctx_cl.request_repaint();
        });
    }

    fn spawn_silent_account_check(&self, acc: Account, ctx: &egui::Context) {
        let ua = self.settings.user_agent_preset.clone();
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();

        self.runtime.spawn(async move {
            if let Ok(client) = XtreamClient::new(&ua) {
                if let Ok(fresh) = client.authenticate(&acc).await {
                    let _ = db.upsert_account(&fresh, true);
                    let _ = tx.send(BgEvent::AccountInfoChecked(fresh));
                    ctx_cl.request_repaint();
                }
            }
        });
    }

    fn fetch_epg_for_channel(&mut self, stream_id: i64, ctx: &egui::Context) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        if self.epg_stream_id == Some(stream_id) {
            return;
        }
        self.epg_stream_id = Some(stream_id);
        self.current_epg.clear();

        let ua = self.settings.user_agent_preset.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();

        self.runtime.spawn(async move {
            if let Ok(client) = XtreamClient::new(&ua) {
                if let Ok(entries) = client.fetch_short_epg(&acc, stream_id, 12).await {
                    let _ = tx.send(BgEvent::EpgLoaded { stream_id, entries });
                    ctx_cl.request_repaint();
                }
            }
        });
    }

    fn open_vod_detail(&mut self, vod: VodStream, ctx: &egui::Context) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        let vod_id = vod.stream_id;
        self.open_vod_modal = Some(vod);
        self.open_vod_details = self.db.get_vod_details(acc.id, vod_id).unwrap_or(None);
        self.loading_vod_details = self.open_vod_details.is_none();

        let ua = self.settings.user_agent_preset.clone();
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();
        self.runtime.spawn(async move {
            if let Ok(client) = XtreamClient::new(&ua) {
                match client.fetch_vod_info(&acc, vod_id).await {
                    Ok(details) => {
                        let _ = db.save_vod_details(acc.id, &details);
                        let _ = tx.send(BgEvent::VodDetailsLoaded { vod_id, details });
                    }
                    Err(e) => {
                        let _ = tx.send(BgEvent::VodDetailsError(e.to_string()));
                    }
                }
                ctx_cl.request_repaint();
            }
        });
    }

    fn open_series_detail(&mut self, series: SeriesItem, ctx: &egui::Context) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        let sid = series.series_id;
        self.open_series_modal = Some(series);
        self.series_episode_progress = self
            .db
            .episode_progress_map(acc.id, sid)
            .unwrap_or_default();
        self.open_series_details = self.db.get_series_details(acc.id, sid).unwrap_or(None);
        if let Some(d) = &self.open_series_details {
            self.selected_season = d.episodes_by_season.keys().next().copied().unwrap_or(1);
        }
        self.loading_series_details = self.open_series_details.is_none();

        let ua = self.settings.user_agent_preset.clone();
        let db = self.db.clone();
        let tx = self.bg_tx.clone();
        let ctx_cl = ctx.clone();
        self.runtime.spawn(async move {
            if let Ok(client) = XtreamClient::new(&ua) {
                match client.fetch_series_info(&acc, sid).await {
                    Ok(details) => {
                        let _ = db.save_series_details(acc.id, &details);
                        let _ = tx.send(BgEvent::SeriesDetailsLoaded {
                            series_id: sid,
                            details,
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(BgEvent::SeriesDetailsError(e.to_string()));
                    }
                }
                ctx_cl.request_repaint();
            }
        });
    }

    fn play_live_channel(&mut self, ch: &LiveStream, ctx: &egui::Context) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        self.flush_watch_progress();

        if self.active_channel_id != Some(ch.stream_id) {
            self.previous_channel_id = self.active_channel_id;
            self.active_channel_id = Some(ch.stream_id);
        }
        self.active_series_context = None;
        self.player_full_stage = false;
        self.mini_player_active = false;

        let primary_fmt = self.settings.live_format;
        let fallback_fmt = match primary_fmt {
            LiveFormat::Ts => LiveFormat::Hls,
            LiveFormat::Hls => LiveFormat::Ts,
        };
        let url = XtreamClient::live_stream_url(&acc, ch.stream_id, primary_fmt);
        let fallback_url = Some(XtreamClient::live_stream_url(
            &acc,
            ch.stream_id,
            fallback_fmt,
        ));

        let req = PlayRequest {
            kind: ContentKind::Live,
            item_id: ch.stream_id,
            parent_series_id: None,
            season_num: None,
            episode_num: None,
            title: ch.name.clone(),
            subtitle: self.category_name_for(ContentKind::Live, &ch.category_id),
            poster_url: ch.stream_icon.clone(),
            url: url.clone(),
            fallback_url,
            container_ext: "ts".to_string(),
            start_secs: 0.0,
            known_duration_secs: 0.0,
            audio_track_index: 0,
            subtitle_track_index: None,
            resolution: self.settings.resolution_preset,
            hwaccel: self.settings.hwaccel,
            user_agent: self.settings.user_agent_preset.clone(),
        };

        self.player.play(req);
        self.record_history_now(
            ContentKind::Live,
            ch.stream_id,
            None,
            None,
            None,
            &ch.name,
            &self.category_name_for(ContentKind::Live, &ch.category_id),
            &ch.stream_icon,
            &url,
            "ts",
            0.0,
            0.0,
        );
        self.fetch_epg_for_channel(ch.stream_id, ctx);
    }

    fn play_timeshift_epg(&mut self, ch: &LiveStream, epg: &EpgEntry) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        self.flush_watch_progress();
        let dur_mins = ((epg.stop_ts - epg.start_ts) / 60).max(5);
        let url = XtreamClient::timeshift_stream_url(&acc, ch.stream_id, epg.start_ts, dur_mins);

        let req = PlayRequest {
            kind: ContentKind::Vod,
            item_id: ch.stream_id,
            parent_series_id: None,
            season_num: None,
            episode_num: None,
            title: format!("{} (Arşiv)", epg.title),
            subtitle: format!("{} • {}", ch.name, format_unix_hm(epg.start_ts)),
            poster_url: ch.stream_icon.clone(),
            url,
            fallback_url: None,
            container_ext: "ts".to_string(),
            start_secs: 0.0,
            known_duration_secs: (dur_mins * 60) as f64,
            audio_track_index: 0,
            subtitle_track_index: None,
            resolution: self.settings.resolution_preset,
            hwaccel: self.settings.hwaccel,
            user_agent: self.settings.user_agent_preset.clone(),
        };
        self.player_full_stage = true;
        self.mini_player_active = false;
        self.player.play(req);
    }

    fn play_vod(&mut self, vod: &VodStream, details: Option<&VodDetails>, start_secs: f64) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        self.flush_watch_progress();
        self.active_series_context = None;
        self.open_vod_modal = None;
        self.player_full_stage = true;
        self.mini_player_active = false;

        let ext = details
            .map(|d| d.container_extension.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&vod.container_extension);
        let url = XtreamClient::vod_stream_url(&acc, vod.stream_id, ext);
        let known_dur = details.map(|d| d.duration_secs).unwrap_or(0.0);

        let req = PlayRequest {
            kind: ContentKind::Vod,
            item_id: vod.stream_id,
            parent_series_id: None,
            season_num: None,
            episode_num: None,
            title: vod.name.clone(),
            subtitle: vod.year.clone().unwrap_or_default(),
            poster_url: vod.stream_icon.clone(),
            url: url.clone(),
            fallback_url: None,
            container_ext: ext.to_string(),
            start_secs: start_secs.max(0.0),
            known_duration_secs: known_dur,
            audio_track_index: 0,
            subtitle_track_index: None,
            resolution: self.settings.resolution_preset,
            hwaccel: self.settings.hwaccel,
            user_agent: self.settings.user_agent_preset.clone(),
        };

        self.player.play(req);
        self.record_history_now(
            ContentKind::Vod,
            vod.stream_id,
            None,
            None,
            None,
            &vod.name,
            vod.year.as_deref().unwrap_or("Film"),
            &vod.stream_icon,
            &url,
            ext,
            start_secs.max(0.0),
            known_dur,
        );
    }

    fn play_episode(
        &mut self,
        series_name: &str,
        series_id: i64,
        series_cover: &str,
        ep: &Episode,
        start_secs: f64,
        series_ctx: Option<SeriesDetails>,
    ) {
        let Some(acc) = self.active_account.clone() else {
            return;
        };
        self.flush_watch_progress();
        self.open_series_modal = None;
        self.player_full_stage = true;
        self.mini_player_active = false;

        if let Some(d) = series_ctx {
            self.active_series_context = Some((d, ep.season, ep.id));
        }

        let url = XtreamClient::series_episode_url(&acc, ep.id, &ep.container_extension);
        let subtitle = format!("Sezon {} • Bölüm {}", ep.season, ep.episode_num);
        let poster = if !ep.movie_image.is_empty() {
            ep.movie_image.clone()
        } else {
            series_cover.to_string()
        };
        let title = format!("{series_name} — {}", ep.title);

        let req = PlayRequest {
            kind: ContentKind::Series,
            item_id: ep.id,
            parent_series_id: Some(series_id),
            season_num: Some(ep.season),
            episode_num: Some(ep.episode_num),
            title: title.clone(),
            subtitle: subtitle.clone(),
            poster_url: poster.clone(),
            url: url.clone(),
            fallback_url: None,
            container_ext: ep.container_extension.clone(),
            start_secs: start_secs.max(0.0),
            known_duration_secs: ep.duration_secs,
            audio_track_index: 0,
            subtitle_track_index: None,
            resolution: self.settings.resolution_preset,
            hwaccel: self.settings.hwaccel,
            user_agent: self.settings.user_agent_preset.clone(),
        };

        self.player.play(req);
        self.record_history_now(
            ContentKind::Series,
            ep.id,
            Some(series_id),
            Some(ep.season),
            Some(ep.episode_num),
            &title,
            &subtitle,
            &poster,
            &url,
            &ep.container_extension,
            start_secs.max(0.0),
            ep.duration_secs,
        );
    }

    fn resume_from_history(&mut self, entry: &WatchHistoryEntry, ctx: &egui::Context) {
        match entry.kind {
            ContentKind::Live => {
                if let Some(ch) = self
                    .catalog
                    .live_streams
                    .iter()
                    .find(|c| c.stream_id == entry.item_id)
                    .cloned()
                {
                    self.active_tab = NavTab::LiveTv;
                    self.play_live_channel(&ch, ctx);
                } else {
                    self.push_toast("Bu kanal artık güncel listede bulunmuyor.", true);
                }
            }
            ContentKind::Vod => {
                if let Some(vod) = self
                    .catalog
                    .vod_streams
                    .iter()
                    .find(|v| v.stream_id == entry.item_id)
                    .cloned()
                {
                    let start = if entry.completed {
                        0.0
                    } else {
                        entry.position_secs
                    };
                    self.play_vod(&vod, None, start);
                } else if !entry.stream_url.is_empty() {
                    self.play_direct_history_entry(entry);
                }
            }
            ContentKind::Series => {
                if let Some(sid) = entry.parent_series_id {
                    if let Some(acc) = &self.active_account {
                        if let Ok(Some(details)) = self.db.get_series_details(acc.id, sid) {
                            if let Some(ep) = details
                                .episodes_by_season
                                .values()
                                .flatten()
                                .find(|e| e.id == entry.item_id)
                                .cloned()
                            {
                                let start = if entry.completed {
                                    0.0
                                } else {
                                    entry.position_secs
                                };
                                let cover = details.cover.clone();
                                let name = details.name.clone();
                                self.play_episode(&name, sid, &cover, &ep, start, Some(details));
                                return;
                            }
                        }
                    }
                }
                if !entry.stream_url.is_empty() {
                    self.play_direct_history_entry(entry);
                }
            }
        }
    }

    fn play_direct_history_entry(&mut self, entry: &WatchHistoryEntry) {
        self.flush_watch_progress();
        self.player_full_stage = true;
        self.mini_player_active = false;
        let start = if entry.completed {
            0.0
        } else {
            entry.position_secs
        };
        let req = PlayRequest {
            kind: entry.kind,
            item_id: entry.item_id,
            parent_series_id: entry.parent_series_id,
            season_num: entry.season_num,
            episode_num: entry.episode_num,
            title: entry.title.clone(),
            subtitle: entry.subtitle.clone(),
            poster_url: entry.poster_url.clone(),
            url: entry.stream_url.clone(),
            fallback_url: None,
            container_ext: entry.container_ext.clone(),
            start_secs: start,
            known_duration_secs: entry.duration_secs,
            audio_track_index: 0,
            subtitle_track_index: None,
            resolution: self.settings.resolution_preset,
            hwaccel: self.settings.hwaccel,
            user_agent: self.settings.user_agent_preset.clone(),
        };
        self.player.play(req);
    }

    fn find_next_episode(&self) -> Option<(SeriesDetails, Episode)> {
        let (details, cur_season, cur_ep_id) = self.active_series_context.as_ref()?;
        let mut flat: Vec<Episode> = Vec::new();
        for eps in details.episodes_by_season.values() {
            flat.extend(eps.iter().cloned());
        }
        let pos = flat
            .iter()
            .position(|e| e.id == *cur_ep_id && e.season == *cur_season)?;
        flat.get(pos + 1).cloned().map(|ep| (details.clone(), ep))
    }

    #[allow(clippy::too_many_arguments)]
    fn record_history_now(
        &mut self,
        kind: ContentKind,
        item_id: i64,
        parent_series_id: Option<i64>,
        season_num: Option<u32>,
        episode_num: Option<u32>,
        title: &str,
        subtitle: &str,
        poster_url: &str,
        stream_url: &str,
        container_ext: &str,
        position_secs: f64,
        duration_secs: f64,
    ) {
        let Some(acc) = &self.active_account else {
            return;
        };
        let entry = WatchHistoryEntry {
            account_id: acc.id,
            kind,
            item_id,
            parent_series_id,
            season_num,
            episode_num,
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            poster_url: poster_url.to_string(),
            stream_url: stream_url.to_string(),
            container_ext: container_ext.to_string(),
            position_secs,
            duration_secs,
            completed: false,
            watch_count: 1,
            last_watched_at: chrono::Utc::now().timestamp(),
        };
        let _ = self.db.upsert_watch_history(&entry);
        self.reload_user_collections();
        self.last_history_save = Instant::now();
    }

    fn flush_watch_progress(&mut self) {
        let Some(acc) = &self.active_account else {
            return;
        };
        let snap = self.player.snapshot();
        let Some(req) = snap.request else {
            return;
        };
        if req.kind == ContentKind::Live {
            return;
        }
        let dur = snap.duration_secs.max(req.known_duration_secs);
        if snap.position_secs < 1.0 && dur <= 0.0 {
            return;
        }
        let entry = WatchHistoryEntry {
            account_id: acc.id,
            kind: req.kind,
            item_id: req.item_id,
            parent_series_id: req.parent_series_id,
            season_num: req.season_num,
            episode_num: req.episode_num,
            title: req.title,
            subtitle: req.subtitle,
            poster_url: req.poster_url,
            stream_url: req.url,
            container_ext: req.container_ext,
            position_secs: snap.position_secs,
            duration_secs: dur,
            completed: snap.status == PlaybackStatus::Ended,
            watch_count: 1,
            last_watched_at: chrono::Utc::now().timestamp(),
        };
        let _ = self.db.upsert_watch_history(&entry);
        self.last_history_save = Instant::now();
    }

    fn toggle_favorite(
        &mut self,
        kind: ContentKind,
        item_id: i64,
        title: &str,
        poster: &str,
        cat: &str,
    ) {
        let Some(acc) = &self.active_account else {
            return;
        };
        if let Ok(added) = self
            .db
            .toggle_favorite(acc.id, kind, item_id, title, poster, cat)
        {
            self.reload_user_collections();
            self.push_toast(
                if added {
                    format!("★ '{title}' favorilere eklendi")
                } else {
                    format!("'{title}' favorilerden çıkarıldı")
                },
                false,
            );
        }
    }

    fn category_name_for(&self, kind: ContentKind, cat_id: &str) -> String {
        let list = match kind {
            ContentKind::Live => &self.catalog.live_categories,
            ContentKind::Vod => &self.catalog.vod_categories,
            ContentKind::Series => &self.catalog.series_categories,
        };
        list.iter()
            .find(|c| c.category_id == cat_id)
            .map(|c| c.category_name.clone())
            .unwrap_or_default()
    }

    fn poll_background_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.bg_rx.try_recv() {
            match ev {
                BgEvent::LocalCatalogLoaded { account, catalog } => {
                    if self.active_account.as_ref().map(|a| a.id) == Some(account.id) {
                        self.catalog = catalog;
                        self.catalog_version = self.catalog_version.wrapping_add(1);

                        let now = chrono::Utc::now().timestamp();
                        let sync_interval_secs =
                            (self.settings.auto_sync_hours.max(1) as i64) * 3600;
                        let is_empty = self.catalog.live_streams.is_empty()
                            && self.catalog.vod_streams.is_empty()
                            && self.catalog.series_items.is_empty();
                        let is_stale = account
                            .last_sync_at
                            .map(|t| now - t > sync_interval_secs)
                            .unwrap_or(true);

                        if is_empty || is_stale {
                            self.start_catalog_sync(ctx);
                        } else if self.catalog.series_items.is_empty() {
                            // Fast ~2s auto-repair if v1 cache had Live/VOD but 0 Series
                            self.start_series_repair_sync(ctx);
                            self.spawn_silent_account_check(account, ctx);
                        } else {
                            self.spawn_silent_account_check(account, ctx);
                        }
                    }
                }
                BgEvent::SeriesRepaired {
                    account_id,
                    categories,
                    series,
                } => {
                    self.is_syncing = false;
                    self.sync_status_text.clear();
                    if self.active_account.as_ref().map(|a| a.id) == Some(account_id) {
                        let count = series.len();
                        self.catalog.series_categories = categories;
                        self.catalog.series_items = series;
                        self.catalog_version = self.catalog_version.wrapping_add(1);
                        self.push_toast(format!("{count} dizi başarıyla yüklendi."), false);
                    }
                }
                BgEvent::SyncProgress(p) => {
                    self.login_form.sync_message = p.message.clone();
                    self.login_form.sync_fraction = p.fraction;
                    self.sync_status_text = p.message;
                    self.sync_fraction = p.fraction;
                }
                BgEvent::LoginAndSyncDone { account, catalog } => {
                    self.login_form.is_busy = false;
                    self.login_form.status_error = None;
                    self.active_account = Some(account);
                    self.catalog = catalog;
                    self.catalog_version = self.catalog_version.wrapping_add(1);
                    self.show_add_account = false;
                    self.is_syncing = false;
                    self.active_tab = NavTab::Home;
                    self.reload_user_collections();
                    self.push_toast(
                        format!(
                            "Hoş geldiniz! {} kanal, {} film, {} dizi yüklendi.",
                            self.catalog.live_streams.len(),
                            self.catalog.vod_streams.len(),
                            self.catalog.series_items.len()
                        ),
                        false,
                    );
                }
                BgEvent::LoginFailed(err) => {
                    self.login_form.is_busy = false;
                    self.login_form.status_error = Some(err);
                }
                BgEvent::CatalogRefreshed { account, catalog } => {
                    self.active_account = Some(account);
                    self.catalog = catalog;
                    self.catalog_version = self.catalog_version.wrapping_add(1);
                    self.is_syncing = false;
                    self.sync_status_text.clear();
                    self.reload_user_collections();
                    self.push_toast(
                        format!(
                            "Katalog güncellendi ({} kanal, {} film, {} dizi).",
                            self.catalog.live_streams.len(),
                            self.catalog.vod_streams.len(),
                            self.catalog.series_items.len()
                        ),
                        false,
                    );
                }
                BgEvent::SyncError(err) => {
                    self.is_syncing = false;
                    self.sync_status_text.clear();
                    self.push_toast(format!("Güncelleme başarısız: {err}"), true);
                }
                BgEvent::AccountInfoChecked(fresh) => {
                    self.active_account = Some(fresh);
                    self.saved_accounts = self.db.list_accounts().unwrap_or_default();
                }
                BgEvent::VodDetailsLoaded { vod_id, details } => {
                    if self
                        .open_vod_modal
                        .as_ref()
                        .map(|v| v.stream_id == vod_id)
                        .unwrap_or(false)
                    {
                        self.open_vod_details = Some(details);
                        self.loading_vod_details = false;
                    }
                }
                BgEvent::VodDetailsError(err) => {
                    self.loading_vod_details = false;
                    self.push_toast(format!("Film detayları alınamadı: {err}"), true);
                }
                BgEvent::SeriesDetailsLoaded { series_id, details } => {
                    if self
                        .open_series_modal
                        .as_ref()
                        .map(|s| s.series_id == series_id)
                        .unwrap_or(false)
                    {
                        if !details
                            .episodes_by_season
                            .contains_key(&self.selected_season)
                        {
                            self.selected_season = details
                                .episodes_by_season
                                .keys()
                                .next()
                                .copied()
                                .unwrap_or(1);
                        }
                        self.open_series_details = Some(details);
                        self.loading_series_details = false;
                    }
                }
                BgEvent::SeriesDetailsError(err) => {
                    self.loading_series_details = false;
                    self.push_toast(format!("Dizi bölümleri alınamadı: {err}"), true);
                }
                BgEvent::EpgLoaded { stream_id, entries } => {
                    if self.epg_stream_id == Some(stream_id) {
                        self.current_epg = entries;
                    }
                }
            }
            ctx.request_repaint();
        }
    }

    fn handle_player_action(&mut self, action: PlayerAction, ctx: &egui::Context) {
        match action {
            PlayerAction::None => {}
            PlayerAction::TogglePause => {
                self.player.toggle_pause();
                self.flush_watch_progress();
                self.reload_user_collections();
            }
            PlayerAction::Stop => {
                self.flush_watch_progress();
                self.player.stop();
                self.player_full_stage = false;
                self.mini_player_active = false;
                if self.player_fullscreen {
                    self.player_fullscreen = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                }
                self.reload_user_collections();
            }
            PlayerAction::SeekTo(secs) => {
                self.player.seek_to(secs);
            }
            PlayerAction::SeekRelative(delta) => {
                self.player.seek_relative(delta);
            }
            PlayerAction::SetVolume(vol) => {
                let v = vol.clamp(0.0, 1.5);
                self.settings.volume = v;
                self.settings.muted = v <= 0.001;
                self.player.set_volume(v);
                self.player.set_muted(self.settings.muted);
                let _ = self.db.save_settings(&self.settings);
            }
            PlayerAction::ToggleMute => {
                self.settings.muted = !self.settings.muted;
                self.player.set_muted(self.settings.muted);
                let _ = self.db.save_settings(&self.settings);
            }
            PlayerAction::ToggleFullscreen => {
                self.player_fullscreen = !self.player_fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.player_fullscreen));
            }
            PlayerAction::ToggleMiniPlayer => {
                self.player_full_stage = false;
                self.mini_player_active = true;
            }
            PlayerAction::ExpandFromMiniPlayer => {
                let is_live = self
                    .player
                    .snapshot()
                    .request
                    .map(|r| r.kind == ContentKind::Live)
                    .unwrap_or(false);
                self.mini_player_active = false;
                if is_live {
                    self.active_tab = NavTab::LiveTv;
                    self.player_full_stage = false;
                } else {
                    self.player_full_stage = true;
                }
            }
            PlayerAction::CycleAspect => {
                self.settings.aspect_mode = self.settings.aspect_mode.next();
                let _ = self.db.save_settings(&self.settings);
                self.push_toast(
                    format!("En-Boy Oranı: {}", self.settings.aspect_mode.label_tr()),
                    false,
                );
            }
            PlayerAction::SelectAudioTrack(idx) => {
                self.player.select_audio_track(idx);
            }
            PlayerAction::SelectResolution(preset) => {
                self.settings.resolution_preset = preset;
                let _ = self.db.save_settings(&self.settings);
                self.player.change_resolution(preset);
            }
            PlayerAction::Retry => {
                self.player.retry();
            }
            PlayerAction::OpenExternal => {
                let snap = self.player.snapshot();
                if let Some(req) = snap.request {
                    self.flush_watch_progress();
                    self.player.stop();
                    self.player_full_stage = false;
                    self.mini_player_active = false;
                    match launch_external_player(
                        &self.settings.external_player,
                        &req.url,
                        &req.title,
                        &self.settings.user_agent_preset,
                        snap.position_secs,
                        req.kind == ContentKind::Live,
                    ) {
                        Ok(bin) => {
                            self.push_toast(format!("Harici oynatıcı ({bin}) başlatıldı."), false)
                        }
                        Err(e) => self.push_toast(e, true),
                    }
                }
            }
            PlayerAction::CopyUrl(url) => {
                ctx.copy_text(url);
                self.push_toast("Yayın adresi panoya kopyalandı.", false);
            }
            PlayerAction::PrevChannel => self.zap_channel(-1, ctx),
            PlayerAction::NextChannel => self.zap_channel(1, ctx),
            PlayerAction::RecallChannel => {
                if let Some(prev_id) = self.previous_channel_id {
                    if let Some(ch) = self
                        .catalog
                        .live_streams
                        .iter()
                        .find(|c| c.stream_id == prev_id)
                        .cloned()
                    {
                        self.play_live_channel(&ch, ctx);
                    }
                }
            }
            PlayerAction::PlayChannelId(id) => {
                if let Some(ch) = self
                    .catalog
                    .live_streams
                    .iter()
                    .find(|c| c.stream_id == id)
                    .cloned()
                {
                    self.play_live_channel(&ch, ctx);
                }
            }
            PlayerAction::PlayNextEpisode => {
                if let Some((details, next_ep)) = self.find_next_episode() {
                    let cover = details.cover.clone();
                    let name = details.name.clone();
                    let sid = details.series_id;
                    self.play_episode(&name, sid, &cover, &next_ep, 0.0, Some(details));
                }
            }
        }
    }

    fn zap_channel(&mut self, delta: isize, ctx: &egui::Context) {
        self.refresh_live_indices();
        if self.cached_live_indices.is_empty() {
            return;
        }
        let cur_pos = self
            .active_channel_id
            .and_then(|id| {
                self.cached_live_indices
                    .iter()
                    .position(|&idx| self.catalog.live_streams[idx].stream_id == id)
            })
            .unwrap_or(0);
        let len = self.cached_live_indices.len() as isize;
        let next_pos = ((cur_pos as isize + delta).rem_euclid(len)) as usize;
        let ch = self.catalog.live_streams[self.cached_live_indices[next_pos]].clone();
        self.play_live_channel(&ch, ctx);
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let snap = self.player.snapshot();
        let has_active_stream = snap.request.is_some();

        let action = ctx.input(|i| {
            if i.key_pressed(egui::Key::Escape) {
                if self.player_fullscreen {
                    return Some(PlayerAction::ToggleFullscreen);
                }
                if self.open_vod_modal.is_some() {
                    self.open_vod_modal = None;
                }
                if self.open_series_modal.is_some() {
                    self.open_series_modal = None;
                }
                return None;
            }
            if (i.modifiers.ctrl && i.key_pressed(egui::Key::F)) || i.key_pressed(egui::Key::Slash)
            {
                self.focus_search_requested = true;
                return None;
            }
            if !has_active_stream {
                return None;
            }
            if i.key_pressed(egui::Key::Space) {
                return Some(PlayerAction::TogglePause);
            }
            if i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::F11) {
                return Some(PlayerAction::ToggleFullscreen);
            }
            if i.key_pressed(egui::Key::M) {
                return Some(PlayerAction::ToggleMute);
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                let step = if i.modifiers.shift { -60.0 } else { -10.0 };
                return Some(PlayerAction::SeekRelative(step));
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                let step = if i.modifiers.shift { 60.0 } else { 10.0 };
                return Some(PlayerAction::SeekRelative(step));
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                return Some(PlayerAction::SetVolume(snap.volume + 0.05));
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                return Some(PlayerAction::SetVolume(snap.volume - 0.05));
            }
            if i.key_pressed(egui::Key::PageUp) {
                return Some(PlayerAction::NextChannel);
            }
            if i.key_pressed(egui::Key::PageDown) {
                return Some(PlayerAction::PrevChannel);
            }
            if i.key_pressed(egui::Key::Backspace) {
                return Some(PlayerAction::RecallChannel);
            }
            if self.player_fullscreen && i.key_pressed(egui::Key::C) {
                self.player_ui.show_fullscreen_channels = !self.player_ui.show_fullscreen_channels;
            }
            None
        });

        if let Some(a) = action {
            self.handle_player_action(a, ctx);
        }
    }

    fn refresh_live_indices(&mut self) {
        let raw_q = if !self.live_channel_search.is_empty() {
            self.live_channel_search.as_str()
        } else {
            self.global_search.as_str()
        };
        let key = FilterCacheKey {
            catalog_ver: self.catalog_version,
            fav_ver: self.favorites_version,
            category: self.selected_live_cat.clone(),
            search: raw_q.to_string(),
            hide_adult: self.settings.hide_adult,
            sort_tag: 0,
        };
        if self.cached_live_key == key {
            return;
        }
        let q = normalize_search_text(raw_q);
        self.cached_live_indices.clear();

        if self.selected_live_cat == "__recent__" {
            for h in &self.recent_live {
                if let Some(idx) = self
                    .catalog
                    .live_streams
                    .iter()
                    .position(|c| c.stream_id == h.item_id)
                {
                    let ch = &self.catalog.live_streams[idx];
                    if (!self.settings.hide_adult || !ch.is_adult)
                        && (q.is_empty() || ch.search_key.contains(&q))
                    {
                        self.cached_live_indices.push(idx);
                    }
                }
            }
        } else {
            for (idx, c) in self.catalog.live_streams.iter().enumerate() {
                if self.settings.hide_adult && c.is_adult {
                    continue;
                }
                let cat_ok = match self.selected_live_cat.as_str() {
                    "" => true,
                    "__fav__" => self
                        .favorite_set
                        .contains(&(ContentKind::Live, c.stream_id)),
                    cat_id => c.category_id == cat_id,
                };
                if cat_ok && (q.is_empty() || c.search_key.contains(&q)) {
                    self.cached_live_indices.push(idx);
                }
            }
        }
        self.cached_live_key = key;
    }

    fn refresh_vod_indices(&mut self) {
        let sort_tag = match self.vod_sort {
            SortOrder::RecentlyAdded => 0,
            SortOrder::NameAsc => 1,
            SortOrder::RatingDesc => 2,
            SortOrder::YearDesc => 3,
        };
        let key = FilterCacheKey {
            catalog_ver: self.catalog_version,
            fav_ver: self.favorites_version,
            category: self.selected_vod_cat.clone(),
            search: self.global_search.clone(),
            hide_adult: self.settings.hide_adult,
            sort_tag,
        };
        if self.cached_vod_key == key {
            return;
        }
        let q = normalize_search_text(&self.global_search);
        self.cached_vod_indices.clear();
        for (idx, v) in self.catalog.vod_streams.iter().enumerate() {
            if self.settings.hide_adult && v.is_adult {
                continue;
            }
            let cat_ok = match self.selected_vod_cat.as_str() {
                "" => true,
                "__fav__" => self.favorite_set.contains(&(ContentKind::Vod, v.stream_id)),
                cat_id => v.category_id == cat_id,
            };
            if cat_ok && (q.is_empty() || v.search_key.contains(&q)) {
                self.cached_vod_indices.push(idx);
            }
        }
        let vods = &self.catalog.vod_streams;
        match self.vod_sort {
            SortOrder::RecentlyAdded => self
                .cached_vod_indices
                .sort_by_key(|&i| std::cmp::Reverse(vods[i].added)),
            SortOrder::NameAsc => self
                .cached_vod_indices
                .sort_by(|&a, &b| vods[a].search_key.cmp(&vods[b].search_key)),
            SortOrder::RatingDesc => self.cached_vod_indices.sort_by(|&a, &b| {
                vods[b]
                    .rating_5based
                    .partial_cmp(&vods[a].rating_5based)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            SortOrder::YearDesc => self
                .cached_vod_indices
                .sort_by(|&a, &b| vods[b].year.cmp(&vods[a].year)),
        }
        self.cached_vod_key = key;
    }

    fn refresh_series_indices(&mut self) {
        let sort_tag = match self.series_sort {
            SortOrder::RecentlyAdded => 0,
            SortOrder::NameAsc => 1,
            SortOrder::RatingDesc => 2,
            SortOrder::YearDesc => 3,
        };
        let key = FilterCacheKey {
            catalog_ver: self.catalog_version,
            fav_ver: self.favorites_version,
            category: self.selected_series_cat.clone(),
            search: self.global_search.clone(),
            hide_adult: self.settings.hide_adult,
            sort_tag,
        };
        if self.cached_series_key == key {
            return;
        }
        let q = normalize_search_text(&self.global_search);
        self.cached_series_indices.clear();
        for (idx, s) in self.catalog.series_items.iter().enumerate() {
            if self.settings.hide_adult && s.is_adult {
                continue;
            }
            let cat_ok = match self.selected_series_cat.as_str() {
                "" => true,
                "__fav__" => self
                    .favorite_set
                    .contains(&(ContentKind::Series, s.series_id)),
                cat_id => s.category_id == cat_id,
            };
            if cat_ok && (q.is_empty() || s.search_key.contains(&q)) {
                self.cached_series_indices.push(idx);
            }
        }
        let series = &self.catalog.series_items;
        match self.series_sort {
            SortOrder::RecentlyAdded => self
                .cached_series_indices
                .sort_by_key(|&i| std::cmp::Reverse(series[i].last_modified)),
            SortOrder::NameAsc => self
                .cached_series_indices
                .sort_by(|&a, &b| series[a].search_key.cmp(&series[b].search_key)),
            SortOrder::RatingDesc => self.cached_series_indices.sort_by(|&a, &b| {
                series[b]
                    .rating_5based
                    .partial_cmp(&series[a].rating_5based)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            SortOrder::YearDesc => self
                .cached_series_indices
                .sort_by(|&a, &b| series[b].release_date.cmp(&series[a].release_date)),
        }
        self.cached_series_key = key;
    }

    fn current_live_epg(&self) -> Option<&EpgEntry> {
        let now = chrono::Utc::now().timestamp();
        self.current_epg
            .iter()
            .find(|e| e.is_now(now))
            .or_else(|| self.current_epg.first())
    }
}

impl eframe::App for KovanApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_events(ctx);
        self.image_cache.poll(ctx);
        self.handle_keyboard_shortcuts(ctx);

        // Periodic watch-history auto-save every 5 seconds while playing VOD/Series
        let snap = self.player.snapshot();
        if snap.status == PlaybackStatus::Playing && self.last_history_save.elapsed().as_secs() >= 5
        {
            self.flush_watch_progress();
        }

        // Presenter thread drives exact 50/60 FPS repaints when Playing; only animate spinner while connecting/buffering
        if matches!(
            snap.status,
            PlaybackStatus::Connecting
                | PlaybackStatus::Buffering
                | PlaybackStatus::Reconnecting { .. }
        ) {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }

        // 1. Login Screen (only when no active account or explicitly adding a new account)
        if self.active_account.is_none() || self.show_add_account {
            let can_cancel = self.active_account.is_some();
            match show_login_screen(ctx, &mut self.login_form, &self.saved_accounts, can_cancel) {
                LoginAction::None => {}
                LoginAction::Submit {
                    profile_name,
                    server_url,
                    username,
                    password,
                } => {
                    self.spawn_login_and_sync(profile_name, server_url, username, password, ctx);
                }
                LoginAction::SwitchSavedAccount(acc_id) => {
                    if self.db.set_active_account(acc_id).is_ok() {
                        if let Some(acc) =
                            self.saved_accounts.iter().find(|a| a.id == acc_id).cloned()
                        {
                            self.player.stop();
                            self.activate_loaded_account(acc, ctx);
                        }
                    }
                }
                LoginAction::DeleteSavedAccount(acc_id) => {
                    let _ = self.db.delete_account(acc_id);
                    self.saved_accounts = self.db.list_accounts().unwrap_or_default();
                    if self.active_account.as_ref().map(|a| a.id) == Some(acc_id) {
                        self.active_account = None;
                        self.catalog = CatalogSnapshot::default();
                    }
                }
                LoginAction::CancelAddAccount => {
                    self.show_add_account = false;
                }
            }
            return;
        }

        // 2. Fullscreen Video Stage
        if self.player_fullscreen && snap.request.is_some() {
            let has_next = self.find_next_episode().is_some();
            let cur_epg = self.current_live_epg().cloned();
            let active_ch_id = self.active_channel_id;
            let mut p_action = PlayerAction::None;

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(ctx, |ui| {
                    p_action = show_video_viewport(
                        ui,
                        ctx,
                        &mut self.player_ui,
                        self.gl_video.as_ref(),
                        &snap,
                        self.settings.aspect_mode,
                        self.settings.resolution_preset,
                        true,
                        false,
                        has_next,
                        cur_epg.as_ref(),
                        &self.catalog.live_streams,
                        active_ch_id,
                    );
                });
            self.handle_player_action(p_action, ctx);
            self.show_toast_overlay(ctx);
            return;
        }

        // 3. Dedicated Full-Window Player Stage (Movies / Series playback)
        if self.player_full_stage && snap.request.is_some() {
            let has_next = self.find_next_episode().is_some();
            let cur_epg = self.current_live_epg().cloned();
            let mut p_action = PlayerAction::None;

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(ctx, |ui| {
                    p_action = show_video_viewport(
                        ui,
                        ctx,
                        &mut self.player_ui,
                        self.gl_video.as_ref(),
                        &snap,
                        self.settings.aspect_mode,
                        self.settings.resolution_preset,
                        false,
                        false,
                        has_next,
                        cur_epg.as_ref(),
                        &[],
                        self.active_channel_id,
                    );
                });
            self.handle_player_action(p_action, ctx);
            self.show_toast_overlay(ctx);
            return;
        }

        // 4. Main Shell: Left Navigation Rail + Top Bar + Active Content Panel
        self.render_left_nav(ctx);
        self.render_top_bar(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_ROOT)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Home => self.render_home_view(ui, ctx),
                NavTab::LiveTv => self.render_live_tv_view(ui, ctx, &snap),
                NavTab::Movies => self.render_movies_view(ui, ctx),
                NavTab::Series => self.render_series_view(ui, ctx),
                NavTab::Favorites => self.render_favorites_view(ui, ctx),
                NavTab::History => self.render_history_view(ui, ctx),
                NavTab::Settings => self.render_settings_view(ui, ctx),
            });

        // Movie & Series detail modals
        self.render_vod_modal(ctx);
        self.render_series_modal(ctx);

        // Floating Mini-Player PiP if playing and not on embedded Live TV player
        let show_pip = snap.request.is_some()
            && (self.mini_player_active || self.active_tab != NavTab::LiveTv);
        if show_pip {
            let mini_action = show_mini_player(ctx, self.gl_video.as_ref(), &snap);
            self.handle_player_action(mini_action, ctx);
        }

        self.show_toast_overlay(ctx);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.flush_watch_progress();
        self.player.stop();
        if let (Some(gl_ctx), Some(renderer)) = (gl, &self.gl_video) {
            if let Ok(mut r) = renderer.lock() {
                r.destroy(gl_ctx);
            }
        }
        let _ = self.db.save_settings(&self.settings);
    }
}

// ============================================================================
// Shell & Views Implementation
// ============================================================================

impl KovanApp {
    fn render_left_nav(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("kovan_nav_rail")
            .resizable(false)
            .exact_width(196.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("KOVAN IPTV")
                            .size(21.0)
                            .strong()
                            .color(theme::ACCENT_CYAN),
                    );
                    if let Some(acc) = &self.active_account {
                        ui.label(
                            RichText::new(&acc.name)
                                .size(12.0)
                                .color(theme::TEXT_SECONDARY),
                        );
                    }
                    ui.add_space(16.0);

                    let nav_items = [
                        (NavTab::Home, "🏠  Ana Sayfa", None),
                        (
                            NavTab::LiveTv,
                            "📺  Canlı TV",
                            Some(self.catalog.live_streams.len()),
                        ),
                        (
                            NavTab::Movies,
                            "🎬  Filmler",
                            Some(self.catalog.vod_streams.len()),
                        ),
                        (
                            NavTab::Series,
                            "🍿  Diziler",
                            Some(self.catalog.series_items.len()),
                        ),
                        (
                            NavTab::Favorites,
                            "⭐  Favorilerim",
                            Some(self.favorites_list.len()),
                        ),
                        (NavTab::History, "🕒  Geçmiş", Some(self.all_history.len())),
                        (NavTab::Settings, "⚙  Ayarlar", None),
                    ];

                    for (tab, label, count) in nav_items {
                        let selected = self.active_tab == tab;
                        let fill = if selected {
                            Color32::from_rgba_unmultiplied(56, 189, 248, 35)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let stroke = if selected {
                            Stroke::new(1.0_f32, theme::ACCENT_CYAN)
                        } else {
                            Stroke::NONE
                        };
                        let resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 9))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(label).size(14.0).strong().color(
                                        if selected {
                                            theme::ACCENT_CYAN
                                        } else {
                                            theme::TEXT_PRIMARY
                                        },
                                    ));
                                    if let Some(c) = count {
                                        if c > 0 {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(c.to_string())
                                                            .size(11.0)
                                                            .color(theme::TEXT_MUTED),
                                                    );
                                                },
                                            );
                                        }
                                    }
                                });
                            })
                            .response
                            .interact(Sense::click());

                        if resp.clicked() {
                            self.active_tab = tab;
                            self.global_search.clear();
                        }
                        ui.add_space(4.0);
                    }

                    // Bottom account card & sync button
                    let mut sync_clicked = false;
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        if let Some(acc) = &self.active_account {
                            egui::Frame::new()
                                .fill(theme::BG_SURFACE)
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        theme::badge(
                                            ui,
                                            &acc.status,
                                            Color32::from_rgb(6, 78, 59),
                                            theme::ACCENT_GREEN,
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{}/{} bağ.",
                                                acc.active_cons, acc.max_connections
                                            ))
                                            .size(11.0)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    let exp = acc
                                        .exp_date
                                        .map(format_unix_date)
                                        .unwrap_or_else(|| "Sınırsız".to_string());
                                    ui.label(
                                        RichText::new(format!("Bitiş: {exp}"))
                                            .size(11.5)
                                            .color(theme::TEXT_SECONDARY),
                                    );
                                    ui.add_space(6.0);
                                    if self.is_syncing {
                                        ui.horizontal(|ui| {
                                            ui.spinner();
                                            ui.label(
                                                RichText::new("Güncelleniyor...")
                                                    .size(11.5)
                                                    .color(theme::ACCENT_CYAN),
                                            );
                                        });
                                    } else if ui
                                        .add_sized(
                                            Vec2::new(ui.available_width(), 28.0),
                                            egui::Button::new("🔄 Listeyi Güncelle"),
                                        )
                                        .clicked()
                                    {
                                        sync_clicked = true;
                                    }
                                });
                        }
                    });
                    if sync_clicked {
                        self.start_catalog_sync(ctx);
                    }
                });
            });
    }

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("kovan_top_bar")
            .exact_height(56.0)
            .frame(
                egui::Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let page_title = match self.active_tab {
                        NavTab::Home => "Ana Sayfa",
                        NavTab::LiveTv => "Canlı TV",
                        NavTab::Movies => "Filmler (VOD)",
                        NavTab::Series => "Diziler",
                        NavTab::Favorites => "Favorilerim",
                        NavTab::History => "İzleme Geçmişi",
                        NavTab::Settings => "Ayarlar ve Hesaplar",
                    };
                    ui.label(RichText::new(page_title).size(18.0).strong());
                    ui.add_space(16.0);

                    // Global search bar
                    let search_w = (ui.available_width() * 0.48).clamp(200.0, 440.0);
                    let search_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.global_search)
                            .desired_width(search_w)
                            .hint_text("🔍 Kanal, film veya dizi ara... (Ctrl+F)"),
                    );
                    if self.focus_search_requested {
                        search_resp.request_focus();
                        self.focus_search_requested = false;
                    }
                    if search_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let _ = self.db.record_search_query(&self.global_search);
                        self.search_history = self.db.list_search_history().unwrap_or_default();
                    }
                    if !self.global_search.is_empty() && ui.small_button("✕").clicked() {
                        self.global_search.clear();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.is_syncing {
                            theme::paint_progress_bar(
                                ui,
                                100.0,
                                6.0,
                                self.sync_fraction,
                                theme::ACCENT_CYAN,
                            );
                            ui.label(
                                RichText::new(&self.sync_status_text)
                                    .size(12.0)
                                    .color(theme::ACCENT_CYAN),
                            );
                        } else if let Some(acc) = &self.active_account {
                            if let Some(ts) = acc.last_sync_at {
                                ui.label(
                                    RichText::new(format!(
                                        "Son eşitleme: {}",
                                        format_unix_datetime(ts)
                                    ))
                                    .size(11.5)
                                    .color(theme::TEXT_MUTED),
                                );
                            }
                        }
                    });
                });
            });
    }

    fn render_home_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Quick Search Results across all content when user types on Home
            if !self.global_search.trim().is_empty() {
                self.render_home_global_search(ui, ctx);
                return;
            }

            // Recent search chips
            if !self.search_history.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Son Aramalar:")
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                    let hist = self.search_history.clone();
                    for q in hist.iter().take(8) {
                        if ui.small_button(q).clicked() {
                            self.global_search = q.clone();
                        }
                    }
                });
                ui.add_space(10.0);
            }

            // 1. Continue Watching ("İzlemeye Devam Et")
            if !self.continue_watching.is_empty() {
                ui.label(
                    RichText::new("▶ İzlemeye Devam Et")
                        .size(18.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                let items = self.continue_watching.clone();
                egui::ScrollArea::horizontal()
                    .id_salt("home_continue_watching")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for entry in &items {
                                if self.render_continue_card(ui, ctx, entry) {
                                    self.resume_from_history(entry, ctx);
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                ui.add_space(20.0);
            }

            // 2. Recently Watched Live Channels
            if !self.recent_live.is_empty() {
                ui.label(
                    RichText::new("📺 Son İzlenen Kanallar")
                        .size(18.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                let recents = self.recent_live.clone();
                egui::ScrollArea::horizontal()
                    .id_salt("home_recent_live")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for entry in recents.iter().take(12) {
                                if self.render_compact_channel_card(ui, ctx, entry) {
                                    self.resume_from_history(entry, ctx);
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                ui.add_space(20.0);
            }

            // 3. Recently Added Movies
            if !self.catalog.vod_streams.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("🎬 Son Eklenen Filmler").size(18.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Tüm Filmler →").clicked() {
                            self.active_tab = NavTab::Movies;
                        }
                    });
                });
                ui.add_space(8.0);
                let top_movies: Vec<VodStream> = self
                    .catalog
                    .vod_streams
                    .iter()
                    .filter(|v| !self.settings.hide_adult || !v.is_adult)
                    .take(14)
                    .cloned()
                    .collect();
                egui::ScrollArea::horizontal()
                    .id_salt("home_recent_movies")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for movie in &top_movies {
                                if self.render_poster_card(
                                    ui,
                                    ctx,
                                    &movie.name,
                                    &movie.stream_icon,
                                    movie.quality_badge.as_deref(),
                                    &movie.rating,
                                    movie.year.as_deref(),
                                    148.0,
                                ) {
                                    self.open_vod_detail(movie.clone(), ctx);
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                ui.add_space(20.0);
            }

            // 4. Recently Added Series
            if !self.catalog.series_items.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("🍿 Son Güncellenen Diziler")
                            .size(18.0)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Tüm Diziler →").clicked() {
                            self.active_tab = NavTab::Series;
                        }
                    });
                });
                ui.add_space(8.0);
                let top_series: Vec<SeriesItem> = self
                    .catalog
                    .series_items
                    .iter()
                    .filter(|s| !self.settings.hide_adult || !s.is_adult)
                    .take(14)
                    .cloned()
                    .collect();
                egui::ScrollArea::horizontal()
                    .id_salt("home_recent_series")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for ser in &top_series {
                                if self.render_poster_card(
                                    ui,
                                    ctx,
                                    &ser.name,
                                    &ser.cover,
                                    None,
                                    &ser.rating,
                                    if ser.release_date.len() >= 4 {
                                        Some(&ser.release_date[..4])
                                    } else {
                                        None
                                    },
                                    148.0,
                                ) {
                                    self.open_series_detail(ser.clone(), ctx);
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
            }

            // Empty state helper
            if self.catalog.live_streams.is_empty()
                && self.catalog.vod_streams.is_empty()
                && self.catalog.series_items.is_empty()
                && !self.is_syncing
            {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Katalog henüz boş.")
                            .size(18.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(8.0);
                    if ui.button("🔄 Sunucudan Listeyi Şimdi İndir").clicked() {
                        self.start_catalog_sync(ctx);
                    }
                });
            }
        });
    }

    fn render_home_global_search(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let q = normalize_search_text(&self.global_search);
        ui.label(
            RichText::new(format!("'{}' için tüm sonuçlar", self.global_search.trim()))
                .size(18.0)
                .strong(),
        );
        ui.add_space(10.0);

        let live_hits: Vec<LiveStream> = self
            .catalog
            .live_streams
            .iter()
            .filter(|c| (!self.settings.hide_adult || !c.is_adult) && c.search_key.contains(&q))
            .take(18)
            .cloned()
            .collect();
        let vod_hits: Vec<VodStream> = self
            .catalog
            .vod_streams
            .iter()
            .filter(|v| (!self.settings.hide_adult || !v.is_adult) && v.search_key.contains(&q))
            .take(18)
            .cloned()
            .collect();
        let series_hits: Vec<SeriesItem> = self
            .catalog
            .series_items
            .iter()
            .filter(|s| (!self.settings.hide_adult || !s.is_adult) && s.search_key.contains(&q))
            .take(18)
            .cloned()
            .collect();

        if !live_hits.is_empty() {
            ui.label(
                RichText::new(format!("📺 Canlı TV ({})", live_hits.len()))
                    .size(15.0)
                    .strong()
                    .color(theme::ACCENT_CYAN),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for ch in &live_hits {
                    if ui.button(format!("📺 {}", ch.name)).clicked() {
                        self.active_tab = NavTab::LiveTv;
                        self.play_live_channel(ch, ctx);
                    }
                }
            });
            ui.add_space(14.0);
        }

        if !vod_hits.is_empty() {
            ui.label(
                RichText::new(format!("🎬 Filmler ({})", vod_hits.len()))
                    .size(15.0)
                    .strong()
                    .color(theme::ACCENT_AMBER),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for m in &vod_hits {
                    if self.render_poster_card(
                        ui,
                        ctx,
                        &m.name,
                        &m.stream_icon,
                        m.quality_badge.as_deref(),
                        &m.rating,
                        m.year.as_deref(),
                        140.0,
                    ) {
                        self.open_vod_detail(m.clone(), ctx);
                    }
                }
            });
            ui.add_space(14.0);
        }

        if !series_hits.is_empty() {
            ui.label(
                RichText::new(format!("🍿 Diziler ({})", series_hits.len()))
                    .size(15.0)
                    .strong()
                    .color(theme::ACCENT_PURPLE),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for s in &series_hits {
                    if self.render_poster_card(
                        ui, ctx, &s.name, &s.cover, None, &s.rating, None, 140.0,
                    ) {
                        self.open_series_detail(s.clone(), ctx);
                    }
                }
            });
        }

        if live_hits.is_empty() && vod_hits.is_empty() && series_hits.is_empty() {
            ui.label(
                RichText::new("Aramanızla eşleşen içerik bulunamadı.").color(theme::TEXT_SECONDARY),
            );
        }
    }

    fn render_live_tv_view(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        snap: &PlayerSnapshot,
    ) {
        let total_w = ui.available_width();
        let total_h = ui.available_height();
        let cat_w = 210.0_f32.min(total_w * 0.22);
        let list_w = 310.0_f32.min(total_w * 0.32);

        ui.horizontal_top(|ui| {
            // Pane 1: Live Categories
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(cat_w);
                    ui.set_height(total_h - 10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Kategoriler").strong().size(14.0));
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.live_cat_filter)
                                .hint_text("Kategori filtrele...")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        let cat_q = normalize_search_text(&self.live_cat_filter);

                        egui::ScrollArea::vertical()
                            .id_salt("live_cats_scroll")
                            .show(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        self.selected_live_cat.is_empty(),
                                        format!(
                                            "Tüm Kanallar ({})",
                                            self.catalog.live_streams.len()
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.selected_live_cat.clear();
                                }
                                if ui
                                    .selectable_label(
                                        self.selected_live_cat == "__fav__",
                                        "⭐ Favori Kanallar",
                                    )
                                    .clicked()
                                {
                                    self.selected_live_cat = "__fav__".to_string();
                                }
                                if ui
                                    .selectable_label(
                                        self.selected_live_cat == "__recent__",
                                        "🕒 Son İzlenenler",
                                    )
                                    .clicked()
                                {
                                    self.selected_live_cat = "__recent__".to_string();
                                }
                                ui.separator();

                                for cat in &self.catalog.live_categories {
                                    if self.settings.hide_adult
                                        && crate::util::is_adult_name(&cat.category_name)
                                    {
                                        continue;
                                    }
                                    if !cat_q.is_empty()
                                        && !normalize_search_text(&cat.category_name)
                                            .contains(&cat_q)
                                    {
                                        continue;
                                    }
                                    let selected = self.selected_live_cat == cat.category_id;
                                    if ui.selectable_label(selected, &cat.category_name).clicked() {
                                        self.selected_live_cat = cat.category_id.clone();
                                    }
                                }
                            });
                    });
                });

            ui.add_space(8.0);

            // Pane 2: Virtualized Channel List (zero-clone cached index view)
            self.refresh_live_indices();
            let filtered_len = self.cached_live_indices.len();
            let mut play_ch: Option<LiveStream> = None;
            let mut fav_toggle_ch: Option<LiveStream> = None;

            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(list_w);
                    ui.set_height(total_h - 10.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Kanallar ({filtered_len})"))
                                    .strong()
                                    .size(14.0),
                            );
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.live_channel_search)
                                .hint_text("Kanal ara...")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);

                        egui::ScrollArea::vertical()
                            .id_salt("live_channels_scroll")
                            .show_rows(ui, 46.0, filtered_len, |ui, range| {
                                for row_i in range {
                                    let ch =
                                        &self.catalog.live_streams[self.cached_live_indices[row_i]];
                                    let is_active = self.active_channel_id == Some(ch.stream_id);
                                    let is_fav = self
                                        .favorite_set
                                        .contains(&(ContentKind::Live, ch.stream_id));

                                    let bg = if is_active {
                                        Color32::from_rgba_unmultiplied(56, 189, 248, 40)
                                    } else {
                                        theme::BG_SURFACE
                                    };
                                    let stroke = if is_active {
                                        Stroke::new(1.0_f32, theme::ACCENT_CYAN)
                                    } else {
                                        Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
                                    };

                                    let row_resp = egui::Frame::new()
                                        .fill(bg)
                                        .stroke(stroke)
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin::symmetric(8, 5))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                // Channel Logo
                                                let (lrect, _) = ui.allocate_exact_size(
                                                    Vec2::new(34.0, 34.0),
                                                    Sense::hover(),
                                                );
                                                if let Some(tid) = self.image_cache.get_or_request(
                                                    ctx,
                                                    &ch.stream_icon,
                                                    ImageKind::Logo,
                                                ) {
                                                    ui.painter().image(
                                                        tid,
                                                        lrect,
                                                        egui::Rect::from_min_max(
                                                            egui::Pos2::ZERO,
                                                            egui::Pos2::new(1.0, 1.0),
                                                        ),
                                                        Color32::WHITE,
                                                    );
                                                } else {
                                                    theme::paint_monogram(ui, lrect, &ch.name, 6.0);
                                                }

                                                ui.vertical(|ui| {
                                                    ui.label(
                                                        RichText::new(&ch.name)
                                                            .size(13.0)
                                                            .strong()
                                                            .color(if is_active {
                                                                theme::ACCENT_CYAN
                                                            } else {
                                                                theme::TEXT_PRIMARY
                                                            }),
                                                    );
                                                    ui.horizontal(|ui| {
                                                        if let Some(b) = &ch.quality_badge {
                                                            let (bg_c, fg_c) =
                                                                theme::quality_badge_color(b);
                                                            theme::badge(ui, b, bg_c, fg_c);
                                                        }
                                                        if ch.tv_archive {
                                                            theme::badge(
                                                                ui,
                                                                "ARŞİV",
                                                                Color32::from_rgb(30, 58, 138),
                                                                theme::ACCENT_CYAN,
                                                            );
                                                        }
                                                    });
                                                });

                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        let star =
                                                            if is_fav { "★" } else { "☆" };
                                                        let star_col = if is_fav {
                                                            theme::ACCENT_AMBER
                                                        } else {
                                                            theme::TEXT_MUTED
                                                        };
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(star)
                                                                        .color(star_col),
                                                                )
                                                                .frame(false),
                                                            )
                                                            .clicked()
                                                        {
                                                            fav_toggle_ch = Some(ch.clone());
                                                        }
                                                    },
                                                );
                                            });
                                        })
                                        .response
                                        .interact(Sense::click());

                                    if row_resp.clicked() {
                                        play_ch = Some(ch.clone());
                                    }
                                    ui.add_space(4.0);
                                }
                            });
                    });
                });

            if let Some(ch) = play_ch {
                self.play_live_channel(&ch, ctx);
            }
            if let Some(ch) = fav_toggle_ch {
                let cat_name = self.category_name_for(ContentKind::Live, &ch.category_id);
                self.toggle_favorite(
                    ContentKind::Live,
                    ch.stream_id,
                    &ch.name,
                    &ch.stream_icon,
                    &cat_name,
                );
            }

            ui.add_space(8.0);

            // Pane 3: Embedded Live Video Player + EPG Program Guide
            let right_w = ui.available_width();
            let video_h = ((total_h - 10.0) * 0.62).clamp(240.0, 520.0);
            let mut p_action = PlayerAction::None;
            let mut play_archive: Option<(LiveStream, EpgEntry)> = None;

            ui.vertical(|ui| {
                ui.set_width(right_w);
                egui::Frame::new()
                    .fill(Color32::BLACK)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(10))
                    .show(ui, |ui| {
                        ui.set_width(right_w);
                        ui.set_height(video_h);
                        let cur_epg = self.current_live_epg().cloned();
                        p_action = show_video_viewport(
                            ui,
                            ctx,
                            &mut self.player_ui,
                            self.gl_video.as_ref(),
                            snap,
                            self.settings.aspect_mode,
                            self.settings.resolution_preset,
                            false,
                            true,
                            false,
                            cur_epg.as_ref(),
                            &[],
                            self.active_channel_id,
                        );
                    });

                ui.add_space(8.0);

                // EPG Panel underneath embedded player
                let epg_h = (total_h - video_h - 28.0).max(120.0);
                egui::Frame::new()
                    .fill(theme::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(right_w);
                        ui.set_height(epg_h);
                        ui.label(
                            RichText::new("📅 Yayın Akışı (EPG)")
                                .strong()
                                .size(14.5)
                                .color(theme::ACCENT_CYAN),
                        );
                        ui.add_space(6.0);

                        if self.current_epg.is_empty() {
                            ui.label(
                                RichText::new(if self.active_channel_id.is_some() {
                                    "Bu kanal için EPG bilgisi bulunamadı."
                                } else {
                                    "Yayın akışını görmek için soldan bir kanal seçin."
                                })
                                .color(theme::TEXT_SECONDARY)
                                .size(12.5),
                            );
                        } else {
                            let now_ts = chrono::Utc::now().timestamp();
                            let active_ch = self.active_channel_id.and_then(|id| {
                                self.catalog
                                    .live_streams
                                    .iter()
                                    .find(|c| c.stream_id == id)
                                    .cloned()
                            });
                            egui::ScrollArea::vertical()
                                .id_salt("live_epg_scroll")
                                .show(ui, |ui| {
                                    for entry in &self.current_epg {
                                        let is_now = entry.is_now(now_ts);
                                        egui::Frame::new()
                                            .fill(if is_now {
                                                Color32::from_rgba_unmultiplied(56, 189, 248, 25)
                                            } else {
                                                theme::BG_SURFACE
                                            })
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(egui::Margin::same(8))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} - {}",
                                                            format_unix_hm(entry.start_ts),
                                                            format_unix_hm(entry.stop_ts)
                                                        ))
                                                        .size(12.0)
                                                        .color(if is_now {
                                                            theme::ACCENT_CYAN
                                                        } else {
                                                            theme::TEXT_MUTED
                                                        }),
                                                    );
                                                    if is_now {
                                                        theme::badge(
                                                            ui,
                                                            "ŞU AN",
                                                            Color32::from_rgb(6, 78, 59),
                                                            theme::ACCENT_GREEN,
                                                        );
                                                    }
                                                    ui.label(
                                                        RichText::new(&entry.title)
                                                            .strong()
                                                            .size(13.0),
                                                    );
                                                    if entry.has_archive && entry.stop_ts < now_ts {
                                                        if let Some(ch) = &active_ch {
                                                            if ch.tv_archive {
                                                                ui.with_layout(
                                                                    egui::Layout::right_to_left(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        if ui
                                                                            .small_button(
                                                                                "⏪ Arşivi İzle",
                                                                            )
                                                                            .clicked()
                                                                        {
                                                                            play_archive = Some((
                                                                                ch.clone(),
                                                                                entry.clone(),
                                                                            ));
                                                                        }
                                                                    },
                                                                );
                                                            }
                                                        }
                                                    }
                                                });
                                                if let Some(p) = entry.progress(now_ts) {
                                                    ui.add_space(4.0);
                                                    theme::paint_progress_bar(
                                                        ui,
                                                        ui.available_width(),
                                                        5.0,
                                                        p,
                                                        theme::ACCENT_CYAN,
                                                    );
                                                }
                                                if !entry.description.is_empty() {
                                                    ui.label(
                                                        RichText::new(&entry.description)
                                                            .size(11.5)
                                                            .color(theme::TEXT_SECONDARY),
                                                    );
                                                }
                                            });
                                        ui.add_space(5.0);
                                    }
                                });
                        }
                    });
            });

            self.handle_player_action(p_action, ctx);
            if let Some((ch, epg)) = play_archive {
                self.play_timeshift_epg(&ch, &epg);
            }
        });
    }

    fn render_movies_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let total_h = ui.available_height();
        let cat_w = 215.0;

        ui.horizontal_top(|ui| {
            // Movie Categories Sidebar
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(cat_w);
                    ui.set_height(total_h - 10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Film Kategorileri").strong().size(14.0));
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.vod_cat_filter)
                                .hint_text("Kategori ara...")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        let q = normalize_search_text(&self.vod_cat_filter);

                        egui::ScrollArea::vertical()
                            .id_salt("vod_cats_scroll")
                            .show(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        self.selected_vod_cat.is_empty(),
                                        format!("Tüm Filmler ({})", self.catalog.vod_streams.len()),
                                    )
                                    .clicked()
                                {
                                    self.selected_vod_cat.clear();
                                }
                                if ui
                                    .selectable_label(
                                        self.selected_vod_cat == "__fav__",
                                        "⭐ Favori Filmler",
                                    )
                                    .clicked()
                                {
                                    self.selected_vod_cat = "__fav__".to_string();
                                }
                                ui.separator();
                                for cat in &self.catalog.vod_categories {
                                    if self.settings.hide_adult
                                        && crate::util::is_adult_name(&cat.category_name)
                                    {
                                        continue;
                                    }
                                    if !q.is_empty()
                                        && !normalize_search_text(&cat.category_name).contains(&q)
                                    {
                                        continue;
                                    }
                                    let sel = self.selected_vod_cat == cat.category_id;
                                    if ui.selectable_label(sel, &cat.category_name).clicked() {
                                        self.selected_vod_cat = cat.category_id.clone();
                                    }
                                }
                            });
                    });
                });

            ui.add_space(12.0);

            // Virtualized Movie Poster Grid (zero-clone cached index view)
            self.refresh_vod_indices();
            let movies_len = self.cached_vod_indices.len();
            let mut open_movie: Option<VodStream> = None;

            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{movies_len} film bulundu"))
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("vod_sort_combo")
                            .selected_text(self.vod_sort.label_tr())
                            .show_ui(ui, |ui| {
                                for s in [
                                    SortOrder::RecentlyAdded,
                                    SortOrder::NameAsc,
                                    SortOrder::RatingDesc,
                                    SortOrder::YearDesc,
                                ] {
                                    ui.selectable_value(&mut self.vod_sort, s, s.label_tr());
                                }
                            });
                        ui.label(RichText::new("Sırala:").color(theme::TEXT_SECONDARY));
                    });
                });
                ui.add_space(10.0);

                let card_w = 156.0;
                let gap = 12.0;
                let cols = ((ui.available_width() + gap) / (card_w + gap))
                    .floor()
                    .max(1.0) as usize;
                let rows = movies_len.div_ceil(cols);

                egui::ScrollArea::vertical()
                    .id_salt("vod_grid_scroll")
                    .show_rows(ui, 276.0, rows, |ui, row_range| {
                        for r in row_range {
                            ui.horizontal(|ui| {
                                for c in 0..cols {
                                    let idx = r * cols + c;
                                    if idx >= movies_len {
                                        break;
                                    }
                                    let real_idx = self.cached_vod_indices[idx];
                                    let m = self.catalog.vod_streams[real_idx].clone();
                                    if self.render_poster_card(
                                        ui,
                                        ctx,
                                        &m.name,
                                        &m.stream_icon,
                                        m.quality_badge.as_deref(),
                                        &m.rating,
                                        m.year.as_deref(),
                                        card_w,
                                    ) {
                                        open_movie = Some(m);
                                    }
                                    ui.add_space(gap - 10.0);
                                }
                            });
                            ui.add_space(10.0);
                        }
                    });
            });

            if let Some(m) = open_movie {
                self.open_vod_detail(m, ctx);
            }
        });
    }

    fn render_series_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let total_h = ui.available_height();
        let cat_w = 215.0;

        ui.horizontal_top(|ui| {
            // Series Categories Sidebar
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(cat_w);
                    ui.set_height(total_h - 10.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Dizi Kategorileri").strong().size(14.0));
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.series_cat_filter)
                                .hint_text("Kategori ara...")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        let q = normalize_search_text(&self.series_cat_filter);

                        egui::ScrollArea::vertical()
                            .id_salt("series_cats_scroll")
                            .show(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        self.selected_series_cat.is_empty(),
                                        format!(
                                            "Tüm Diziler ({})",
                                            self.catalog.series_items.len()
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.selected_series_cat.clear();
                                }
                                if ui
                                    .selectable_label(
                                        self.selected_series_cat == "__fav__",
                                        "⭐ Favori Diziler",
                                    )
                                    .clicked()
                                {
                                    self.selected_series_cat = "__fav__".to_string();
                                }
                                ui.separator();
                                for cat in &self.catalog.series_categories {
                                    if self.settings.hide_adult
                                        && crate::util::is_adult_name(&cat.category_name)
                                    {
                                        continue;
                                    }
                                    if !q.is_empty()
                                        && !normalize_search_text(&cat.category_name).contains(&q)
                                    {
                                        continue;
                                    }
                                    let sel = self.selected_series_cat == cat.category_id;
                                    if ui.selectable_label(sel, &cat.category_name).clicked() {
                                        self.selected_series_cat = cat.category_id.clone();
                                    }
                                }
                            });
                    });
                });

            ui.add_space(12.0);

            // Virtualized Series Poster Grid (zero-clone cached index view)
            self.refresh_series_indices();
            let series_len = self.cached_series_indices.len();
            let mut open_ser: Option<SeriesItem> = None;

            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{series_len} dizi bulundu"))
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("series_sort_combo")
                            .selected_text(self.series_sort.label_tr())
                            .show_ui(ui, |ui| {
                                for s in [
                                    SortOrder::RecentlyAdded,
                                    SortOrder::NameAsc,
                                    SortOrder::RatingDesc,
                                    SortOrder::YearDesc,
                                ] {
                                    ui.selectable_value(&mut self.series_sort, s, s.label_tr());
                                }
                            });
                        ui.label(RichText::new("Sırala:").color(theme::TEXT_SECONDARY));
                    });
                });
                ui.add_space(10.0);

                let card_w = 156.0;
                let gap = 12.0;
                let cols = ((ui.available_width() + gap) / (card_w + gap))
                    .floor()
                    .max(1.0) as usize;
                let rows = series_len.div_ceil(cols);

                egui::ScrollArea::vertical()
                    .id_salt("series_grid_scroll")
                    .show_rows(ui, 276.0, rows, |ui, row_range| {
                        for r in row_range {
                            ui.horizontal(|ui| {
                                for c in 0..cols {
                                    let idx = r * cols + c;
                                    if idx >= series_len {
                                        break;
                                    }
                                    let real_idx = self.cached_series_indices[idx];
                                    let s = self.catalog.series_items[real_idx].clone();
                                    let yr = if s.release_date.len() >= 4 {
                                        Some(s.release_date[..4].to_string())
                                    } else {
                                        None
                                    };
                                    if self.render_poster_card(
                                        ui,
                                        ctx,
                                        &s.name,
                                        &s.cover,
                                        None,
                                        &s.rating,
                                        yr.as_deref(),
                                        card_w,
                                    ) {
                                        open_ser = Some(s);
                                    }
                                    ui.add_space(gap - 10.0);
                                }
                            });
                            ui.add_space(10.0);
                        }
                    });
            });

            if let Some(s) = open_ser {
                self.open_series_detail(s, ctx);
            }
        });
    }

    fn render_favorites_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.fav_filter, None, "Tümü");
            ui.selectable_value(&mut self.fav_filter, Some(ContentKind::Live), "📺 Canlı TV");
            ui.selectable_value(&mut self.fav_filter, Some(ContentKind::Vod), "🎬 Filmler");
            ui.selectable_value(
                &mut self.fav_filter,
                Some(ContentKind::Series),
                "🍿 Diziler",
            );
        });
        ui.add_space(12.0);

        let favs: Vec<FavoriteEntry> = self
            .favorites_list
            .iter()
            .filter(|f| self.fav_filter.is_none() || self.fav_filter == Some(f.kind))
            .cloned()
            .collect();

        if favs.is_empty() {
            ui.label(
                RichText::new("Henüz favori eklemediniz. Kanal, film veya dizilerdeki ☆ simgesine tıklayarak ekleyebilirsiniz.")
                    .color(theme::TEXT_SECONDARY),
            );
            return;
        }

        let mut remove_fav: Option<FavoriteEntry> = None;
        let mut open_fav: Option<FavoriteEntry> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for f in &favs {
                egui::Frame::new()
                    .fill(theme::BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(48.0, 48.0), Sense::hover());
                            if let Some(tid) =
                                self.image_cache
                                    .get_or_request(ctx, &f.poster_url, ImageKind::Logo)
                            {
                                ui.painter().image(
                                    tid,
                                    rect,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::Pos2::new(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            } else {
                                theme::paint_monogram(ui, rect, &f.title, 8.0);
                            }

                            ui.vertical(|ui| {
                                ui.label(RichText::new(&f.title).strong().size(14.5));
                                ui.horizontal(|ui| {
                                    theme::badge(
                                        ui,
                                        f.kind.label_tr(),
                                        theme::BG_SURFACE_ELEVATED,
                                        theme::ACCENT_CYAN,
                                    );
                                    if !f.category_name.is_empty() {
                                        ui.label(
                                            RichText::new(&f.category_name)
                                                .size(12.0)
                                                .color(theme::TEXT_SECONDARY),
                                        );
                                    }
                                });
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Kaldır").clicked() {
                                        remove_fav = Some(f.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("▶ Aç")
                                                    .color(theme::BG_ROOT)
                                                    .strong(),
                                            )
                                            .fill(theme::ACCENT_CYAN),
                                        )
                                        .clicked()
                                    {
                                        open_fav = Some(f.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(6.0);
            }
        });

        if let Some(f) = remove_fav {
            self.toggle_favorite(f.kind, f.item_id, &f.title, &f.poster_url, &f.category_name);
        }
        if let Some(f) = open_fav {
            match f.kind {
                ContentKind::Live => {
                    if let Some(ch) = self
                        .catalog
                        .live_streams
                        .iter()
                        .find(|c| c.stream_id == f.item_id)
                        .cloned()
                    {
                        self.active_tab = NavTab::LiveTv;
                        self.play_live_channel(&ch, ctx);
                    }
                }
                ContentKind::Vod => {
                    if let Some(v) = self
                        .catalog
                        .vod_streams
                        .iter()
                        .find(|v| v.stream_id == f.item_id)
                        .cloned()
                    {
                        self.open_vod_detail(v, ctx);
                    }
                }
                ContentKind::Series => {
                    if let Some(s) = self
                        .catalog
                        .series_items
                        .iter()
                        .find(|s| s.series_id == f.item_id)
                        .cloned()
                    {
                        self.open_series_detail(s, ctx);
                    }
                }
            }
        }
    }

    fn render_history_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.history_filter, None, "Tümü");
            ui.selectable_value(
                &mut self.history_filter,
                Some(ContentKind::Live),
                "📺 Canlı TV",
            );
            ui.selectable_value(
                &mut self.history_filter,
                Some(ContentKind::Vod),
                "🎬 Filmler",
            );
            ui.selectable_value(
                &mut self.history_filter,
                Some(ContentKind::Series),
                "🍿 Diziler",
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.all_history.is_empty() && ui.button("🗑 Tüm Geçmişi Temizle").clicked()
                {
                    if let Some(acc) = &self.active_account {
                        let _ = self.db.clear_watch_history(acc.id);
                        self.reload_user_collections();
                        self.push_toast("İzleme geçmişi temizlendi.", false);
                    }
                }
            });
        });
        ui.add_space(12.0);

        let entries: Vec<WatchHistoryEntry> = self
            .all_history
            .iter()
            .filter(|h| self.history_filter.is_none() || self.history_filter == Some(h.kind))
            .cloned()
            .collect();

        if entries.is_empty() {
            ui.label(RichText::new("İzleme geçmişiniz henüz boş.").color(theme::TEXT_SECONDARY));
            return;
        }

        let mut resume_item: Option<WatchHistoryEntry> = None;
        let mut delete_item: Option<WatchHistoryEntry> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for h in &entries {
                egui::Frame::new()
                    .fill(theme::BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(50.0, 50.0), Sense::hover());
                            if let Some(tid) =
                                self.image_cache
                                    .get_or_request(ctx, &h.poster_url, ImageKind::Logo)
                            {
                                ui.painter().image(
                                    tid,
                                    rect,
                                    egui::Rect::from_min_max(
                                        egui::Pos2::ZERO,
                                        egui::Pos2::new(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            } else {
                                theme::paint_monogram(ui, rect, &h.title, 8.0);
                            }

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&h.title).strong().size(14.5));
                                    if h.completed {
                                        theme::badge(
                                            ui,
                                            "✓ İZLENDİ",
                                            Color32::from_rgb(6, 78, 59),
                                            theme::ACCENT_GREEN,
                                        );
                                    }
                                });
                                ui.horizontal(|ui| {
                                    theme::badge(
                                        ui,
                                        h.kind.label_tr(),
                                        theme::BG_SURFACE_ELEVATED,
                                        theme::ACCENT_CYAN,
                                    );
                                    if !h.subtitle.is_empty() {
                                        ui.label(
                                            RichText::new(&h.subtitle)
                                                .size(12.0)
                                                .color(theme::TEXT_SECONDARY),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "• {}",
                                            format_unix_datetime(h.last_watched_at)
                                        ))
                                        .size(11.5)
                                        .color(theme::TEXT_MUTED),
                                    );
                                });
                                if h.kind != ContentKind::Live && h.duration_secs > 1.0 {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        theme::paint_progress_bar(
                                            ui,
                                            180.0,
                                            5.0,
                                            h.progress_ratio(),
                                            theme::ACCENT_CYAN,
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} / {}",
                                                format_duration(h.position_secs),
                                                format_duration(h.duration_secs)
                                            ))
                                            .size(11.5)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                }
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("✕").on_hover_text("Geçmişten Sil").clicked() {
                                        delete_item = Some(h.clone());
                                    }
                                    let btn_lbl = if h.kind == ContentKind::Live {
                                        "▶ İzle"
                                    } else if h.completed || h.position_secs < 5.0 {
                                        "▶ Baştan İzle"
                                    } else {
                                        "▶ Devam Et"
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(btn_lbl)
                                                    .color(theme::BG_ROOT)
                                                    .strong(),
                                            )
                                            .fill(theme::ACCENT_CYAN),
                                        )
                                        .clicked()
                                    {
                                        resume_item = Some(h.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(6.0);
            }
        });

        if let Some(h) = resume_item {
            self.resume_from_history(&h, ctx);
        }
        if let Some(h) = delete_item {
            let _ = self.db.remove_history_item(h.account_id, h.kind, h.item_id);
            self.reload_user_collections();
        }
    }

    fn render_settings_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut settings_changed = false;

        egui::ScrollArea::vertical().show(ui, |ui| {
            // Section 1: Active Account & Saved Accounts
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Xtream Hesapları").size(16.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("➕ Yeni Hesap Ekle").clicked() {
                                self.login_form = LoginFormState::new();
                                self.show_add_account = true;
                            }
                            if ui.button("🔄 Katalog Eşitle").clicked() {
                                self.start_catalog_sync(ctx);
                            }
                        });
                    });
                    ui.add_space(8.0);

                    let accounts = self.saved_accounts.clone();
                    let active_id = self.active_account.as_ref().map(|a| a.id);
                    for acc in accounts {
                        let is_cur = active_id == Some(acc.id);
                        egui::Frame::new()
                            .fill(if is_cur {
                                Color32::from_rgba_unmultiplied(56, 189, 248, 22)
                            } else {
                                theme::BG_SURFACE
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if is_cur {
                                    theme::ACCENT_CYAN
                                } else {
                                    theme::BORDER_SUBTLE
                                },
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&acc.name).strong().size(14.5));
                                            if is_cur {
                                                theme::badge(
                                                    ui,
                                                    "AKTİF",
                                                    Color32::from_rgb(6, 78, 59),
                                                    theme::ACCENT_GREEN,
                                                );
                                            }
                                            theme::badge(
                                                ui,
                                                &acc.status,
                                                theme::BG_SURFACE_ELEVATED,
                                                theme::TEXT_SECONDARY,
                                            );
                                        });
                                        let exp = acc
                                            .exp_date
                                            .map(format_unix_date)
                                            .unwrap_or_else(|| "Sınırsız".to_string());
                                        ui.label(
                                            RichText::new(format!(
                                                "Sunucu: {}  •  Kullanıcı: {}  •  Bitiş: {}  •  Bağlantı: {}/{}",
                                                acc.server_url,
                                                acc.username,
                                                exp,
                                                acc.active_cons,
                                                acc.max_connections
                                            ))
                                            .size(12.0)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("Sil").clicked() {
                                                let _ = self.db.delete_account(acc.id);
                                                self.saved_accounts =
                                                    self.db.list_accounts().unwrap_or_default();
                                                if is_cur {
                                                    self.player.stop();
                                                    self.active_account = None;
                                                    self.catalog = CatalogSnapshot::default();
                                                    if let Some(first) =
                                                        self.saved_accounts.first().cloned()
                                                    {
                                                        let _ =
                                                            self.db.set_active_account(first.id);
                                                        self.activate_loaded_account(first, ctx);
                                                    }
                                                }
                                            }
                                            if !is_cur && ui.button("Bu Hesaba Geç").clicked() {
                                                let _ = self.db.set_active_account(acc.id);
                                                self.player.stop();
                                                self.activate_loaded_account(acc.clone(), ctx);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }
                });

            ui.add_space(14.0);

            // Section 2: Video & Player Settings
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Oynatıcı ve Akış Ayarları").size(16.0).strong());
                    ui.add_space(10.0);

                    egui::Grid::new("settings_grid")
                        .num_columns(2)
                        .spacing(Vec2::new(24.0, 10.0))
                        .show(ui, |ui| {
                            ui.label("Canlı TV Akış Formatı:");
                            egui::ComboBox::from_id_salt("live_fmt_cb")
                                .selected_text(self.settings.live_format.label_tr())
                                .show_ui(ui, |ui| {
                                    for fmt in [LiveFormat::Ts, LiveFormat::Hls] {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.live_format,
                                                fmt,
                                                fmt.label_tr(),
                                            )
                                            .changed()
                                        {
                                            settings_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Dahili Oynatıcı Çözünürlüğü:");
                            egui::ComboBox::from_id_salt("res_preset_cb")
                                .selected_text(self.settings.resolution_preset.label_tr())
                                .show_ui(ui, |ui| {
                                    for p in [
                                        ResolutionPreset::Native,
                                        ResolutionPreset::Auto1080p,
                                        ResolutionPreset::Hd720p,
                                        ResolutionPreset::Sd480p,
                                    ] {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.resolution_preset,
                                                p,
                                                p.label_tr(),
                                            )
                                            .changed()
                                        {
                                            settings_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Donanım Hızlandırma:");
                            egui::ComboBox::from_id_salt("hwaccel_cb")
                                .selected_text(self.settings.hwaccel.label_tr())
                                .show_ui(ui, |ui| {
                                    for m in [
                                        HwAccelMode::Auto,
                                        HwAccelMode::None,
                                        HwAccelMode::Vaapi,
                                        HwAccelMode::Nvdec,
                                    ] {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.hwaccel,
                                                m,
                                                m.label_tr(),
                                            )
                                            .changed()
                                        {
                                            settings_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("HTTP User-Agent:");
                            let ua_presets = [
                                "VLC/3.0.20 LibVLC/3.0.20",
                                "IPTVSmartersPro/4.0",
                                "TiviMate/4.7.0",
                                "Mozilla/5.0 (X11; Linux x86_64)",
                            ];
                            egui::ComboBox::from_id_salt("ua_cb")
                                .selected_text(&self.settings.user_agent_preset)
                                .show_ui(ui, |ui| {
                                    for ua in ua_presets {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.user_agent_preset,
                                                ua.to_string(),
                                                ua,
                                            )
                                            .changed()
                                        {
                                            settings_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Harici Oynatıcı:");
                            egui::ComboBox::from_id_salt("ext_player_cb")
                                .selected_text(&self.settings.external_player)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_value(
                                            &mut self.settings.external_player,
                                            "auto".to_string(),
                                            "Otomatik (Bulunan En İyi)",
                                        )
                                        .changed()
                                    {
                                        settings_changed = true;
                                    }
                                    for p in &self.external_players {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.external_player,
                                                p.clone(),
                                                p,
                                            )
                                            .changed()
                                        {
                                            settings_changed = true;
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Yetişkin (+18) İçerikleri Gizle:");
                            if ui
                                .checkbox(&mut self.settings.hide_adult, "Aktif")
                                .changed()
                            {
                                settings_changed = true;
                            }
                            ui.end_row();

                            ui.label("Filmlerde Kaldığı Yerden Devam Et:");
                            if ui
                                .checkbox(&mut self.settings.auto_resume, "Aktif")
                                .changed()
                            {
                                settings_changed = true;
                            }
                            ui.end_row();

                            ui.label("Son İzlenen Kanalı Hatırla:");
                            if ui
                                .checkbox(&mut self.settings.remember_last_channel, "Aktif")
                                .changed()
                            {
                                settings_changed = true;
                            }
                            ui.end_row();
                        });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let mb = self.image_cache.disk_cache_size_mb();
                        ui.label(
                            RichText::new(format!(
                                "Afiş Önbelleği: {mb:.1} MB  •  Veritabanı: {}",
                                self.db.path().display()
                            ))
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("🗑 Afiş Önbelleğini Temizle").clicked() {
                                let n = self.image_cache.clear_disk_cache();
                                self.push_toast(
                                    format!("{n} önbellek dosyası temizlendi."),
                                    false,
                                );
                            }
                        });
                    });
                });

            ui.add_space(14.0);

            // Section 3: Keyboard shortcuts reference
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Klavye Kısayolları").size(16.0).strong());
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Boşluk: Oynat/Duraklat  •  F / Çift Tık: Tam Ekran  •  M: Sessiz  •  ← / →: -10s / +10s  •  Shift+←/→: ±60s  •  ↑ / ↓: Ses  •  PageUp / PageDown: Kanal Değiştir  •  Backspace: Son Kanala Dön  •  C: Tam Ekranda Kanal Listesi  •  Ctrl+F: Arama",
                        )
                        .size(12.5)
                        .color(theme::TEXT_SECONDARY),
                    );
                });
        });

        if settings_changed {
            let _ = self.db.save_settings(&self.settings);
            self.push_toast("Ayarlar kaydedildi.", false);
        }
    }

    fn render_vod_modal(&mut self, ctx: &egui::Context) {
        let Some(vod) = self.open_vod_modal.clone() else {
            return;
        };
        let mut close_modal = false;
        let mut play_at: Option<f64> = None;
        let mut launch_ext = false;
        let mut toggle_fav = false;

        let saved_hist = self.active_account.as_ref().and_then(|acc| {
            self.db
                .get_watch_history_item(acc.id, ContentKind::Vod, vod.stream_id)
                .ok()
                .flatten()
        });
        let is_fav = self
            .favorite_set
            .contains(&(ContentKind::Vod, vod.stream_id));
        let details = self.open_vod_details.clone();

        egui::Window::new(&vod.name)
            .collapsible(false)
            .resizable(true)
            .default_width(680.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    // Poster
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 265.0), Sense::hover());
                    let poster_url = details
                        .as_ref()
                        .map(|d| d.poster_url.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&vod.stream_icon);
                    if let Some(tid) =
                        self.image_cache
                            .get_or_request(ctx, poster_url, ImageKind::Poster)
                    {
                        ui.painter().image(
                            tid,
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        theme::paint_monogram(ui, rect, &vod.name, 10.0);
                    }

                    ui.add_space(14.0);

                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            if let Some(b) = &vod.quality_badge {
                                let (bg, fg) = theme::quality_badge_color(b);
                                theme::badge(ui, b, bg, fg);
                            }
                            let rating = details
                                .as_ref()
                                .map(|d| d.rating.as_str())
                                .filter(|s| !s.is_empty())
                                .unwrap_or(&vod.rating);
                            if !rating.is_empty() && rating != "0" {
                                theme::badge(
                                    ui,
                                    &format!("★ {rating}"),
                                    Color32::from_rgb(120, 53, 15),
                                    theme::ACCENT_AMBER,
                                );
                            }
                            if let Some(yr) = details
                                .as_ref()
                                .map(|d| d.release_date.as_str())
                                .filter(|s| !s.is_empty())
                                .or(vod.year.as_deref())
                            {
                                theme::badge(
                                    ui,
                                    yr,
                                    theme::BG_SURFACE_ELEVATED,
                                    theme::TEXT_PRIMARY,
                                );
                            }
                            if let Some(d) = &details {
                                if !d.duration.is_empty() {
                                    theme::badge(
                                        ui,
                                        &d.duration,
                                        theme::BG_SURFACE_ELEVATED,
                                        theme::TEXT_SECONDARY,
                                    );
                                }
                            }
                        });

                        ui.add_space(8.0);
                        if self.loading_vod_details {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Film detayları yükleniyor...");
                            });
                        } else if let Some(d) = &details {
                            if !d.genre.is_empty() {
                                ui.label(
                                    RichText::new(format!("Tür: {}", d.genre))
                                        .size(12.5)
                                        .color(theme::ACCENT_CYAN),
                                );
                            }
                            if !d.director.is_empty() {
                                ui.label(
                                    RichText::new(format!("Yönetmen: {}", d.director))
                                        .size(12.5)
                                        .color(theme::TEXT_SECONDARY),
                                );
                            }
                            if !d.cast.is_empty() {
                                ui.label(
                                    RichText::new(format!("Oyuncular: {}", d.cast))
                                        .size(12.0)
                                        .color(theme::TEXT_SECONDARY),
                                );
                            }
                            if !d.plot.is_empty() {
                                ui.add_space(6.0);
                                egui::ScrollArea::vertical()
                                    .max_height(110.0)
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(&d.plot).size(13.0));
                                    });
                            }
                        }

                        ui.add_space(12.0);
                        if let Some(hist) = &saved_hist {
                            if !hist.completed && hist.position_secs > 5.0 {
                                ui.label(
                                    RichText::new(format!(
                                        "Kaldığınız yer: {} ({} dk kaldı)",
                                        format_duration(hist.position_secs),
                                        hist.remaining_mins()
                                    ))
                                    .size(12.5)
                                    .color(theme::ACCENT_GREEN),
                                );
                                theme::paint_progress_bar(
                                    ui,
                                    260.0,
                                    6.0,
                                    hist.progress_ratio(),
                                    theme::ACCENT_GREEN,
                                );
                                ui.add_space(8.0);
                            }
                        }

                        ui.horizontal_wrapped(|ui| {
                            if let Some(hist) = &saved_hist {
                                if !hist.completed && hist.position_secs > 5.0 {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(format!(
                                                    "▶ Devam Et ({})",
                                                    format_duration(hist.position_secs)
                                                ))
                                                .strong()
                                                .color(theme::BG_ROOT),
                                            )
                                            .fill(theme::ACCENT_CYAN),
                                        )
                                        .clicked()
                                    {
                                        play_at = Some(hist.position_secs);
                                    }
                                    if ui.button("⏮ Baştan Başlat").clicked() {
                                        play_at = Some(0.0);
                                    }
                                } else if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("▶ Filmi İzle")
                                                .strong()
                                                .color(theme::BG_ROOT),
                                        )
                                        .fill(theme::ACCENT_CYAN),
                                    )
                                    .clicked()
                                {
                                    play_at = Some(0.0);
                                }
                            } else if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("▶ Filmi İzle")
                                            .strong()
                                            .color(theme::BG_ROOT),
                                    )
                                    .fill(theme::ACCENT_CYAN),
                                )
                                .clicked()
                            {
                                play_at = Some(0.0);
                            }

                            if ui.button("↗ Harici Oynatıcı").clicked() {
                                launch_ext = true;
                            }
                            if ui
                                .button(if is_fav {
                                    "★ Favorilerde"
                                } else {
                                    "☆ Favoriye Ekle"
                                })
                                .clicked()
                            {
                                toggle_fav = true;
                            }
                            if let Some(d) = &details {
                                if !d.youtube_trailer.is_empty() && ui.button("🎞 Fragman").clicked()
                                {
                                    let yt = if d.youtube_trailer.starts_with("http") {
                                        d.youtube_trailer.clone()
                                    } else {
                                        format!(
                                            "https://www.youtube.com/watch?v={}",
                                            d.youtube_trailer
                                        )
                                    };
                                    ctx.open_url(egui::OpenUrl::new_tab(yt));
                                }
                            }
                            if ui.button("Kapat").clicked() {
                                close_modal = true;
                            }
                        });
                    });
                });
            });

        if let Some(pos) = play_at {
            self.play_vod(&vod, details.as_ref(), pos);
        }
        if launch_ext {
            if let Some(acc) = &self.active_account {
                let url =
                    XtreamClient::vod_stream_url(acc, vod.stream_id, &vod.container_extension);
                let start = saved_hist
                    .as_ref()
                    .filter(|h| !h.completed)
                    .map(|h| h.position_secs)
                    .unwrap_or(0.0);
                match launch_external_player(
                    &self.settings.external_player,
                    &url,
                    &vod.name,
                    &self.settings.user_agent_preset,
                    start,
                    false,
                ) {
                    Ok(bin) => self.push_toast(format!("{bin} başlatıldı."), false),
                    Err(e) => self.push_toast(e, true),
                }
            }
        }
        if toggle_fav {
            let cat = self.category_name_for(ContentKind::Vod, &vod.category_id);
            self.toggle_favorite(
                ContentKind::Vod,
                vod.stream_id,
                &vod.name,
                &vod.stream_icon,
                &cat,
            );
        }
        if close_modal {
            self.open_vod_modal = None;
        }
    }

    fn render_series_modal(&mut self, ctx: &egui::Context) {
        let Some(series) = self.open_series_modal.clone() else {
            return;
        };
        let mut close_modal = false;
        let mut play_ep: Option<(Episode, f64)> = None;
        let mut toggle_fav = false;
        let is_fav = self
            .favorite_set
            .contains(&(ContentKind::Series, series.series_id));
        let details = self.open_series_details.clone();

        egui::Window::new(&series.name)
            .collapsible(false)
            .resizable(true)
            .default_width(760.0)
            .default_height(560.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(135.0, 200.0), Sense::hover());
                    if let Some(tid) =
                        self.image_cache
                            .get_or_request(ctx, &series.cover, ImageKind::Poster)
                    {
                        ui.painter().image(
                            tid,
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        theme::paint_monogram(ui, rect, &series.name, 10.0);
                    }

                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            if !series.rating.is_empty() && series.rating != "0" {
                                theme::badge(
                                    ui,
                                    &format!("★ {}", series.rating),
                                    Color32::from_rgb(120, 53, 15),
                                    theme::ACCENT_AMBER,
                                );
                            }
                            if !series.genre.is_empty() {
                                theme::badge(
                                    ui,
                                    &series.genre,
                                    theme::BG_SURFACE_ELEVATED,
                                    theme::ACCENT_CYAN,
                                );
                            }
                            if !series.release_date.is_empty() {
                                theme::badge(
                                    ui,
                                    &series.release_date,
                                    theme::BG_SURFACE_ELEVATED,
                                    theme::TEXT_SECONDARY,
                                );
                            }
                        });
                        if !series.plot.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(&series.plot)
                                    .size(12.5)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .button(if is_fav {
                                    "★ Favorilerde"
                                } else {
                                    "☆ Favoriye Ekle"
                                })
                                .clicked()
                            {
                                toggle_fav = true;
                            }
                            if ui.button("Kapat").clicked() {
                                close_modal = true;
                            }
                        });
                    });
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                if self.loading_series_details {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Sezon ve bölümler yükleniyor...");
                    });
                } else if let Some(d) = &details {
                    // Season selector tabs
                    ui.horizontal_wrapped(|ui| {
                        for &season_num in d.episodes_by_season.keys() {
                            let label = format!("Sezon {season_num}");
                            if ui
                                .selectable_label(self.selected_season == season_num, label)
                                .clicked()
                            {
                                self.selected_season = season_num;
                            }
                        }
                    });
                    ui.add_space(8.0);

                    if let Some(episodes) = d.episodes_by_season.get(&self.selected_season) {
                        egui::ScrollArea::vertical()
                            .max_height(280.0)
                            .show(ui, |ui| {
                                for ep in episodes {
                                    let hist = self.series_episode_progress.get(&ep.id);
                                    egui::Frame::new()
                                        .fill(theme::BG_SURFACE)
                                        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin::same(10))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "{}. {}",
                                                                ep.episode_num, ep.title
                                                            ))
                                                            .strong()
                                                            .size(13.5),
                                                        );
                                                        if !ep.duration_str.is_empty() {
                                                            ui.label(
                                                                RichText::new(&ep.duration_str)
                                                                    .size(11.5)
                                                                    .color(theme::TEXT_MUTED),
                                                            );
                                                        }
                                                        if let Some(h) = hist {
                                                            if h.completed {
                                                                theme::badge(
                                                                    ui,
                                                                    "✓ İZLENDİ",
                                                                    Color32::from_rgb(6, 78, 59),
                                                                    theme::ACCENT_GREEN,
                                                                );
                                                            }
                                                        }
                                                    });
                                                    if !ep.plot.is_empty() {
                                                        ui.label(
                                                            RichText::new(&ep.plot)
                                                                .size(11.5)
                                                                .color(theme::TEXT_SECONDARY),
                                                        );
                                                    }
                                                    if let Some(h) = hist {
                                                        if !h.completed && h.position_secs > 5.0 {
                                                            ui.add_space(4.0);
                                                            theme::paint_progress_bar(
                                                                ui,
                                                                200.0,
                                                                5.0,
                                                                h.progress_ratio(),
                                                                theme::ACCENT_CYAN,
                                                            );
                                                        }
                                                    }
                                                });

                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        let (btn_lbl, start_at) = match hist {
                                                            Some(h)
                                                                if !h.completed
                                                                    && h.position_secs > 5.0 =>
                                                            {
                                                                (
                                                                    format!(
                                                                        "▶ Devam ({})",
                                                                        format_duration(
                                                                            h.position_secs
                                                                        )
                                                                    ),
                                                                    h.position_secs,
                                                                )
                                                            }
                                                            _ => ("▶ İzle".to_string(), 0.0),
                                                        };
                                                        if ui
                                                            .add(
                                                                egui::Button::new(
                                                                    RichText::new(btn_lbl)
                                                                        .color(theme::BG_ROOT)
                                                                        .strong(),
                                                                )
                                                                .fill(theme::ACCENT_CYAN),
                                                            )
                                                            .clicked()
                                                        {
                                                            play_ep = Some((ep.clone(), start_at));
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(6.0);
                                }
                            });
                    } else {
                        ui.label(
                            RichText::new("Bu sezon için bölüm bulunamadı.")
                                .color(theme::TEXT_SECONDARY),
                        );
                    }
                }
            });

        if let Some((ep, start_at)) = play_ep {
            self.play_episode(
                &series.name,
                series.series_id,
                &series.cover,
                &ep,
                start_at,
                details,
            );
        }
        if toggle_fav {
            let cat = self.category_name_for(ContentKind::Series, &series.category_id);
            self.toggle_favorite(
                ContentKind::Series,
                series.series_id,
                &series.name,
                &series.cover,
                &cat,
            );
        }
        if close_modal {
            self.open_series_modal = None;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_poster_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        title: &str,
        poster_url: &str,
        quality: Option<&str>,
        rating: &str,
        year: Option<&str>,
        card_w: f32,
    ) -> bool {
        let poster_h = card_w * 1.38;
        let resp = egui::Frame::new()
            .fill(theme::BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(card_w);
                ui.vertical(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(card_w, poster_h), Sense::hover());
                    if let Some(tid) =
                        self.image_cache
                            .get_or_request(ctx, poster_url, ImageKind::Poster)
                    {
                        ui.painter().image(
                            tid,
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        theme::paint_monogram(ui, rect, title, 8.0);
                    }

                    // Top-left rating badge overlay
                    if !rating.is_empty() && rating != "0" && rating != "0.0" {
                        let badge_rect = egui::Rect::from_min_size(
                            rect.min + Vec2::new(6.0, 6.0),
                            Vec2::new(46.0, 20.0),
                        );
                        ui.painter().rect_filled(
                            badge_rect,
                            CornerRadius::same(5),
                            Color32::from_rgba_unmultiplied(15, 23, 42, 220),
                        );
                        ui.painter().text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("★ {rating}"),
                            egui::FontId::proportional(11.0),
                            theme::ACCENT_AMBER,
                        );
                    }

                    if let Some(q) = quality {
                        let badge_rect = egui::Rect::from_min_size(
                            egui::Pos2::new(rect.max.x - 44.0, rect.min.y + 6.0),
                            Vec2::new(38.0, 20.0),
                        );
                        let (bg, fg) = theme::quality_badge_color(q);
                        ui.painter()
                            .rect_filled(badge_rect, CornerRadius::same(5), bg);
                        ui.painter().text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            q,
                            egui::FontId::proportional(10.5),
                            fg,
                        );
                    }

                    ui.add_space(5.0);
                    ui.add(egui::Label::new(RichText::new(title).size(12.5).strong()).truncate());
                    if let Some(yr) = year {
                        ui.label(RichText::new(yr).size(11.0).color(theme::TEXT_MUTED));
                    } else {
                        ui.add_space(14.0);
                    }
                });
            })
            .response
            .interact(Sense::click());

        resp.clicked()
    }

    fn render_continue_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        entry: &WatchHistoryEntry,
    ) -> bool {
        let card_w = 240.0;
        let resp = egui::Frame::new()
            .fill(theme::BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(card_w);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(56.0, 80.0), Sense::hover());
                    if let Some(tid) =
                        self.image_cache
                            .get_or_request(ctx, &entry.poster_url, ImageKind::Poster)
                    {
                        ui.painter().image(
                            tid,
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        theme::paint_monogram(ui, rect, &entry.title, 6.0);
                    }

                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&entry.title).strong().size(13.0))
                                .truncate(),
                        );
                        if !entry.subtitle.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&entry.subtitle)
                                        .size(11.5)
                                        .color(theme::TEXT_SECONDARY),
                                )
                                .truncate(),
                            );
                        }
                        ui.add_space(6.0);
                        theme::paint_progress_bar(
                            ui,
                            165.0,
                            6.0,
                            entry.progress_ratio(),
                            theme::ACCENT_CYAN,
                        );
                        ui.add_space(4.0);
                        let pct = (entry.progress_ratio() * 100.0).round() as u32;
                        ui.label(
                            RichText::new(format!("%{pct} • {} dk kaldı", entry.remaining_mins()))
                                .size(11.0)
                                .color(theme::ACCENT_CYAN),
                        );
                    });
                });
            })
            .response
            .interact(Sense::click());
        resp.clicked()
    }

    fn render_compact_channel_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        entry: &WatchHistoryEntry,
    ) -> bool {
        let resp = egui::Frame::new()
            .fill(theme::BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(185.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 40.0), Sense::hover());
                    if let Some(tid) =
                        self.image_cache
                            .get_or_request(ctx, &entry.poster_url, ImageKind::Logo)
                    {
                        ui.painter().image(
                            tid,
                            rect,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        theme::paint_monogram(ui, rect, &entry.title, 8.0);
                    }
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(&entry.title).strong().size(13.0))
                                .truncate(),
                        );
                        ui.label(
                            RichText::new("● Canlı İzle")
                                .size(11.0)
                                .color(theme::ACCENT_GREEN),
                        );
                    });
                });
            })
            .response
            .interact(Sense::click());
        resp.clicked()
    }

    fn show_toast_overlay(&mut self, ctx: &egui::Context) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        if toast.created_at.elapsed().as_secs() >= 4 {
            self.toast = None;
            return;
        }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("kovan_toast"))
            .fixed_pos(egui::Pos2::new(
                screen.center().x - 200.0,
                screen.max.y - 64.0,
            ))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                let (bg, border) = if toast.is_error {
                    (Color32::from_rgb(76, 20, 26), theme::ACCENT_RED)
                } else {
                    (Color32::from_rgb(16, 38, 52), theme::ACCENT_CYAN)
                };
                egui::Frame::new()
                    .fill(bg)
                    .stroke(Stroke::new(1.2_f32, border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(400.0);
                        ui.label(RichText::new(&toast.text).size(13.0).color(Color32::WHITE));
                    });
            });
    }
}
