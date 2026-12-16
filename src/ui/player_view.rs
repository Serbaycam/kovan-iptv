use crate::models::{AspectMode, ContentKind, EpgEntry, LiveStream, ResolutionPreset};
use crate::player::{PlaybackStatus, PlayerSnapshot};
use crate::ui::gl_video::GlVideoRenderer;
use crate::ui::theme;
use crate::util::format_duration;
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub struct PlayerUiState {
    pub last_mouse_move: Instant,
    pub last_pointer_pos: Option<Pos2>,
    pub is_dragging_seek: bool,
    pub drag_seek_secs: f64,
    pub show_fullscreen_channels: bool,
    pub fullscreen_channel_filter: String,
    pub show_track_menu: bool,
}

impl Default for PlayerUiState {
    fn default() -> Self {
        Self {
            last_mouse_move: Instant::now(),
            last_pointer_pos: None,
            is_dragging_seek: false,
            drag_seek_secs: 0.0,
            show_fullscreen_channels: false,
            fullscreen_channel_filter: String::new(),
            show_track_menu: false,
        }
    }
}

pub enum PlayerAction {
    None,
    TogglePause,
    Stop,
    SeekTo(f64),
    SeekRelative(f64),
    SetVolume(f32),
    ToggleMute,
    ToggleFullscreen,
    ToggleMiniPlayer,
    ExpandFromMiniPlayer,
    CycleAspect,
    SelectAudioTrack(usize),
    SelectResolution(ResolutionPreset),
    Retry,
    OpenExternal,
    CopyUrl(String),
    PrevChannel,
    NextChannel,
    RecallChannel,
    PlayChannelId(i64),
    PlayNextEpisode,
}

#[allow(clippy::too_many_arguments)]
pub fn show_video_viewport(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ui_state: &mut PlayerUiState,
    gl_video: Option<&Arc<Mutex<GlVideoRenderer>>>,
    snap: &PlayerSnapshot,
    aspect: AspectMode,
    resolution: ResolutionPreset,
    is_fullscreen: bool,
    is_embedded_preview: bool,
    has_next_episode: bool,
    current_epg: Option<&EpgEntry>,
    live_channels: &[LiveStream],
    active_channel_id: Option<i64>,
) -> PlayerAction {
    let mut action = PlayerAction::None;

    let avail = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(avail, Sense::click());
    let painter = ui.painter_at(rect);

    // Pure cinema black canvas
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);

    // Detect mouse motion inside video area for auto-hiding OSD
    if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
        if rect.contains(pos) && ui_state.last_pointer_pos != Some(pos) {
            ui_state.last_mouse_move = Instant::now();
            ui_state.last_pointer_pos = Some(pos);
        }
    }

    if response.double_clicked() {
        action = PlayerAction::ToggleFullscreen;
    }

    // Paint decoded NV12 frame directly on GPU via OpenGL BT.709 shader (zero CPU conversion!)
    if let Some(frame) = &snap.latest_frame {
        let frame_size = Vec2::new(frame.width.max(1) as f32, frame.height.max(1) as f32);
        let video_rect = compute_aspect_rect(rect, frame_size, aspect);
        if let Some(renderer) = gl_video {
            let cb = GlVideoRenderer::create_paint_callback(
                Arc::clone(renderer),
                video_rect,
                Arc::clone(frame),
            );
            painter.add(egui::Shape::Callback(cb));
        } else {
            // Headless test fallback when no OpenGL context is attached
            painter.rect_filled(
                video_rect,
                CornerRadius::ZERO,
                Color32::from_rgb(12, 16, 24),
            );
        }
    } else if snap.status == PlaybackStatus::Idle {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "İzlemek için bir kanal, film veya bölüm seçin",
            egui::FontId::proportional(16.0),
            theme::TEXT_MUTED,
        );
    }

    // Center status overlays (Connecting / Buffering / Reconnecting / Error / Ended)
    match &snap.status {
        PlaybackStatus::Connecting | PlaybackStatus::Buffering => {
            let label = if snap.status == PlaybackStatus::Connecting {
                "Yayına bağlanılıyor..."
            } else {
                "Ara belleğe alınıyor..."
            };
            draw_center_status_box(ui, rect, label, theme::ACCENT_CYAN, true, None);
        }
        PlaybackStatus::Reconnecting { attempt, max } => {
            let label = format!("Bağlantı yenileniyor... ({attempt}/{max})");
            draw_center_status_box(ui, rect, &label, theme::ACCENT_AMBER, true, None);
        }
        PlaybackStatus::Error(err) => {
            if let Some(a) = draw_center_error_box(ui, rect, err) {
                action = a;
            }
        }
        PlaybackStatus::Ended => {
            let is_live_stream = snap
                .request
                .as_ref()
                .map(|r| r.kind == ContentKind::Live)
                .unwrap_or(false);
            if let Some(a) = draw_center_ended_box(ui, rect, has_next_episode, is_live_stream) {
                action = a;
            }
        }
        _ => {}
    }

    // Determine whether OSD controls should be visible
    let keep_osd_open = snap.status != PlaybackStatus::Playing
        || ui_state.is_dragging_seek
        || ui_state.show_track_menu
        || ui_state.show_fullscreen_channels
        || ui_state.last_mouse_move.elapsed().as_secs_f32() < 3.5;

    if let Some(req) = snap.request.as_ref().filter(|_| keep_osd_open) {
        let is_live = req.kind == ContentKind::Live;

        // Top gradient scrim
        let top_bar_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 54.0));
        painter.rect_filled(
            top_bar_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(8, 11, 18, 205),
        );

        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(top_bar_rect.shrink2(Vec2::new(12.0, 8.0))),
            |ui| {
                let compact = rect.width() < 640.0;
                ui.horizontal_centered(|ui| {
                    if !is_embedded_preview
                        && !is_fullscreen
                        && ui
                            .button(if compact { "←" } else { "← Listeye Dön" })
                            .on_hover_text("Listeye Dön (Esc)")
                            .clicked()
                    {
                        action = PlayerAction::ToggleMiniPlayer;
                    }
                    if is_live {
                        theme::badge(
                            ui,
                            "● CANLI",
                            Color32::from_rgb(153, 27, 27),
                            Color32::WHITE,
                        );
                    }
                    let right_controls_reserve = if compact { 210.0 } else { 360.0 };
                    let title_max_w = (ui.available_width() - right_controls_reserve).max(60.0);
                    ui.add_sized(
                        Vec2::new(title_max_w.min(280.0), 22.0),
                        egui::Label::new(
                            RichText::new(&req.title)
                                .strong()
                                .size(if compact { 13.5 } else { 15.0 })
                                .color(Color32::WHITE),
                        )
                        .truncate(),
                    );
                    if !compact && !req.subtitle.is_empty() && ui.available_width() > 380.0 {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("• {}", req.subtitle))
                                    .size(13.0)
                                    .color(theme::TEXT_SECONDARY),
                            )
                            .truncate(),
                        );
                    }
                    if !compact && !snap.video_info.is_empty() && ui.available_width() > 420.0 {
                        theme::badge(
                            ui,
                            &snap.video_info,
                            Color32::from_rgba_unmultiplied(30, 41, 59, 220),
                            theme::ACCENT_CYAN,
                        );
                    }
                    if !compact && !snap.decoder_info.is_empty() && ui.available_width() > 460.0 {
                        let is_gpu = snap.decoder_info.starts_with("GPU");
                        theme::badge(
                            ui,
                            &snap.decoder_info,
                            if is_gpu {
                                Color32::from_rgb(6, 78, 59)
                            } else {
                                Color32::from_rgb(51, 65, 85)
                            },
                            if is_gpu {
                                theme::ACCENT_GREEN
                            } else {
                                theme::TEXT_SECONDARY
                            },
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("✕").on_hover_text("Oynatmayı Durdur").clicked() {
                            action = PlayerAction::Stop;
                        }
                        if ui
                            .button(if is_fullscreen { "🗗" } else { "⛶" })
                            .on_hover_text("Tam Ekran (F)")
                            .clicked()
                        {
                            action = PlayerAction::ToggleFullscreen;
                        }
                        if !is_embedded_preview
                            && !is_fullscreen
                            && !compact
                            && ui
                                .button("🗕 Küçült")
                                .on_hover_text("Mini Oynatıcıya Al")
                                .clicked()
                        {
                            action = PlayerAction::ToggleMiniPlayer;
                        }
                        if ui
                            .button(if compact { "↗" } else { "↗ Harici" })
                            .on_hover_text("Harici Oynatıcıda Aç (MPV / VLC / FFplay)")
                            .clicked()
                        {
                            action = PlayerAction::OpenExternal;
                        }
                        if ui
                            .button(aspect.label_tr())
                            .on_hover_text("En-Boy Oranı Değiştir")
                            .clicked()
                        {
                            action = PlayerAction::CycleAspect;
                        }
                        if ui
                            .selectable_label(
                                ui_state.show_track_menu,
                                if compact { "⚙" } else { "⚙ Kalite / Ses" },
                            )
                            .on_hover_text("Görüntü Kalitesi ve Ses İzleri")
                            .clicked()
                        {
                            ui_state.show_track_menu = !ui_state.show_track_menu;
                        }
                        if is_fullscreen
                            && is_live
                            && ui
                                .selectable_label(
                                    ui_state.show_fullscreen_channels,
                                    "📺 Kanallar (C)",
                                )
                                .clicked()
                        {
                            ui_state.show_fullscreen_channels = !ui_state.show_fullscreen_channels;
                        }
                    });
                });
            },
        );

        // Track & Quality Popover inside video area
        if ui_state.show_track_menu {
            let pop_w = 270.0;
            let pop_h = 240.0;
            let pop_rect = Rect::from_min_size(
                Pos2::new(
                    (rect.max.x - pop_w - 14.0).max(rect.min.x + 10.0),
                    rect.min.y + 60.0,
                ),
                Vec2::new(pop_w, pop_h),
            );
            painter.rect_filled(
                pop_rect,
                CornerRadius::same(10),
                Color32::from_rgba_unmultiplied(15, 21, 33, 245),
            );
            painter.rect_stroke(
                pop_rect,
                CornerRadius::same(10),
                Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                egui::StrokeKind::Inside,
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(pop_rect.shrink(12.0)),
                |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(RichText::new("Görüntü Çözünürlüğü").strong().size(13.0));
                        ui.add_space(4.0);
                        for preset in [
                            ResolutionPreset::Native,
                            ResolutionPreset::Auto1080p,
                            ResolutionPreset::Hd720p,
                            ResolutionPreset::Sd480p,
                        ] {
                            if ui
                                .selectable_label(resolution == preset, preset.label_tr())
                                .clicked()
                            {
                                action = PlayerAction::SelectResolution(preset);
                                ui_state.show_track_menu = false;
                            }
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(RichText::new("Ses İzleri").strong().size(13.0));
                        if snap.audio_tracks.is_empty() {
                            ui.label(
                                RichText::new("Varsayılan ses akışı")
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        } else {
                            for tr in &snap.audio_tracks {
                                if ui
                                    .selectable_label(
                                        snap.active_audio_track == tr.index,
                                        &tr.label,
                                    )
                                    .clicked()
                                {
                                    action = PlayerAction::SelectAudioTrack(tr.index);
                                    ui_state.show_track_menu = false;
                                }
                            }
                        }

                        ui.add_space(10.0);
                        if ui.button("📋 Yayın Linkini Kopyala").clicked() {
                            action = PlayerAction::CopyUrl(req.url.clone());
                            ui_state.show_track_menu = false;
                        }
                    });
                },
            );
        }

        // Bottom control bar scrim
        let bot_h = if is_live { 76.0 } else { 88.0 };
        let bot_rect = Rect::from_min_size(
            Pos2::new(rect.min.x, rect.max.y - bot_h),
            Vec2::new(rect.width(), bot_h),
        );
        painter.rect_filled(
            bot_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(8, 11, 18, 215),
        );

        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(bot_rect.shrink2(Vec2::new(14.0, 8.0))),
            |ui| {
                ui.vertical(|ui| {
                    if !is_live {
                        // VOD / Series interactive seek scrubber
                        let dur = snap.duration_secs.max(1.0);
                        let mut pos = if ui_state.is_dragging_seek {
                            ui_state.drag_seek_secs
                        } else {
                            snap.position_secs.clamp(0.0, dur)
                        };

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format_duration(pos))
                                    .size(12.0)
                                    .color(theme::TEXT_PRIMARY),
                            );
                            let slider_w = (ui.available_width() - 72.0).max(80.0);
                            ui.spacing_mut().slider_width = slider_w;
                            let slider_resp = ui.add(
                                egui::Slider::new(&mut pos, 0.0..=dur)
                                    .show_value(false)
                                    .trailing_fill(true),
                            );
                            if slider_resp.drag_started() || slider_resp.dragged() {
                                ui_state.is_dragging_seek = true;
                                ui_state.drag_seek_secs = pos;
                            }
                            if slider_resp.drag_stopped() {
                                ui_state.is_dragging_seek = false;
                                action = PlayerAction::SeekTo(pos);
                            } else if slider_resp.clicked() {
                                action = PlayerAction::SeekTo(pos);
                            }
                            ui.label(
                                RichText::new(format_duration(snap.duration_secs))
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        });
                    } else if let Some(epg) = current_epg {
                        let now_ts = chrono::Utc::now().timestamp();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Şu an: {}", epg.title))
                                    .size(12.5)
                                    .color(theme::ACCENT_CYAN),
                            );
                            if let Some(p) = epg.progress(now_ts) {
                                theme::paint_progress_bar(ui, 120.0, 6.0, p, theme::ACCENT_CYAN);
                            }
                        });
                    }

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let play_label = match snap.status {
                            PlaybackStatus::Ended => "🔄 Tekrar Oynat",
                            PlaybackStatus::Paused => "▶ Oynat",
                            _ => "⏸ Duraklat",
                        };
                        if ui.button(play_label).clicked() {
                            action = if snap.status == PlaybackStatus::Ended {
                                if is_live {
                                    PlayerAction::Retry
                                } else {
                                    PlayerAction::SeekTo(0.0)
                                }
                            } else {
                                PlayerAction::TogglePause
                            };
                        }

                        if !is_live {
                            if ui.button("⏪ -10s").clicked() {
                                action = PlayerAction::SeekRelative(-10.0);
                            }
                            if ui.button("+10s ⏩").clicked() {
                                action = PlayerAction::SeekRelative(10.0);
                            }
                            if has_next_episode
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Sonraki Bölüm ⏭")
                                                .color(theme::BG_ROOT)
                                                .strong(),
                                        )
                                        .fill(theme::ACCENT_CYAN),
                                    )
                                    .clicked()
                            {
                                action = PlayerAction::PlayNextEpisode;
                            }
                        } else {
                            if ui
                                .button("⏮ Önceki")
                                .on_hover_text("Önceki Kanal (PageDown)")
                                .clicked()
                            {
                                action = PlayerAction::PrevChannel;
                            }
                            if ui
                                .button("Sonraki ⏭")
                                .on_hover_text("Sonraki Kanal (PageUp)")
                                .clicked()
                            {
                                action = PlayerAction::NextChannel;
                            }
                            if ui
                                .button("↩ Son Kanal")
                                .on_hover_text("Önceki İzlenen Kanala Dön (Backspace)")
                                .clicked()
                            {
                                action = PlayerAction::RecallChannel;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut vol_pct = (snap.volume * 100.0).round();
                            ui.label(
                                RichText::new(format!("{}%", vol_pct as i32))
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                            ui.spacing_mut().slider_width = 96.0;
                            if ui
                                .add(
                                    egui::Slider::new(&mut vol_pct, 0.0..=150.0)
                                        .show_value(false)
                                        .trailing_fill(true),
                                )
                                .changed()
                            {
                                action = PlayerAction::SetVolume(vol_pct / 100.0);
                            }
                            let mute_icon = if snap.muted || snap.volume <= 0.01 {
                                "🔇"
                            } else if snap.volume < 0.5 {
                                "🔉"
                            } else {
                                "🔊"
                            };
                            if ui
                                .button(mute_icon)
                                .on_hover_text("Sesi Kapat/Aç (M)")
                                .clicked()
                            {
                                action = PlayerAction::ToggleMute;
                            }
                        });
                    });
                });
            },
        );
    }

    // Fullscreen overlay quick-channel-switcher drawer
    if is_fullscreen && ui_state.show_fullscreen_channels && !live_channels.is_empty() {
        let drawer_w = 320.0_f32.min(rect.width() * 0.35);
        let drawer_rect = Rect::from_min_size(
            Pos2::new(rect.min.x, rect.min.y + 54.0),
            Vec2::new(drawer_w, (rect.height() - 134.0).max(120.0)),
        );
        painter.rect_filled(
            drawer_rect,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(11, 15, 24, 235),
        );
        ui.allocate_new_ui(
            egui::UiBuilder::new().max_rect(drawer_rect.shrink(10.0)),
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Hızlı Kanal Değiştir").strong().size(14.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("✕").clicked() {
                            ui_state.show_fullscreen_channels = false;
                        }
                    });
                });
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.fullscreen_channel_filter)
                        .hint_text("Kanal ara...")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                let q = crate::util::normalize_search_text(&ui_state.fullscreen_channel_filter);
                let filtered: Vec<&LiveStream> = live_channels
                    .iter()
                    .filter(|c| q.is_empty() || c.search_key.contains(&q))
                    .collect();

                egui::ScrollArea::vertical().show_rows(
                    ui,
                    30.0,
                    filtered.len(),
                    |ui, row_range| {
                        for idx in row_range {
                            let ch = filtered[idx];
                            let selected = active_channel_id == Some(ch.stream_id);
                            if ui
                                .selectable_label(selected, format!("{}. {}", ch.num, ch.name))
                                .clicked()
                            {
                                action = PlayerAction::PlayChannelId(ch.stream_id);
                            }
                        }
                    },
                );
            },
        );
    }

    action
}

/// Floating bottom-right Mini-Player (Picture-in-Picture inside the app while browsing).
pub fn show_mini_player(
    ctx: &egui::Context,
    gl_video: Option<&Arc<Mutex<GlVideoRenderer>>>,
    snap: &PlayerSnapshot,
) -> PlayerAction {
    let mut action = PlayerAction::None;
    let Some(req) = &snap.request else {
        return action;
    };

    let screen = ctx.screen_rect();
    let w = (screen.width() - 48.0).clamp(220.0, 340.0);
    let h = 230.0;
    let outer_w = w + 15.0; // inner_margin(6)*2 + stroke(1.5)*2
    let outer_h = h + 15.0;
    let pos = Pos2::new(
        (screen.max.x - outer_w - 16.0).max(8.0),
        (screen.max.y - outer_h - 16.0).max(8.0),
    );

    egui::Area::new(egui::Id::new("kovan_mini_player"))
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::BG_SIDEBAR)
                .stroke(Stroke::new(1.5_f32, theme::ACCENT_CYAN))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.vertical(|ui| {
                        // Mini video surface
                        let (vrect, vresp) =
                            ui.allocate_exact_size(Vec2::new(w, 178.0), Sense::click());
                        let painter = ui.painter_at(vrect);
                        painter.rect_filled(vrect, CornerRadius::same(8), Color32::BLACK);
                        if let Some(frame) = &snap.latest_frame {
                            let fsize =
                                Vec2::new(frame.width.max(1) as f32, frame.height.max(1) as f32);
                            let dest = compute_aspect_rect(vrect, fsize, AspectMode::Fit);
                            if let Some(renderer) = gl_video {
                                let cb = GlVideoRenderer::create_paint_callback(
                                    Arc::clone(renderer),
                                    dest,
                                    Arc::clone(frame),
                                );
                                painter.add(egui::Shape::Callback(cb));
                            }
                        }
                        if vresp.clicked() {
                            action = PlayerAction::ExpandFromMiniPlayer;
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(truncate_str(&req.title, 26))
                                    .strong()
                                    .size(12.5),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("✕").on_hover_text("Kapat").clicked() {
                                        action = PlayerAction::Stop;
                                    }
                                    if ui.small_button("⛶").on_hover_text("Büyüt").clicked() {
                                        action = PlayerAction::ExpandFromMiniPlayer;
                                    }
                                    let p_icon = if snap.status == PlaybackStatus::Paused {
                                        "▶"
                                    } else {
                                        "⏸"
                                    };
                                    if ui.small_button(p_icon).clicked() {
                                        action = PlayerAction::TogglePause;
                                    }
                                    let m_icon = if snap.muted { "🔇" } else { "🔊" };
                                    if ui.small_button(m_icon).clicked() {
                                        action = PlayerAction::ToggleMute;
                                    }
                                },
                            );
                        });
                    });
                });
        });

    action
}

fn compute_aspect_rect(bounds: Rect, tex_size: Vec2, mode: AspectMode) -> Rect {
    let target_aspect = match mode {
        AspectMode::Force16x9 => 16.0 / 9.0,
        _ => (tex_size.x / tex_size.y).max(0.1),
    };
    let bounds_aspect = bounds.width() / bounds.height().max(1.0);

    let size = match mode {
        AspectMode::Fill => {
            if bounds_aspect > target_aspect {
                Vec2::new(bounds.width(), bounds.width() / target_aspect)
            } else {
                Vec2::new(bounds.height() * target_aspect, bounds.height())
            }
        }
        AspectMode::Fit | AspectMode::Force16x9 => {
            if bounds_aspect > target_aspect {
                Vec2::new(bounds.height() * target_aspect, bounds.height())
            } else {
                Vec2::new(bounds.width(), bounds.width() / target_aspect)
            }
        }
    };

    Rect::from_center_size(bounds.center(), size)
}

fn draw_center_status_box(
    ui: &mut egui::Ui,
    video_rect: Rect,
    title: &str,
    accent: Color32,
    spinner: bool,
    sub: Option<&str>,
) {
    let box_w = (video_rect.width() - 20.0).clamp(160.0, 320.0);
    let box_rect = Rect::from_center_size(video_rect.center(), Vec2::new(box_w, 86.0));
    let painter = ui.painter_at(video_rect);
    painter.rect_filled(
        box_rect,
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(12, 16, 26, 230),
    );
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, accent),
        egui::StrokeKind::Inside,
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(box_rect.shrink(12.0)),
        |ui| {
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    if spinner {
                        ui.spinner();
                    }
                    ui.label(RichText::new(title).strong().size(14.5).color(accent));
                });
                if let Some(s) = sub {
                    ui.add_space(4.0);
                    ui.label(RichText::new(s).size(12.0).color(theme::TEXT_SECONDARY));
                }
            });
        },
    );
}

fn draw_center_ended_box(
    ui: &mut egui::Ui,
    video_rect: Rect,
    has_next_episode: bool,
    is_live: bool,
) -> Option<PlayerAction> {
    let mut act = None;
    let box_w = (video_rect.width() - 20.0).clamp(180.0, 360.0);
    let box_rect = Rect::from_center_size(video_rect.center(), Vec2::new(box_w, 128.0));
    let painter = ui.painter_at(video_rect);
    painter.rect_filled(
        box_rect,
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(12, 22, 28, 240),
    );
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(12),
        Stroke::new(1.2_f32, theme::ACCENT_GREEN),
        egui::StrokeKind::Inside,
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(box_rect.shrink(14.0)),
        |ui| {
            ui.vertical_centered(|ui| {
                let heading = if has_next_episode {
                    "✓ Bölüm Tamamlandı"
                } else {
                    "✓ Oynatma Tamamlandı"
                };
                ui.label(
                    RichText::new(heading)
                        .strong()
                        .size(15.5)
                        .color(theme::ACCENT_GREEN),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button("🔄 Baştan Oynat").clicked() {
                        act = Some(if is_live {
                            PlayerAction::Retry
                        } else {
                            PlayerAction::SeekTo(0.0)
                        });
                    }
                    if has_next_episode
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("⏭ Sonraki Bölüme Geç")
                                        .strong()
                                        .color(theme::BG_ROOT),
                                )
                                .fill(theme::ACCENT_CYAN),
                            )
                            .clicked()
                    {
                        act = Some(PlayerAction::PlayNextEpisode);
                    }
                });
            });
        },
    );
    act
}

fn draw_center_error_box(ui: &mut egui::Ui, video_rect: Rect, err: &str) -> Option<PlayerAction> {
    let mut act = None;
    let box_w = (video_rect.width() - 20.0).clamp(180.0, 420.0);
    let box_rect = Rect::from_center_size(video_rect.center(), Vec2::new(box_w, 145.0));
    let painter = ui.painter_at(video_rect);
    painter.rect_filled(
        box_rect,
        CornerRadius::same(12),
        Color32::from_rgba_unmultiplied(35, 14, 18, 240),
    );
    painter.rect_stroke(
        box_rect,
        CornerRadius::same(12),
        Stroke::new(1.2_f32, theme::ACCENT_RED),
        egui::StrokeKind::Inside,
    );
    ui.allocate_new_ui(
        egui::UiBuilder::new().max_rect(box_rect.shrink(14.0)),
        |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("⚠ Yayın Başlatılamadı")
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(254, 202, 202)),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(truncate_str(err, 110))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("🔄 Tekrar Dene").clicked() {
                        act = Some(PlayerAction::Retry);
                    }
                    if ui.button("↗ Harici Oynatıcıda Aç").clicked() {
                        act = Some(PlayerAction::OpenExternal);
                    }
                });
            });
        },
    );
    act
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
