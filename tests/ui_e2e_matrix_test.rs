use kovan_iptv::app::{KovanApp, NavTab, SortOrder};
use kovan_iptv::models::{
    Account, CatalogSnapshot, Category, ContentKind, EpgEntry, Episode, LiveStream, SeriesDetails,
    SeriesItem, VodDetails, VodStream, WatchHistoryEntry,
};
use kovan_iptv::ui::layout::{
    compute_card_grid_metrics, poster_card_height, CARD_GRID_GAP, COMPACT_CHANNEL_CARD_H,
    COMPACT_CHANNEL_CARD_TARGET_W, CONTINUE_CARD_H, CONTINUE_CARD_TARGET_W,
    HOME_POSTER_CARD_TARGET_W, POSTER_CARD_TARGET_W,
};
use kovan_iptv::util::{detect_quality_badge, extract_year, normalize_search_text};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_temp_dir(label: &str) -> PathBuf {
    let n = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "kovan_ui_matrix_{}_{}_{}",
        label,
        std::process::id(),
        n
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn raw_input_sized(w: f32, h: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w, h),
        )),
        ..Default::default()
    }
}

fn raw_input_with_key(
    w: f32,
    h: f32,
    key: egui::Key,
    modifiers: egui::Modifiers,
) -> egui::RawInput {
    let mut input = raw_input_sized(w, h);
    input.modifiers = modifiers;
    input.events.push(egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    });
    input
}

fn raw_input_with_scroll(w: f32, h: f32, delta_y: f32) -> egui::RawInput {
    let mut input = raw_input_sized(w, h);
    input
        .events
        .push(egui::Event::PointerMoved(egui::pos2(w * 0.65, h * 0.55)));
    input.events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta_y),
        modifiers: egui::Modifiers::NONE,
    });
    input
}

fn build_rich_catalog(acc_id: i64) -> CatalogSnapshot {
    let live_categories = vec![
        Category {
            account_id: acc_id,
            kind: ContentKind::Live,
            category_id: "1".to_string(),
            category_name: "TR: Ulusal".to_string(),
            parent_id: 0,
            position: 0,
        },
        Category {
            account_id: acc_id,
            kind: ContentKind::Live,
            category_id: "2".to_string(),
            category_name: "TR: Spor".to_string(),
            parent_id: 0,
            position: 1,
        },
        Category {
            account_id: acc_id,
            kind: ContentKind::Live,
            category_id: "99".to_string(),
            category_name: "+18 Yetişkin".to_string(),
            parent_id: 0,
            position: 2,
        },
    ];

    let vod_categories = vec![
        Category {
            account_id: acc_id,
            kind: ContentKind::Vod,
            category_id: "10".to_string(),
            category_name: "TR: Aksiyon & Bilim Kurgu".to_string(),
            parent_id: 0,
            position: 0,
        },
        Category {
            account_id: acc_id,
            kind: ContentKind::Vod,
            category_id: "11".to_string(),
            category_name: "TR: Yerli Sinema".to_string(),
            parent_id: 0,
            position: 1,
        },
        Category {
            account_id: acc_id,
            kind: ContentKind::Vod,
            category_id: "98".to_string(),
            category_name: "18+ Adult".to_string(),
            parent_id: 0,
            position: 2,
        },
    ];

    let series_categories = vec![
        Category {
            account_id: acc_id,
            kind: ContentKind::Series,
            category_id: "20".to_string(),
            category_name: "TR: Yerli Diziler".to_string(),
            parent_id: 0,
            position: 0,
        },
        Category {
            account_id: acc_id,
            kind: ContentKind::Series,
            category_id: "21".to_string(),
            category_name: "Yabancı Diziler".to_string(),
            parent_id: 0,
            position: 1,
        },
    ];

    let mut live_streams = Vec::new();
    for i in 1..=30i64 {
        let is_adult = i == 30;
        let name = if i == 1 {
            "TR: beIN SPORTS 1 UHD 4K QHD HEVC VIP [ÇOK UZUN KANAL BAŞLIĞI TAŞMA TESTİ İSTANBUL ŞARKISI ÖĞLEN]".to_string()
        } else if is_adult {
            "+18 Adult Kanal".to_string()
        } else if i % 2 == 0 {
            format!("TR: Spor Kanal {i} FHD")
        } else {
            format!("TR: Ulusal Kanal {i} QHD")
        };
        let cat_id = if is_adult {
            "99"
        } else if i % 2 == 0 {
            "2"
        } else {
            "1"
        };
        live_streams.push(LiveStream {
            account_id: acc_id,
            stream_id: 1000 + i,
            num: i,
            search_key: normalize_search_text(&name),
            quality_badge: detect_quality_badge(&name),
            name,
            category_id: cat_id.to_string(),
            stream_icon: String::new(),
            epg_channel_id: format!("epg.{i}"),
            added: 1_700_000_000 + i * 60,
            tv_archive: i % 3 == 0,
            tv_archive_duration: if i % 3 == 0 { 3 } else { 0 },
            is_adult,
        });
    }

    let mut vod_streams = Vec::new();
    for i in 1..=95i64 {
        let is_adult = i == 95;
        let name = if i == 1 {
            "İSTANBUL Şarkısı ĞÜŞİÖÇ 4K Ultra Uzun Film Adı Taşma ve Elipsis Doğrulaması (2025)"
                .to_string()
        } else if is_adult {
            "+18 Yetişkin Film (2024)".to_string()
        } else {
            format!("Aksiyon Macerası Bölüm {i} ({}) FHD", 2000 + (i % 26))
        };
        let cat_id = if is_adult {
            "98"
        } else if i % 2 == 0 {
            "10"
        } else {
            "11"
        };
        vod_streams.push(VodStream {
            account_id: acc_id,
            stream_id: 2000 + i,
            num: i,
            search_key: normalize_search_text(&name),
            quality_badge: detect_quality_badge(&name),
            year: extract_year(&name),
            name,
            category_id: cat_id.to_string(),
            stream_icon: String::new(),
            rating: format!("{:.1}", 5.0 + (i % 5) as f64 * 0.9),
            rating_5based: 2.5 + (i % 5) as f64 * 0.5,
            added: 1_700_000_000 + i * 3600,
            container_extension: if i % 3 == 0 { "mkv" } else { "mp4" }.to_string(),
            is_adult,
        });
    }

    // Deliberately include Turkish multi-byte non-ASCII release_date values that previously
    // panicked on `&release_date[..4]` (`"Yakında"`, `"202İ"`, `"Özel"`, `"Şubat 2025"`, `""`)!
    let quirky_dates = [
        "Yakında",
        "202İ",
        "Özel",
        "Şubat 2025",
        "",
        "2024-09-15",
        "Çıkış: 2023",
    ];
    let mut series_items = Vec::new();
    for i in 1..=85i64 {
        let is_adult = i == 85;
        let release_date = quirky_dates[(i as usize) % quirky_dates.len()].to_string();
        let name = if i == 1 {
            "Çukur & Işık Gökkuşağı 4K Çok Uzun Dizi Adı Testi (2024)".to_string()
        } else if is_adult {
            "+18 Yetişkin Dizi".to_string()
        } else {
            format!("Anadolu Hikayeleri Sezonlu Dizi {i} HEVC")
        };
        series_items.push(SeriesItem {
            account_id: acc_id,
            series_id: 3000 + i,
            num: i,
            search_key: normalize_search_text(&name),
            name,
            category_id: if i % 2 == 0 { "20" } else { "21" }.to_string(),
            cover: String::new(),
            plot: "Uzun dizi özeti Türkçe karakterlerle: ığüşöç İĞÜŞÖÇ.".to_string(),
            cast: "Oyuncu A, Oyuncu B, Oyuncu C".to_string(),
            director: "Yönetmen X".to_string(),
            genre: "Dram / Aksiyon".to_string(),
            release_date,
            last_modified: 1_710_000_000 + i * 1800,
            rating: format!("{:.1}", 6.2 + (i % 4) as f64 * 0.8),
            rating_5based: 3.1 + (i % 4) as f64 * 0.4,
            youtube_trailer: "dQw4w9WgXcQ".to_string(),
            backdrop_paths: vec![],
            is_adult,
        });
    }

    CatalogSnapshot {
        live_categories,
        vod_categories,
        series_categories,
        live_streams,
        vod_streams,
        series_items,
    }
}

fn seed_history_and_favorites(app: &mut KovanApp, acc_id: i64) {
    let now = chrono::Utc::now().timestamp();
    let db = app.database();

    // Continue Watching (incomplete VOD & Series)
    for i in 1..=8i64 {
        let _ = db.upsert_watch_history(&WatchHistoryEntry {
            account_id: acc_id,
            kind: ContentKind::Vod,
            item_id: 2000 + i,
            parent_series_id: None,
            season_num: None,
            episode_num: None,
            title: format!("Devam Eden Film {i} — Uzun Başlık Testi"),
            subtitle: "2024".to_string(),
            poster_url: String::new(),
            stream_url: format!("http://demo.local:8080/movie/u/p/{}.mp4", 2000 + i),
            container_ext: "mp4".to_string(),
            position_secs: 900.0 + (i as f64) * 60.0,
            duration_secs: 5400.0,
            completed: false,
            watch_count: 1,
            last_watched_at: now - i * 120,
        });
    }

    // Completed episode + partial episode for Series 3001
    let _ = db.upsert_watch_history(&WatchHistoryEntry {
        account_id: acc_id,
        kind: ContentKind::Series,
        item_id: 90001,
        parent_series_id: Some(3001),
        season_num: Some(1),
        episode_num: Some(1),
        title: "Çukur — Bölüm 1".to_string(),
        subtitle: "Sezon 1 • Bölüm 1".to_string(),
        poster_url: String::new(),
        stream_url: "http://demo.local:8080/series/u/p/90001.mkv".to_string(),
        container_ext: "mkv".to_string(),
        position_secs: 3100.0,
        duration_secs: 3200.0,
        completed: true,
        watch_count: 1,
        last_watched_at: now - 300,
    });
    let _ = db.upsert_watch_history(&WatchHistoryEntry {
        account_id: acc_id,
        kind: ContentKind::Series,
        item_id: 90002,
        parent_series_id: Some(3001),
        season_num: Some(1),
        episode_num: Some(2),
        title: "Çukur — Bölüm 2".to_string(),
        subtitle: "Sezon 1 • Bölüm 2".to_string(),
        poster_url: String::new(),
        stream_url: "http://demo.local:8080/series/u/p/90002.mkv".to_string(),
        container_ext: "mkv".to_string(),
        position_secs: 640.0,
        duration_secs: 3200.0,
        completed: false,
        watch_count: 1,
        last_watched_at: now - 60,
    });

    // Recent Live Channels
    for i in 1..=8i64 {
        let _ = db.upsert_watch_history(&WatchHistoryEntry {
            account_id: acc_id,
            kind: ContentKind::Live,
            item_id: 1000 + i,
            parent_series_id: None,
            season_num: None,
            episode_num: None,
            title: format!("TR: Son İzlenen Kanal {i} FHD"),
            subtitle: "TR: Ulusal".to_string(),
            poster_url: String::new(),
            stream_url: format!("http://demo.local:8080/live/u/p/{}.ts", 1000 + i),
            container_ext: "ts".to_string(),
            position_secs: 0.0,
            duration_secs: 0.0,
            completed: false,
            watch_count: 2,
            last_watched_at: now - i * 30,
        });
    }

    // Favorites across Live, VOD, Series
    let _ = db.toggle_favorite(
        acc_id,
        ContentKind::Live,
        1001,
        "TR: beIN SPORTS 1 UHD 4K",
        "",
        "TR: Spor",
    );
    let _ = db.toggle_favorite(
        acc_id,
        ContentKind::Vod,
        2001,
        "İSTANBUL Şarkısı 4K Çok Uzun Favori Film Adı",
        "",
        "TR: Yerli Sinema",
    );
    let _ = db.toggle_favorite(
        acc_id,
        ContentKind::Series,
        3001,
        "Çukur & Işık Gökkuşağı 4K",
        "",
        "TR: Yerli Diziler",
    );

    app.reload_collections_for_test();
}

#[test]
fn card_grid_metrics_never_overflow_and_cut_at_card_start_across_all_widths() {
    struct CardConfig {
        name: &'static str,
        target_w: f32,
        height_fn: fn(f32) -> f32,
    }
    let configs = [
        CardConfig {
            name: "movies/series poster",
            target_w: POSTER_CARD_TARGET_W,
            height_fn: poster_card_height,
        },
        CardConfig {
            name: "home poster",
            target_w: HOME_POSTER_CARD_TARGET_W,
            height_fn: poster_card_height,
        },
        CardConfig {
            name: "continue watching",
            target_w: CONTINUE_CARD_TARGET_W,
            height_fn: |_| CONTINUE_CARD_H,
        },
        CardConfig {
            name: "compact channel",
            target_w: COMPACT_CHANNEL_CARD_TARGET_W,
            height_fn: |_| COMPACT_CHANNEL_CARD_H,
        },
    ];

    for CardConfig {
        name,
        target_w,
        height_fn,
    } in configs
    {
        // 1. Exhaustive 0.5px sweep from 60px to 3840px (7,561 distinct widths per card type!)
        let mut w_half = 120usize; // 60.0px
        while w_half <= 7680 {
            let usable_w = (w_half as f32) * 0.5;
            let m = compute_card_grid_metrics(
                usable_w,
                target_w,
                CARD_GRID_GAP,
                CARD_GRID_GAP,
                height_fn,
            );
            assert!(m.cols >= 1, "{name}: cols must be >= 1 at {usable_w}");
            assert!(
                m.total_row_width() <= usable_w + 1e-4,
                "{name}: row width {} overflowed usable width {usable_w} (cols={})",
                m.total_row_width(),
                m.cols
            );
            w_half += 1;
        }

        // 2. Exact boundary step-down check: cuts cleanly at the start of the Nth card!
        for n in 2usize..=12 {
            let threshold = (n as f32) * target_w + ((n - 1) as f32) * CARD_GRID_GAP + 0.5;
            let at_threshold = compute_card_grid_metrics(
                threshold,
                target_w,
                CARD_GRID_GAP,
                CARD_GRID_GAP,
                height_fn,
            );
            let just_below = compute_card_grid_metrics(
                threshold - 0.5,
                target_w,
                CARD_GRID_GAP,
                CARD_GRID_GAP,
                height_fn,
            );
            assert_eq!(
                at_threshold.cols, n,
                "{name}: expected {n} cols at exact threshold {threshold}"
            );
            assert_eq!(
                just_below.cols,
                n - 1,
                "{name}: expected immediate drop to {} cols at {} (card start boundary, never mid-card)",
                n - 1,
                threshold - 0.5
            );
        }
    }
}

#[test]
fn kovan_app_cards_never_clip_horizontally_during_window_resize_sweep() {
    let dir = unique_temp_dir("resize_sweep");
    let ctx = egui::Context::default();
    let mut app = KovanApp::new_with_data_dir(&ctx, None, dir.clone());

    let acc = app.seed_account_and_catalog_for_test(
        Account::new_draft(
            "Test Hesap".to_string(),
            "http://demo.local:8080".to_string(),
            "user".to_string(),
            "pass".to_string(),
        ),
        build_rich_catalog(1),
    );
    seed_history_and_favorites(&mut app, acc.id);

    let views: &[(&str, NavTab, &str)] = &[
        ("Home", NavTab::Home, ""),
        ("HomeGlobalSearch", NavTab::Home, "a"),
        ("Movies", NavTab::Movies, ""),
        ("Series", NavTab::Series, ""),
    ];

    for &(view_name, tab, search) in views {
        app.set_active_tab(tab);
        *app.global_search_mut() = search.to_string();

        for &height in &[520.0_f32, 820.0_f32] {
            let mut width = 500.0_f32;
            while width <= 2400.0 {
                // Run 2 frames per resize so egui panel/scroll layout settles completely
                for _ in 0..2 {
                    let _ = ctx.run(raw_input_sized(width, height), |ctx| {
                        app.update_ui(ctx);
                    });
                }

                let bounds = app.last_rendered_card_bounds();
                assert!(
                    !bounds.is_empty(),
                    "{view_name}: expected rendered cards at {width}x{height}"
                );
                for (i, &(card_rect, clip_rect)) in bounds.iter().enumerate() {
                    assert!(
                        card_rect.min.x >= clip_rect.min.x - 0.5,
                        "{view_name} @ {width}x{height} card #{i}: left edge {:.2} clipped past clip_rect.min.x {:.2}",
                        card_rect.min.x,
                        clip_rect.min.x
                    );
                    assert!(
                        card_rect.max.x <= clip_rect.max.x + 0.5,
                        "{view_name} @ {width}x{height} card #{i}: right edge {:.2} clipped mid-card past clip_rect.max.x {:.2}",
                        card_rect.max.x,
                        clip_rect.max.x
                    );
                }

                width += 19.0; // prime step hits every fractional column alignment
            }
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kovan_app_e2e_all_tabs_modals_filters_utf8_and_shortcuts_matrix() {
    let dir = unique_temp_dir("full_matrix");
    let ctx = egui::Context::default();
    let mut app = KovanApp::new_with_data_dir(&ctx, None, dir.clone());

    // 1. Initially shows Login Screen when no accounts exist
    assert!(app.is_login_visible());
    let out = ctx.run(raw_input_sized(920.0, 600.0), |ctx| app.update_ui(ctx));
    assert!(!out.shapes.is_empty());

    // 2. Seed two accounts + rich Turkish/edge-case catalog + history + favorites
    let _acc1 = app
        .database()
        .upsert_account(
            &Account::new_draft(
                "Yedek Hesap".to_string(),
                "http://backup.local:8080".to_string(),
                "u2".to_string(),
                "p2".to_string(),
            ),
            false,
        )
        .unwrap();
    let acc2 = app.seed_account_and_catalog_for_test(
        Account::new_draft(
            "Ana Hesap".to_string(),
            "http://demo.local:8080".to_string(),
            "u1".to_string(),
            "p1".to_string(),
        ),
        build_rich_catalog(2),
    );
    seed_history_and_favorites(&mut app, acc2.id);
    assert!(!app.is_login_visible());

    // Seed EPG (live NOW + past archive) for Live TV
    let now = chrono::Utc::now().timestamp();
    app.set_epg_for_test(
        1003,
        vec![
            EpgEntry {
                id: "past".to_string(),
                epg_id: "epg.3".to_string(),
                title: "Gece Bülteni".to_string(),
                description: "Arşivlenebilir geçmiş program".to_string(),
                lang: "tr".to_string(),
                start_ts: now - 7200,
                stop_ts: now - 3600,
                has_archive: true,
            },
            EpgEntry {
                id: "now".to_string(),
                epg_id: "epg.3".to_string(),
                title: "Şampiyonlar Ligi Özel Yayını".to_string(),
                description: "Canlı maç analizi".to_string(),
                lang: "tr".to_string(),
                start_ts: now - 900,
                stop_ts: now + 2700,
                has_archive: false,
            },
        ],
    );

    // 3. Test every NavTab across narrow (640x480), min (920x600), default (1320x820), and 4K (2560x1440)
    let all_tabs = [
        NavTab::Home,
        NavTab::LiveTv,
        NavTab::Movies,
        NavTab::Series,
        NavTab::Favorites,
        NavTab::History,
        NavTab::Settings,
    ];
    let sizes = [
        (640.0, 480.0),
        (920.0, 600.0),
        (1320.0, 820.0),
        (2560.0, 1440.0),
    ];

    for tab in all_tabs {
        app.set_active_tab(tab);
        for &(w, h) in &sizes {
            let out = ctx.run(raw_input_sized(w, h), |ctx| app.update_ui(ctx));
            assert!(
                !out.shapes.is_empty(),
                "Tab {tab:?} at {w}x{h} emitted no shapes"
            );
        }
    }

    // 4. Test combined global_search + live_channel_search intersection
    app.set_active_tab(NavTab::LiveTv);
    *app.global_search_mut() = "spor".to_string();
    *app.live_channel_search_mut() = "kanal 4".to_string();
    assert_eq!(
        app.filtered_live_count_for_test(),
        1,
        "Global + local Live TV searches must intersect cleanly"
    );
    *app.live_channel_search_mut() = String::new();
    *app.global_search_mut() = String::new();

    // 5. Test all 4 SortOrders + category filters + hide_adult toggle + virtual scroll wheel
    for hide_adult in [true, false] {
        app.set_hide_adult(hide_adult);
        for sort in [
            SortOrder::RecentlyAdded,
            SortOrder::NameAsc,
            SortOrder::RatingDesc,
            SortOrder::YearDesc,
        ] {
            app.set_vod_sort(sort);
            app.set_series_sort(sort);
            for cat in ["", "__fav__", "10", "20"] {
                app.set_selected_vod_cat(cat);
                app.set_active_tab(NavTab::Movies);
                let _ = ctx.run(raw_input_with_scroll(1200.0, 720.0, -450.0), |ctx| {
                    app.update_ui(ctx);
                });

                app.set_selected_series_cat(cat);
                app.set_active_tab(NavTab::Series);
                let _ = ctx.run(raw_input_with_scroll(1200.0, 720.0, -450.0), |ctx| {
                    app.update_ui(ctx);
                });
            }
        }
    }
    app.set_selected_vod_cat("");
    app.set_selected_series_cat("");
    app.set_selected_live_cat("__recent__");
    app.set_active_tab(NavTab::LiveTv);
    let _ = ctx.run(raw_input_sized(1200.0, 720.0), |ctx| app.update_ui(ctx));
    app.set_selected_live_cat("");

    // 6. Test Turkish search on Favorites & History
    *app.global_search_mut() = "istanbul".to_string();
    for tab in [NavTab::Home, NavTab::Favorites, NavTab::History] {
        app.set_active_tab(tab);
        let _ = ctx.run(raw_input_sized(1024.0, 680.0), |ctx| app.update_ui(ctx));
    }
    *app.global_search_mut() = String::new();

    // 7. Test VOD Modal with auto_resume = true & false at narrow & default sizes + Escape dismissal
    let sample_vod = VodStream {
        account_id: acc2.id,
        stream_id: 2001,
        num: 1,
        name: "İSTANBUL Şarkısı 4K".to_string(),
        search_key: "istanbul sarkisi 4k".to_string(),
        category_id: "11".to_string(),
        stream_icon: String::new(),
        rating: "8.7".to_string(),
        rating_5based: 4.35,
        added: 1_700_000_000,
        container_extension: "mkv".to_string(),
        quality_badge: Some("4K".to_string()),
        is_adult: false,
        year: Some("2025".to_string()),
    };
    let sample_vod_details = VodDetails {
        stream_id: 2001,
        name: "İSTANBUL Şarkısı 4K".to_string(),
        plot: "Uzun film özeti... ".repeat(20),
        cast: "Oyuncu 1, Oyuncu 2".to_string(),
        director: "Yönetmen".to_string(),
        genre: "Dram".to_string(),
        release_date: "2025-02-01".to_string(),
        duration: "02:05:00".to_string(),
        duration_secs: 7500.0,
        rating: "8.7".to_string(),
        youtube_trailer: "abc123".to_string(),
        container_extension: "mkv".to_string(),
        ..Default::default()
    };

    app.open_vod_modal_for_test(sample_vod, Some(sample_vod_details));
    assert!(app.has_open_vod_modal());
    for auto_res in [true, false] {
        app.set_auto_resume(auto_res);
        for &(w, h) in &[(600.0, 480.0), (1280.0, 720.0)] {
            let _ = ctx.run(raw_input_sized(w, h), |ctx| app.update_ui(ctx));
        }
    }
    // Escape closes VOD modal
    let _ = ctx.run(
        raw_input_with_key(1280.0, 720.0, egui::Key::Escape, egui::Modifiers::NONE),
        |ctx| app.update_ui(ctx),
    );
    assert!(
        !app.has_open_vod_modal(),
        "Escape must close open VOD detail modal"
    );

    // 8. Test Series Modal with multi-season episodes, completed & partial history, Escape close
    let mut eps = BTreeMap::new();
    eps.insert(
        1u32,
        vec![
            Episode {
                id: 90001,
                episode_num: 1,
                season: 1,
                title: "Bölüm 1: Başlangıç".to_string(),
                container_extension: "mkv".to_string(),
                plot: "İlk bölüm özeti".to_string(),
                duration_secs: 3200.0,
                duration_str: "00:53:20".to_string(),
                ..Default::default()
            },
            Episode {
                id: 90002,
                episode_num: 2,
                season: 1,
                title: "Bölüm 2: Devam Eden Çok Uzun Bölüm Başlığı".to_string(),
                container_extension: "mkv".to_string(),
                plot: "İkinci bölüm özeti".to_string(),
                duration_secs: 3200.0,
                duration_str: "00:53:20".to_string(),
                ..Default::default()
            },
        ],
    );
    eps.insert(2u32, vec![]);

    let sample_series = SeriesItem {
        account_id: acc2.id,
        series_id: 3001,
        num: 1,
        name: "Çukur & Işık Gökkuşağı".to_string(),
        search_key: "cukur isik gokkusagi".to_string(),
        category_id: "20".to_string(),
        cover: String::new(),
        plot: String::new(),
        cast: String::new(),
        director: String::new(),
        genre: String::new(),
        release_date: "Yakında".to_string(),
        last_modified: 1_710_000_000,
        rating: "8.4".to_string(),
        rating_5based: 4.2,
        youtube_trailer: String::new(),
        backdrop_paths: vec![],
        is_adult: false,
    };
    let sample_series_details = SeriesDetails {
        series_id: 3001,
        name: "Çukur & Işık Gökkuşağı".to_string(),
        plot: "Detaydan gelen uzun özet ".repeat(12),
        cast: "Başrol A, Başrol B".to_string(),
        director: "Yönetmen Z".to_string(),
        genre: "Aksiyon / Suç".to_string(),
        release_date: "2024".to_string(),
        rating: "8.4".to_string(),
        youtube_trailer: "xyz789".to_string(),
        episodes_by_season: eps,
        ..Default::default()
    };

    app.open_series_modal_for_test(sample_series, Some(sample_series_details));
    assert!(app.has_open_series_modal());
    for auto_res in [true, false] {
        app.set_auto_resume(auto_res);
        for &(w, h) in &[(600.0, 480.0), (1280.0, 720.0)] {
            let _ = ctx.run(raw_input_sized(w, h), |ctx| app.update_ui(ctx));
        }
    }
    let _ = ctx.run(
        raw_input_with_key(1280.0, 720.0, egui::Key::Escape, egui::Modifiers::NONE),
        |ctx| app.update_ui(ctx),
    );
    assert!(
        !app.has_open_series_modal(),
        "Escape must close open Series detail modal"
    );

    // 9. Test layered Escape from fullscreen -> full_stage -> mini_player
    app.set_player_stage_flags_for_test(true, true);
    let _ = ctx.run(
        raw_input_with_key(1280.0, 720.0, egui::Key::Escape, egui::Modifiers::NONE),
        |ctx| app.update_ui(ctx),
    );
    assert!(
        !app.is_player_fullscreen(),
        "First Escape must exit fullscreen"
    );
    assert!(app.is_player_full_stage());

    let _ = ctx.run(
        raw_input_with_key(1280.0, 720.0, egui::Key::Escape, egui::Modifiers::NONE),
        |ctx| app.update_ui(ctx),
    );
    assert!(
        !app.is_player_full_stage(),
        "Second Escape must collapse full_stage player back to catalog"
    );
    assert!(app.is_mini_player_active());

    // 10. Test Ctrl+F shortcut + persistence reload on new KovanApp instance
    let _ = ctx.run(
        raw_input_with_key(1280.0, 720.0, egui::Key::F, egui::Modifiers::CTRL),
        |ctx| app.update_ui(ctx),
    );
    app.set_auto_resume(false);
    app.set_hide_adult(false);
    drop(app);

    let ctx2 = egui::Context::default();
    let reloaded = KovanApp::new_with_data_dir(&ctx2, None, dir.clone());
    assert!(
        reloaded.active_account().is_some(),
        "Auto-login must restore saved active account from SQLite"
    );
    assert!(!reloaded.settings().auto_resume);
    assert!(!reloaded.settings().hide_adult);

    let _ = std::fs::remove_dir_all(&dir);
}
