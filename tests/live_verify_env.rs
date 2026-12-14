use kovan_iptv::db::Database;
use kovan_iptv::models::{Account, ContentKind, HwAccelMode, LiveFormat, ResolutionPreset};
use kovan_iptv::player::{MediaPlayer, PlayRequest, PlaybackStatus};
use kovan_iptv::util::normalize_server_url;
use kovan_iptv::xtream::XtreamClient;
use std::time::{Duration, Instant};

/// Optional live-server diagnostic test driven strictly by environment variables
/// (`KOVAN_LIVE_URL`, `KOVAN_LIVE_USER`, `KOVAN_LIVE_PASS`).
/// Never runs during normal offline `cargo test`.
#[tokio::test]
#[ignore]
async fn live_server_series_and_gpu_50fps_probe() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let url = std::env::var("KOVAN_LIVE_URL").expect("KOVAN_LIVE_URL required");
    let user = std::env::var("KOVAN_LIVE_USER").expect("KOVAN_LIVE_USER required");
    let pass = std::env::var("KOVAN_LIVE_PASS").expect("KOVAN_LIVE_PASS required");

    let client = XtreamClient::new("VLC/3.0.20 LibVLC/3.0.20").unwrap();
    let draft = Account::new_draft("Probe".to_string(), normalize_server_url(&url), user, pass);
    let authed = client.authenticate(&draft).await.expect("live auth failed");
    println!(
        "[LIVE 1/4] Auth OK: status={}, max_cons={}, tz={}",
        authed.status, authed.max_connections, authed.server_timezone
    );

    let t0 = Instant::now();
    let (series_cats, series_items) = client
        .fetch_series_catalog_only(&authed)
        .await
        .expect("fetch_series_catalog_only failed");
    println!(
        "[LIVE 2/4] Series OK in {:.2}s: {} kategori, {} dizi (ilk: {})",
        t0.elapsed().as_secs_f64(),
        series_cats.len(),
        series_items.len(),
        series_items.first().map(|s| s.name.as_str()).unwrap_or("-")
    );
    assert!(
        series_items.len() > 100,
        "Expected real series catalog, got {}",
        series_items.len()
    );

    let first_sid = series_items[0].series_id;
    let s_details = client
        .fetch_series_info(&authed, first_sid)
        .await
        .expect("fetch_series_info failed");
    let first_ep = s_details
        .episodes_by_season
        .values()
        .flatten()
        .next()
        .expect("first series should have at least 1 episode")
        .clone();
    println!(
        "[LIVE 2b/4] SeriesInfo OK: '{}' -> {} sezon, ilk bölüm id={} ({})",
        s_details.name,
        s_details.episodes_by_season.len(),
        first_ep.id,
        first_ep.container_extension
    );

    // Repair user's existing local DB if present and currently has 0 series
    if let Ok(repair_db) = std::env::var("KOVAN_REPAIR_DB_PATH") {
        let p = std::path::PathBuf::from(repair_db);
        if p.is_file() {
            if let Ok(db) = Database::open_at(&p) {
                if let Ok(Some(acc)) = db.get_active_account() {
                    if let Ok(cat) = db.load_catalog(acc.id) {
                        if cat.series_items.is_empty() {
                            db.replace_series_only(acc.id, &series_cats, &series_items)
                                .expect("repairing existing DB series_items failed");
                            println!(
                                "[LIVE REPAIR] Mevcut yerel DB ({:?}) güncellendi: {} dizi eklendi.",
                                p,
                                series_items.len()
                            );
                        }
                    }
                }
            }
        }
    }

    // 3. Test real GPU NV12 playback on TR: TRT 1 - QHD (1985654.ts) at native 50 FPS
    let mut player = MediaPlayer::new(0.5, true);
    let live_url = XtreamClient::live_stream_url(&authed, 1985654, LiveFormat::Ts);
    player.play(PlayRequest {
        kind: ContentKind::Live,
        item_id: 1985654,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "TR: TRT 1 - QHD".to_string(),
        subtitle: "Ulusal".to_string(),
        poster_url: String::new(),
        url: live_url,
        fallback_url: Some(XtreamClient::live_stream_url(
            &authed,
            1985654,
            LiveFormat::Hls,
        )),
        container_ext: "ts".to_string(),
        start_secs: 0.0,
        known_duration_secs: 0.0,
        audio_track_index: 0,
        subtitle_track_index: None,
        resolution: ResolutionPreset::Native,
        hwaccel: HwAccelMode::Auto,
        user_agent: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
    });

    // Wait for first frame then count unique frames over 2.0 seconds
    let start_wait = Instant::now();
    let mut last_seq = 0u64;
    while start_wait.elapsed() < Duration::from_secs(12) {
        let s = player.snapshot();
        if let PlaybackStatus::Error(e) = s.status {
            panic!("Live TV playback failed: {e}");
        }
        if s.latest_frame.is_some() {
            last_seq = s.frame_seq;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        last_seq > 0,
        "Timed out waiting for first Live TV NV12 frame"
    );

    let measure_start = Instant::now();
    let mut unique_frames = 0u32;
    while measure_start.elapsed() < Duration::from_secs(2) {
        let s = player.snapshot();
        if s.frame_seq != last_seq {
            last_seq = s.frame_seq;
            unique_frames += 1;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let live_snap = player.snapshot();
    let lf = live_snap.latest_frame.as_ref().unwrap();
    let measured_fps = (unique_frames as f64) / measure_start.elapsed().as_secs_f64();
    println!(
        "[LIVE 3/4] Live GPU OK: {}x{} • {} • {} • ölçüm={:.1} FPS ({} kare / 2s)",
        lf.width,
        lf.height,
        live_snap.video_info,
        live_snap.decoder_info,
        measured_fps,
        unique_frames
    );
    assert!(
        live_snap.decoder_info.starts_with("GPU"),
        "Expected GPU hardware decoding, got {}",
        live_snap.decoder_info
    );
    assert!(
        measured_fps >= 38.0,
        "Expected smooth ~50 FPS live playback, got {measured_fps:.1} FPS"
    );

    player.stop();
    tokio::time::sleep(Duration::from_millis(400)).await;

    // 4. Test real Series MKV playback with HTTP Range seek at 60.0s!
    let ep_url =
        XtreamClient::series_episode_url(&authed, first_ep.id, &first_ep.container_extension);
    player.play(PlayRequest {
        kind: ContentKind::Series,
        item_id: first_ep.id,
        parent_series_id: Some(first_sid),
        season_num: Some(first_ep.season),
        episode_num: Some(first_ep.episode_num),
        title: first_ep.title.clone(),
        subtitle: format!("S{:02}E{:02}", first_ep.season, first_ep.episode_num),
        poster_url: String::new(),
        url: ep_url,
        fallback_url: None,
        container_ext: first_ep.container_extension.clone(),
        start_secs: 60.0,
        known_duration_secs: first_ep.duration_secs,
        audio_track_index: 0,
        subtitle_track_index: None,
        resolution: ResolutionPreset::Native,
        hwaccel: HwAccelMode::Auto,
        user_agent: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
    });

    let ep_wait = Instant::now();
    let mut ep_ok = false;
    while ep_wait.elapsed() < Duration::from_secs(12) {
        let s = player.snapshot();
        if let PlaybackStatus::Error(e) = s.status {
            panic!("Series MKV playback failed: {e}");
        }
        if let Some(f) = &s.latest_frame {
            println!(
                "[LIVE 4/4] Series MKV Seek(60s) OK in {:.2}s: {}x{} • {} • {} • pos={:.1}s",
                ep_wait.elapsed().as_secs_f64(),
                f.width,
                f.height,
                s.video_info,
                s.decoder_info,
                s.position_secs
            );
            assert!(s.position_secs >= 59.5);
            ep_ok = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(ep_ok, "Timed out waiting for Series MKV frame after seek");

    player.stop();
}
