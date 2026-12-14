use kovan_iptv::db::Database;
use kovan_iptv::models::{
    Account, AppSettings, CatalogSnapshot, Category, ContentKind, LiveFormat, LiveStream,
    ResolutionPreset, SeriesItem, VodStream, WatchHistoryEntry,
};
use kovan_iptv::util::normalize_search_text;
use std::path::PathBuf;
use std::time::Instant;

fn temp_db_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kovan_test_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("iptv.db")
}

#[test]
fn auto_login_persists_across_reopen_and_multi_account_switch() {
    let db_path = temp_db_path("autologin");

    let acc1_id;
    let acc2_id;
    {
        let db = Database::open_at(&db_path).unwrap();
        let a1 = Account::new_draft(
            "Ev IPTV".to_string(),
            "http://srv1.local:8080".to_string(),
            "serbay".to_string(),
            "pass1".to_string(),
        );
        let saved1 = db.upsert_account(&a1, true).unwrap();
        acc1_id = saved1.id;

        let a2 = Account::new_draft(
            "Yedek IPTV".to_string(),
            "http://srv2.local:8080".to_string(),
            "serbay2".to_string(),
            "pass2".to_string(),
        );
        let saved2 = db.upsert_account(&a2, true).unwrap();
        acc2_id = saved2.id;
    }

    // Reopen fresh Database simulating app restart -> must auto-login to acc2 without re-entering credentials!
    {
        let db = Database::open_at(&db_path).unwrap();
        let active = db
            .get_active_account()
            .unwrap()
            .expect("active account must persist");
        assert_eq!(active.id, acc2_id);
        assert_eq!(active.username, "serbay2");
        assert_eq!(active.password, "pass2");

        // Switch back to acc1
        db.set_active_account(acc1_id).unwrap();
    }

    {
        let db = Database::open_at(&db_path).unwrap();
        let active = db.get_active_account().unwrap().unwrap();
        assert_eq!(active.id, acc1_id);
        assert_eq!(active.name, "Ev IPTV");
    }

    let _ = std::fs::remove_dir_all(db_path.parent().unwrap());
}

#[test]
fn large_catalog_bulk_upsert_and_fast_startup_load() {
    let db_path = temp_db_path("bulk_catalog");
    let db = Database::open_at(&db_path).unwrap();
    let acc = db
        .upsert_account(
            &Account::new_draft(
                "Büyük Liste".to_string(),
                "http://big.local".to_string(),
                "u".to_string(),
                "p".to_string(),
            ),
            true,
        )
        .unwrap();

    let mut snap = CatalogSnapshot::default();
    snap.live_categories.push(Category {
        account_id: acc.id,
        kind: ContentKind::Live,
        category_id: "1".to_string(),
        category_name: "Ulusal".to_string(),
        parent_id: 0,
        position: 0,
    });
    for i in 1..=3000 {
        let name = format!("TR Kanal {i} FHD");
        snap.live_streams.push(LiveStream {
            account_id: acc.id,
            stream_id: i,
            num: i,
            search_key: normalize_search_text(&name),
            name,
            category_id: "1".to_string(),
            stream_icon: String::new(),
            epg_channel_id: String::new(),
            added: 1700000000 + i,
            tv_archive: false,
            tv_archive_duration: 0,
            quality_badge: Some("FHD".to_string()),
            is_adult: false,
        });
    }
    for i in 1..=2000 {
        let name = format!("Türkçe Film {i} (2024)");
        snap.vod_streams.push(VodStream {
            account_id: acc.id,
            stream_id: i,
            num: i,
            search_key: normalize_search_text(&name),
            name,
            category_id: "1".to_string(),
            stream_icon: String::new(),
            rating: "8.1".to_string(),
            rating_5based: 4.05,
            added: 1700000000 + i,
            container_extension: "mp4".to_string(),
            quality_badge: None,
            is_adult: false,
            year: Some("2024".to_string()),
        });
    }
    for i in 1..=500 {
        let name = format!("Dizi Örnek {i}");
        snap.series_items.push(SeriesItem {
            account_id: acc.id,
            series_id: i,
            num: i,
            search_key: normalize_search_text(&name),
            name,
            category_id: "1".to_string(),
            cover: String::new(),
            plot: String::new(),
            cast: String::new(),
            director: String::new(),
            genre: "Dram".to_string(),
            release_date: "2024".to_string(),
            last_modified: 1700000000 + i,
            rating: "8.5".to_string(),
            rating_5based: 4.25,
            youtube_trailer: String::new(),
            backdrop_paths: vec![],
            is_adult: false,
        });
    }

    let t0 = Instant::now();
    db.replace_catalog(acc.id, &snap).unwrap();
    let save_ms = t0.elapsed().as_millis();
    assert!(save_ms < 5000, "bulk save took {save_ms}ms");

    let t1 = Instant::now();
    let loaded = db.load_catalog(acc.id).unwrap();
    let load_ms = t1.elapsed().as_millis();
    assert_eq!(loaded.live_streams.len(), 3000);
    assert_eq!(loaded.vod_streams.len(), 2000);
    assert_eq!(loaded.series_items.len(), 500);
    assert!(load_ms < 1500, "startup catalog load took {load_ms}ms");

    let _ = std::fs::remove_dir_all(db_path.parent().unwrap());
}

#[test]
fn watch_history_resume_completion_favorites_and_settings_persist() {
    let db_path = temp_db_path("history_fav_settings");
    let db = Database::open_at(&db_path).unwrap();
    let acc = db
        .upsert_account(
            &Account::new_draft(
                "Test".to_string(),
                "http://t.local".to_string(),
                "u".to_string(),
                "p".to_string(),
            ),
            true,
        )
        .unwrap();

    // 1. Partial movie (40% watched -> must appear in Continue Watching)
    db.upsert_watch_history(&WatchHistoryEntry {
        account_id: acc.id,
        kind: ContentKind::Vod,
        item_id: 500,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "Inception".to_string(),
        subtitle: "2010".to_string(),
        poster_url: String::new(),
        stream_url: "http://t.local/movie/u/p/500.mp4".to_string(),
        container_ext: "mp4".to_string(),
        position_secs: 2400.0,
        duration_secs: 6000.0,
        completed: false,
        watch_count: 1,
        last_watched_at: 1000,
    })
    .unwrap();

    // 2. Completed series episode (95% watched -> auto-marked completed, excluded from Continue Watching)
    db.upsert_watch_history(&WatchHistoryEntry {
        account_id: acc.id,
        kind: ContentKind::Series,
        item_id: 901,
        parent_series_id: Some(77),
        season_num: Some(1),
        episode_num: Some(1),
        title: "Gibi — Bölüm 1".to_string(),
        subtitle: "Sezon 1 • Bölüm 1".to_string(),
        poster_url: String::new(),
        stream_url: "http://t.local/series/u/p/901.mp4".to_string(),
        container_ext: "mp4".to_string(),
        position_secs: 1900.0,
        duration_secs: 2000.0,
        completed: false,
        watch_count: 1,
        last_watched_at: 2000,
    })
    .unwrap();

    let cont = db.list_continue_watching(acc.id, 10).unwrap();
    assert_eq!(cont.len(), 1);
    assert_eq!(cont[0].item_id, 500);
    assert_eq!(cont[0].position_secs, 2400.0);

    let ep_map = db.episode_progress_map(acc.id, 77).unwrap();
    assert!(
        ep_map[&901].completed,
        "95% watched episode must be marked completed"
    );

    // 3. Favorites toggle on & off
    assert!(db
        .toggle_favorite(acc.id, ContentKind::Live, 101, "TRT 1", "", "Ulusal")
        .unwrap());
    assert_eq!(db.list_favorites(acc.id).unwrap().len(), 1);
    assert!(!db
        .toggle_favorite(acc.id, ContentKind::Live, 101, "TRT 1", "", "Ulusal")
        .unwrap());
    assert!(db.list_favorites(acc.id).unwrap().is_empty());

    // 4. Settings persistence
    let s = AppSettings {
        volume: 0.65,
        live_format: LiveFormat::Hls,
        resolution_preset: ResolutionPreset::Auto1080p,
        ..Default::default()
    };
    db.save_settings(&s).unwrap();

    let reloaded = db.load_settings().unwrap();
    assert!((reloaded.volume - 0.65).abs() < 0.001);
    assert_eq!(reloaded.live_format, LiveFormat::Hls);
    assert_eq!(reloaded.resolution_preset, ResolutionPreset::Auto1080p);

    let _ = std::fs::remove_dir_all(db_path.parent().unwrap());
}
