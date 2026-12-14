use kovan_iptv::models::{
    Account, AspectMode, ContentKind, EpgEntry, HwAccelMode, LiveStream, Nv12Frame,
    ResolutionPreset,
};
use kovan_iptv::player::{MediaTrack, PlayRequest, PlaybackStatus, PlayerSnapshot};
use kovan_iptv::ui::login::{show_login_screen, LoginFormState};
use kovan_iptv::ui::player_view::{show_mini_player, show_video_viewport, PlayerUiState};
use kovan_iptv::ui::theme;
use std::sync::Arc;

fn raw_input_1280x720() -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    }
}

#[test]
fn headless_egui_renders_login_player_and_mini_player_without_panics() {
    let ctx = egui::Context::default();
    let _loaded_noto = theme::configure_fonts_and_theme(&ctx);

    // 1. Login screen with saved accounts and M3U helper expanded
    let mut form = LoginFormState::new();
    form.show_m3u_helper = true;
    form.server_url = "http://demo.local:8080".to_string();
    let saved = vec![Account::new_draft(
        "Ev IPTV".to_string(),
        "http://demo.local:8080".to_string(),
        "serbay".to_string(),
        "secret".to_string(),
    )];

    for _ in 0..2 {
        let out = ctx.run(raw_input_1280x720(), |ctx| {
            let _ = show_login_screen(ctx, &mut form, &saved, true);
        });
        assert!(!out.shapes.is_empty(), "Login screen must emit shapes");
    }

    // 2. Video viewport across Playing (with synthetic RGBA frame, EPG, track menu, fullscreen drawer),
    // Ended (with Next Episode), Error, and Mini-Player PiP
    let mut player_ui = PlayerUiState {
        show_track_menu: true,
        show_fullscreen_channels: true,
        ..Default::default()
    };

    let w = 64u32;
    let h = 36u32;
    let frame_img = Arc::new(Nv12Frame {
        width: w,
        height: h,
        seq: 1,
        pts: 0.0,
        data: vec![128u8; Nv12Frame::byte_len(w, h)],
    });
    let req = PlayRequest {
        kind: ContentKind::Live,
        item_id: 101,
        parent_series_id: None,
        season_num: None,
        episode_num: None,
        title: "TRT 1 FHD".to_string(),
        subtitle: "Ulusal".to_string(),
        poster_url: String::new(),
        url: "http://demo.local:8080/live/u/p/101.ts".to_string(),
        fallback_url: None,
        container_ext: "ts".to_string(),
        start_secs: 0.0,
        known_duration_secs: 0.0,
        audio_track_index: 0,
        subtitle_track_index: None,
        resolution: ResolutionPreset::Hd720p,
        hwaccel: HwAccelMode::Auto,
        user_agent: "VLC/3.0.20 LibVLC/3.0.20".to_string(),
    };
    let epg = EpgEntry {
        id: "1".to_string(),
        epg_id: "1".to_string(),
        title: "Ana Haber Bülteni".to_string(),
        description: "Günün özeti".to_string(),
        lang: "tr".to_string(),
        start_ts: chrono::Utc::now().timestamp() - 600,
        stop_ts: chrono::Utc::now().timestamp() + 1800,
        has_archive: true,
    };
    let live_list = vec![LiveStream {
        account_id: 1,
        stream_id: 101,
        num: 1,
        name: "TRT 1 FHD".to_string(),
        search_key: "trt 1 fhd".to_string(),
        category_id: "1".to_string(),
        stream_icon: String::new(),
        epg_channel_id: String::new(),
        added: 0,
        tv_archive: true,
        tv_archive_duration: 3,
        quality_badge: Some("FHD".to_string()),
        is_adult: false,
    }];

    for status in [
        PlaybackStatus::Playing,
        PlaybackStatus::Ended,
        PlaybackStatus::Error("Sunucu zaman aşımı".to_string()),
    ] {
        let snap = PlayerSnapshot {
            status,
            request: Some(req.clone()),
            position_secs: 42.0,
            duration_secs: 1800.0,
            video_info: "2560x1440 • H264 • 50 FPS".to_string(),
            decoder_info: "GPU • NVDEC".to_string(),
            stream_fps: 50.0,
            audio_tracks: vec![MediaTrack {
                index: 0,
                stream_spec: "Stream #0:1(tur)".to_string(),
                lang: "tur".to_string(),
                label: "Ses 1 — TUR (AAC)".to_string(),
                codec: "AAC".to_string(),
            }],
            subtitle_tracks: vec![],
            active_audio_track: 0,
            active_subtitle_track: None,
            volume: 0.85,
            muted: false,
            frame_seq: 1,
            latest_frame: Some(Arc::clone(&frame_img)),
            audio_available: true,
        };

        let out = ctx.run(raw_input_1280x720(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let _ = show_video_viewport(
                    ui,
                    ctx,
                    &mut player_ui,
                    None,
                    &snap,
                    AspectMode::Fit,
                    ResolutionPreset::Native,
                    true,
                    false,
                    true,
                    Some(&epg),
                    &live_list,
                    Some(101),
                );
            });
            let _ = show_mini_player(ctx, None, &snap);
        });
        assert!(!out.shapes.is_empty(), "Player viewport must emit shapes");
    }
}
