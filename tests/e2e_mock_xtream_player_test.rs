use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use kovan_iptv::db::Database;
use kovan_iptv::models::{
    Account, ContentKind, HwAccelMode, LiveFormat, ResolutionPreset, WatchHistoryEntry,
};
use kovan_iptv::player::{MediaPlayer, PlayRequest, PlaybackStatus};
use kovan_iptv::xtream::XtreamClient;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct MockMediaFiles {
    dir: PathBuf,
    live_ts: Vec<u8>,
    vod_mp4: Vec<u8>,
    silent_mp4: Vec<u8>,
}

impl MockMediaFiles {
    fn generate() -> Self {
        let dir = std::env::temp_dir().join(format!("kovan_e2e_media_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let live_path = dir.join("live.ts");
        let vod_path = dir.join("vod.mp4");
        let silent_path = dir.join("silent.mp4");

        // Generate 3s MPEG-TS live stream with video + audio
        let st1 = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=3:size=320x180:rate=30",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=3",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-f",
                "mpegts",
                live_path.to_str().unwrap(),
                "-y",
            ])
            .status()
            .expect("ffmpeg must be installed");
        assert!(st1.success(), "ffmpeg failed generating live.ts");

        // Generate 4s MP4 VOD with video + audio + faststart
        let st2 = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=4:size=320x180:rate=30",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=520:duration=4",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-movflags",
                "+faststart",
                vod_path.to_str().unwrap(),
                "-y",
            ])
            .status()
            .unwrap();
        assert!(st2.success(), "ffmpeg failed generating vod.mp4");

        // Generate 2s silent MP4 (video-only) to test silent-stream fallback!
        let st3 = Command::new("ffmpeg")
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=2:size=320x180:rate=30",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-an",
                "-movflags",
                "+faststart",
                silent_path.to_str().unwrap(),
                "-y",
            ])
            .status()
            .unwrap();
        assert!(st3.success(), "ffmpeg failed generating silent.mp4");

        Self {
            live_ts: std::fs::read(&live_path).unwrap(),
            vod_mp4: std::fs::read(&vod_path).unwrap(),
            silent_mp4: std::fs::read(&silent_path).unwrap(),
            dir,
        }
    }
}

impl Drop for MockMediaFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn start_mock_xtream_server(
    media: Arc<MockMediaFiles>,
) -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://127.0.0.1:{}", addr.port());

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let media_cl = Arc::clone(&media);
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let Ok(n) = socket.read(&mut buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("/");

                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                let params: HashMap<String, String> = query
                    .split('&')
                    .filter_map(|kv| kv.split_once('='))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect();

                if path == "/player_api.php" {
                    let user = params.get("username").map(String::as_str).unwrap_or("");
                    let pass = params.get("password").map(String::as_str).unwrap_or("");
                    if user != "demo" || pass != "pass123" {
                        let body = r#"{"user_info":{"auth":0}}"#;
                        send_http(&mut socket, "200 OK", "application/json", body.as_bytes()).await;
                        return;
                    }
                    let action = params.get("action").map(String::as_str).unwrap_or("");
                    let body = match action {
                        "" => r#"{"user_info":{"auth":1,"status":"Active","exp_date":"1893456000","is_trial":"0","active_cons":"0","max_connections":"1"},"server_info":{"timezone":"Europe/Istanbul"}}"#.to_string(),
                        "get_live_categories" => r#"[{"category_id":"1","category_name":"TR Ulusal","parent_id":0}]"#.to_string(),
                        "get_vod_categories" => r#"[{"category_id":"10","category_name":"Bilim Kurgu","parent_id":0}]"#.to_string(),
                        "get_series_categories" => r#"[{"category_id":"20","category_name":"Komedi","parent_id":0}]"#.to_string(),
                        "get_live_streams" => r#"[{"num":1,"name":"TRT 1 FHD","stream_id":101,"stream_icon":"","epg_channel_id":"trt1","added":"1700000000","is_adult":"0","category_id":"1","tv_archive":1,"tv_archive_duration":3}]"#.to_string(),
                        "get_vod_streams" => r#"[{"num":1,"name":"Test Filmi (2025) 1080p","stream_id":201,"stream_icon":"","rating":"8.4","rating_5based":4.2,"added":"1700000100","is_adult":"0","category_id":"10","container_extension":"mp4"},{"num":2,"name":"Sessiz Belgesel","stream_id":202,"stream_icon":"","rating":"7.5","rating_5based":3.75,"added":"1700000050","is_adult":"0","category_id":"10","container_extension":"mp4"}]"#.to_string(),
                        "get_series" => r#"[{"num":1,"name":"Gibi","series_id":301,"cover":"","plot":"Yılmaz, İlkkan ve Ersoy","cast":"Feyyaz Yiğit","director":"Ömer Sinir","genre":"Komedi","releaseDate":"2021","last_modified":"1700000200","rating":"9.0","rating_5based":4.5,"category_id":"20"}]"#.to_string(),
                        "get_vod_info" => r#"{"info":{"name":"Test Filmi","plot":"Harika bir test filmi.","director":"Yönetmen","genre":"Bilim Kurgu","duration":"00:00:04","duration_secs":4,"rating":"8.4"},"movie_data":{"name":"Test Filmi","container_extension":"mp4"}}"#.to_string(),
                        "get_series_info" => r#"{"seasons":[{"season_number":1,"name":"Sezon 1","episode_count":1}],"info":{"name":"Gibi","plot":"Komedi dizisi","rating":"9.0"},"episodes":{"1":[{"id":"401","episode_num":1,"season":1,"title":"Kokariç","container_extension":"mp4","info":{"duration":"00:00:04","duration_secs":4}}]}}"#.to_string(),
                        "get_short_epg" => {
                            let t = STANDARD.encode("Ana Haber");
                            let d = STANDARD.encode("Günün özeti");
                            format!(r#"{{"epg_listings":[{{"id":"1","epg_id":"1","title":"{t}","description":"{d}","lang":"tr","start_timestamp":1760000000,"stop_timestamp":1760003600,"has_archive":1}}]}}"#)
                        }
                        _ => "[]".to_string(),
                    };
                    send_http(&mut socket, "200 OK", "application/json", body.as_bytes()).await;
                } else if path == "/live/demo/pass123/101.ts" {
                    send_http(&mut socket, "200 OK", "video/mp2t", &media_cl.live_ts).await;
                } else if path == "/movie/demo/pass123/201.mp4"
                    || path == "/series/demo/pass123/401.mp4"
                {
                    send_http(&mut socket, "200 OK", "video/mp4", &media_cl.vod_mp4).await;
                } else if path == "/movie/demo/pass123/202.mp4" {
                    send_http(&mut socket, "200 OK", "video/mp4", &media_cl.silent_mp4).await;
                } else {
                    send_http(&mut socket, "404 Not Found", "text/plain", b"not found").await;
                }
            });
        }
    });

    (base_url, handle)
}

async fn send_http(
    socket: &mut tokio::net::TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = socket.write_all(header.as_bytes()).await;
    let _ = socket.write_all(body).await;
    let _ = socket.flush().await;
}

#[tokio::test]
async fn full_e2e_xtream_login_sync_autologin_and_ffmpeg_playback() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let media = Arc::new(MockMediaFiles::generate());
    let (base_url, server_handle) = start_mock_xtream_server(Arc::clone(&media)).await;

    let db_dir = std::env::temp_dir().join(format!("kovan_e2e_db_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&db_dir);
    let db_path = db_dir.join("iptv.db");

    let client = XtreamClient::new("VLC/3.0.20 LibVLC/3.0.20").unwrap();

    // 1. Reject invalid credentials cleanly
    let bad_acc = Account::new_draft(
        "Yanlış".to_string(),
        base_url.clone(),
        "demo".to_string(),
        "wrong".to_string(),
    );
    assert!(client.authenticate(&bad_acc).await.is_err());

    // 2. Authenticate valid Xtream account, save to SQLite, sync full catalog
    let draft = Account::new_draft(
        "Ev IPTV".to_string(),
        base_url.clone(),
        "demo".to_string(),
        "pass123".to_string(),
    );
    let authed = client
        .authenticate(&draft)
        .await
        .expect("auth should succeed");
    assert_eq!(authed.status, "Active");
    assert_eq!(authed.max_connections, 1);

    let db = Database::open_at(&db_path).unwrap();
    let saved_acc = db.upsert_account(&authed, true).unwrap();
    let catalog = client
        .fetch_full_catalog(&saved_acc, None)
        .await
        .expect("catalog sync should succeed");
    assert_eq!(catalog.live_streams.len(), 1);
    assert_eq!(catalog.vod_streams.len(), 2);
    assert_eq!(catalog.series_items.len(), 1);
    db.replace_catalog(saved_acc.id, &catalog).unwrap();

    // Verify VOD details, Series details, and Base64 EPG fetch
    let vod_info = client.fetch_vod_info(&saved_acc, 201).await.unwrap();
    assert_eq!(vod_info.duration_secs, 4.0);
    let series_info = client.fetch_series_info(&saved_acc, 301).await.unwrap();
    assert_eq!(series_info.episodes_by_season[&1][0].id, 401);
    let epg = client.fetch_short_epg(&saved_acc, 101, 5).await.unwrap();
    assert_eq!(epg[0].title, "Ana Haber");

    // 3. Reopen DB -> Auto-login & cached catalog loaded instantly
    drop(db);
    let db2 = Database::open_at(&db_path).unwrap();
    let auto_acc = db2
        .get_active_account()
        .unwrap()
        .expect("auto-login must succeed");
    assert_eq!(auto_acc.username, "demo");
    let cached_cat = db2.load_catalog(auto_acc.id).unwrap();
    assert_eq!(cached_cat.live_streams[0].name, "TRT 1 FHD");

    // 4. Test real MediaPlayer on Live TV (.ts), VOD (.mp4 with seek/resume), AND Silent (.mp4 fallback)!
    let mut player = MediaPlayer::new(0.5, true);

    // 4a. Live TV MPEG-TS playback
    let live_url = XtreamClient::live_stream_url(&auto_acc, 101, LiveFormat::Ts);
    player.play(PlayRequest {
        kind: ContentKind::Live,
        item_id: 101,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "TRT 1 FHD".to_string(),
        subtitle: "TR Ulusal".to_string(),
        poster_url: String::new(),
        url: live_url,
        fallback_url: None,
        container_ext: "ts".to_string(),
        start_secs: 0.0,
        known_duration_secs: 0.0,
        audio_track_index: 0,
        subtitle_track_index: None,
        resolution: ResolutionPreset::Native,
        hwaccel: HwAccelMode::None,
        user_agent: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
    });
    wait_for_video_frame(&player, Duration::from_secs(8)).await;
    let live_snap = player.snapshot();
    assert!(
        live_snap.latest_frame.is_some(),
        "Live TV must decode real NV12 frames"
    );
    let lf = live_snap.latest_frame.as_ref().unwrap();
    assert_eq!((lf.width, lf.height), (320, 180));
    assert_eq!(
        lf.data.len(),
        kovan_iptv::models::Nv12Frame::byte_len(320, 180)
    );
    assert!(
        !live_snap.video_info.is_empty(),
        "FFmpeg stderr must parse video info"
    );
    assert!(
        !live_snap.audio_tracks.is_empty(),
        "FFmpeg stderr must parse audio track"
    );

    // 4b. VOD MP4 playback starting at resume offset 1.5s
    let vod_url = XtreamClient::vod_stream_url(&auto_acc, 201, "mp4");
    player.play(PlayRequest {
        kind: ContentKind::Vod,
        item_id: 201,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "Test Filmi".to_string(),
        subtitle: "2025".to_string(),
        poster_url: String::new(),
        url: vod_url.clone(),
        fallback_url: None,
        container_ext: "mp4".to_string(),
        start_secs: 1.5,
        known_duration_secs: 4.0,
        audio_track_index: 0,
        subtitle_track_index: None,
        resolution: ResolutionPreset::Native,
        hwaccel: HwAccelMode::None,
        user_agent: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
    });
    wait_for_video_frame(&player, Duration::from_secs(8)).await;
    let vod_snap = player.snapshot();
    assert!(
        vod_snap.position_secs >= 1.4,
        "VOD resume position expected >= 1.4s, got {}",
        vod_snap.position_secs
    );

    // Persist playback position to SQLite and verify resume entry exists
    db2.upsert_watch_history(&WatchHistoryEntry {
        account_id: auto_acc.id,
        kind: ContentKind::Vod,
        item_id: 201,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "Test Filmi".to_string(),
        subtitle: "2025".to_string(),
        poster_url: String::new(),
        stream_url: vod_url,
        container_ext: "mp4".to_string(),
        position_secs: vod_snap.position_secs,
        duration_secs: 4.0,
        completed: false,
        watch_count: 1,
        last_watched_at: chrono::Utc::now().timestamp(),
    })
    .unwrap();
    let cont = db2.list_continue_watching(auto_acc.id, 5).unwrap();
    assert_eq!(cont.len(), 1);
    assert_eq!(cont[0].item_id, 201);

    // 4c. Silent MP4 (video-only stream -> must automatically fall back from rc=234 to video-only mode!)
    let silent_url = XtreamClient::vod_stream_url(&auto_acc, 202, "mp4");
    player.play(PlayRequest {
        kind: ContentKind::Vod,
        item_id: 202,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "Sessiz Belgesel".to_string(),
        subtitle: String::new(),
        poster_url: String::new(),
        url: silent_url,
        fallback_url: None,
        container_ext: "mp4".to_string(),
        start_secs: 0.0,
        known_duration_secs: 2.0,
        audio_track_index: 0,
        subtitle_track_index: None,
        resolution: ResolutionPreset::Native,
        hwaccel: HwAccelMode::None,
        user_agent: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
    });
    wait_for_video_frame(&player, Duration::from_secs(8)).await;
    let silent_snap = player.snapshot();
    assert!(
        silent_snap.latest_frame.is_some(),
        "Silent stream fallback must decode video frames cleanly!"
    );

    player.stop();
    assert_eq!(player.snapshot().status, PlaybackStatus::Idle);

    server_handle.abort();
    let _ = std::fs::remove_dir_all(&db_dir);
}

async fn wait_for_video_frame(player: &MediaPlayer, timeout: Duration) {
    let start = Instant::now();
    let initial_seq = player.snapshot().frame_seq;
    while start.elapsed() < timeout {
        let snap = player.snapshot();
        if snap.frame_seq != initial_seq && snap.latest_frame.is_some() {
            return;
        }
        if let PlaybackStatus::Error(e) = &snap.status {
            panic!("MediaPlayer failed unexpectedly: {e}");
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    let snap = player.snapshot();
    panic!(
        "Timed out waiting for decoded video frame! status={:?}, pos={}",
        snap.status, snap.position_secs
    );
}
