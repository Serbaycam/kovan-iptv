use crate::image_cache::{ImageCache, ImageKind};
use crate::models::WatchHistoryEntry;
use crate::ui::theme;
use egui::{Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

pub const POSTER_CARD_TARGET_W: f32 = 168.0;
pub const HOME_POSTER_CARD_TARGET_W: f32 = 160.0;
pub const CONTINUE_CARD_TARGET_W: f32 = 252.0;
pub const CONTINUE_CARD_H: f32 = 100.0;
pub const COMPACT_CHANNEL_CARD_TARGET_W: f32 = 196.0;
pub const COMPACT_CHANNEL_CARD_H: f32 = 64.0;
pub const CARD_GRID_GAP: f32 = 12.0;
pub const SCROLLBAR_SAFE_GUTTER: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardGridMetrics {
    pub cols: usize,
    pub card_outer_w: f32,
    pub card_outer_h: f32,
    pub gap_x: f32,
    pub gap_y: f32,
}

impl CardGridMetrics {
    #[inline]
    pub fn total_row_width(&self) -> f32 {
        (self.cols as f32) * self.card_outer_w + (self.cols.saturating_sub(1) as f32) * self.gap_x
    }
}

/// Deterministic outer height for a poster card of outer width `card_outer_w`.
#[inline]
pub fn poster_card_height(card_outer_w: f32) -> f32 {
    let inner_w = (card_outer_w - 12.0).max(24.0);
    let poster_h = (inner_w * 1.38).round();
    6.0 + poster_h + 48.0
}

/// Computes exact-fit grid metrics so rendered cards NEVER overflow or get clipped mid-card.
///
/// The moment `usable_width` drops below `N * target_card_outer_w + (N - 1) * gap_x + 0.5`,
/// `cols` steps down immediately to `N - 1` (cutting cleanly at the card start boundary).
pub fn compute_card_grid_metrics(
    usable_width: f32,
    target_card_outer_w: f32,
    gap_x: f32,
    gap_y: f32,
    height_for_width: impl Fn(f32) -> f32,
) -> CardGridMetrics {
    let safe_w = (usable_width - 0.5).max(1.0);
    let (cols, card_outer_w) = if safe_w < target_card_outer_w {
        (1usize, safe_w)
    } else {
        let count = (((safe_w + gap_x) / (target_card_outer_w + gap_x)).floor() as usize).max(1);
        (count, target_card_outer_w)
    };
    let card_outer_h = height_for_width(card_outer_w);
    CardGridMetrics {
        cols,
        card_outer_w,
        card_outer_h,
        gap_x,
        gap_y,
    }
}

pub struct PosterCardData<'a> {
    pub title: &'a str,
    pub poster_url: &'a str,
    pub quality: Option<&'a str>,
    pub rating: &'a str,
    pub year: Option<&'a str>,
}

/// Renders a fixed-rect poster card with `StrokeKind::Inside` and a clipped painter.
/// Returns `true` if clicked.
pub fn draw_poster_card_at(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    image_cache: &mut ImageCache,
    id: egui::Id,
    card_rect: Rect,
    data: &PosterCardData<'_>,
    debug_sink: Option<&mut Vec<(Rect, Rect)>>,
) -> bool {
    if let Some(sink) = debug_sink {
        sink.push((card_rect, ui.clip_rect()));
    }

    let mut resp = ui.interact(card_rect, id, Sense::click());
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let painter = ui.painter_at(card_rect);
    let bg = if resp.hovered() {
        theme::BG_HOVER
    } else {
        theme::BG_SURFACE
    };
    let border = if resp.hovered() {
        Stroke::new(1.2_f32, theme::ACCENT_CYAN)
    } else {
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
    };

    painter.rect_filled(card_rect, CornerRadius::same(10), bg);
    painter.rect_stroke(
        card_rect,
        CornerRadius::same(10),
        border,
        StrokeKind::Inside,
    );

    let pad = 6.0;
    let inner_w = (card_rect.width() - pad * 2.0).max(1.0);
    let poster_h = ((inner_w * 1.38).round()).min((card_rect.height() - 54.0).max(1.0));
    let poster_rect = Rect::from_min_size(
        card_rect.min + Vec2::splat(pad),
        Vec2::new(inner_w, poster_h),
    );

    if let Some(tid) = image_cache.get_or_request(ctx, data.poster_url, ImageKind::Poster) {
        painter.image(
            tid,
            poster_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        theme::paint_monogram_at(&painter, poster_rect, data.title, 8.0);
    }

    // Top-left rating badge (dynamically sized)
    if !data.rating.is_empty() && data.rating != "0" && data.rating != "0.0" {
        let label = format!("★ {}", data.rating);
        let font = FontId::proportional(11.0);
        let text_w = painter
            .layout_no_wrap(label.clone(), font.clone(), theme::ACCENT_AMBER)
            .size()
            .x;
        let badge_w = (text_w + 12.0).min((poster_rect.width() - 12.0).max(20.0));
        let badge_rect = Rect::from_min_size(
            poster_rect.min + Vec2::new(6.0, 6.0),
            Vec2::new(badge_w, 20.0),
        );
        painter.rect_filled(
            badge_rect,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(15, 23, 42, 220),
        );
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            theme::ACCENT_AMBER,
        );
    }

    // Top-right quality badge (dynamically sized)
    if let Some(q) = data.quality {
        let (q_bg, q_fg) = theme::quality_badge_color(q);
        let font = FontId::proportional(10.5);
        let text_w = painter
            .layout_no_wrap(q.to_string(), font.clone(), q_fg)
            .size()
            .x;
        let badge_w = (text_w + 12.0).min((poster_rect.width() * 0.48).max(24.0));
        let badge_rect = Rect::from_min_size(
            Pos2::new(poster_rect.max.x - badge_w - 6.0, poster_rect.min.y + 6.0),
            Vec2::new(badge_w, 20.0),
        );
        painter.rect_filled(badge_rect, CornerRadius::same(5), q_bg);
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            q,
            font,
            q_fg,
        );
    }

    // Title (single-line truncated with tooltip when elided)
    let (title_galley, truncated) = theme::layout_single_line_truncated(
        &painter,
        data.title,
        FontId::proportional(12.5),
        theme::TEXT_PRIMARY,
        inner_w,
    );
    let title_pos = Pos2::new(card_rect.min.x + pad, poster_rect.max.y + 6.0);
    painter.galley(title_pos, title_galley, theme::TEXT_PRIMARY);

    // Optional year / secondary line
    if let Some(yr) = data.year {
        if !yr.is_empty() {
            let (yr_galley, _) = theme::layout_single_line_truncated(
                &painter,
                yr,
                FontId::proportional(11.0),
                theme::TEXT_MUTED,
                inner_w,
            );
            let yr_pos = Pos2::new(card_rect.min.x + pad, poster_rect.max.y + 26.0);
            painter.galley(yr_pos, yr_galley, theme::TEXT_MUTED);
        }
    }

    if truncated {
        resp = resp.on_hover_text(data.title);
    }

    resp.clicked()
}

/// Renders a fixed-rect Continue Watching card with exact bounds and progress bar.
pub fn draw_continue_card_at(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    image_cache: &mut ImageCache,
    id: egui::Id,
    card_rect: Rect,
    entry: &WatchHistoryEntry,
    debug_sink: Option<&mut Vec<(Rect, Rect)>>,
) -> bool {
    if let Some(sink) = debug_sink {
        sink.push((card_rect, ui.clip_rect()));
    }

    let mut resp = ui.interact(card_rect, id, Sense::click());
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let painter = ui.painter_at(card_rect);
    let bg = if resp.hovered() {
        theme::BG_HOVER
    } else {
        theme::BG_SURFACE
    };
    let border = if resp.hovered() {
        Stroke::new(1.2_f32, theme::ACCENT_CYAN)
    } else {
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
    };
    painter.rect_filled(card_rect, CornerRadius::same(10), bg);
    painter.rect_stroke(
        card_rect,
        CornerRadius::same(10),
        border,
        StrokeKind::Inside,
    );

    let pad = 10.0;
    let thumb_w = 56.0_f32.min((card_rect.width() * 0.28).max(32.0));
    let thumb_h = (card_rect.height() - pad * 2.0).max(20.0);
    let thumb_rect = Rect::from_min_size(
        card_rect.min + Vec2::splat(pad),
        Vec2::new(thumb_w, thumb_h),
    );
    if let Some(tid) = image_cache.get_or_request(ctx, &entry.poster_url, ImageKind::Poster) {
        painter.image(
            tid,
            thumb_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        theme::paint_monogram_at(&painter, thumb_rect, &entry.title, 6.0);
    }

    let text_x = thumb_rect.max.x + 10.0;
    let text_w = (card_rect.max.x - pad - text_x).max(24.0);

    let (title_galley, truncated) = theme::layout_single_line_truncated(
        &painter,
        &entry.title,
        FontId::proportional(13.0),
        theme::TEXT_PRIMARY,
        text_w,
    );
    painter.galley(
        Pos2::new(text_x, card_rect.min.y + pad),
        title_galley,
        theme::TEXT_PRIMARY,
    );

    if !entry.subtitle.is_empty() {
        let (sub_galley, _) = theme::layout_single_line_truncated(
            &painter,
            &entry.subtitle,
            FontId::proportional(11.5),
            theme::TEXT_SECONDARY,
            text_w,
        );
        painter.galley(
            Pos2::new(text_x, card_rect.min.y + pad + 20.0),
            sub_galley,
            theme::TEXT_SECONDARY,
        );
    }

    let bar_y = card_rect.max.y - pad - 26.0;
    let bar_rect = Rect::from_min_size(Pos2::new(text_x, bar_y), Vec2::new(text_w, 6.0));
    theme::paint_progress_bar_at(
        &painter,
        bar_rect,
        entry.progress_ratio(),
        theme::ACCENT_CYAN,
    );

    let pct = (entry.progress_ratio() * 100.0).round() as u32;
    let status_text = format!("%{pct} • {} dk kaldı", entry.remaining_mins());
    let (status_galley, _) = theme::layout_single_line_truncated(
        &painter,
        &status_text,
        FontId::proportional(11.0),
        theme::ACCENT_CYAN,
        text_w,
    );
    painter.galley(
        Pos2::new(text_x, bar_rect.max.y + 5.0),
        status_galley,
        theme::ACCENT_CYAN,
    );

    if truncated {
        resp = resp.on_hover_text(&entry.title);
    }

    resp.clicked()
}

/// Renders a fixed-rect compact recently-watched Live TV channel card.
pub fn draw_compact_channel_card_at(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    image_cache: &mut ImageCache,
    id: egui::Id,
    card_rect: Rect,
    entry: &WatchHistoryEntry,
    debug_sink: Option<&mut Vec<(Rect, Rect)>>,
) -> bool {
    if let Some(sink) = debug_sink {
        sink.push((card_rect, ui.clip_rect()));
    }

    let mut resp = ui.interact(card_rect, id, Sense::click());
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let painter = ui.painter_at(card_rect);
    let bg = if resp.hovered() {
        theme::BG_HOVER
    } else {
        theme::BG_SURFACE
    };
    let border = if resp.hovered() {
        Stroke::new(1.2_f32, theme::ACCENT_CYAN)
    } else {
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
    };
    painter.rect_filled(card_rect, CornerRadius::same(10), bg);
    painter.rect_stroke(
        card_rect,
        CornerRadius::same(10),
        border,
        StrokeKind::Inside,
    );

    let pad = 10.0;
    let logo_sz = (card_rect.height() - pad * 2.0).clamp(24.0, 42.0);
    let logo_rect = Rect::from_min_size(
        Pos2::new(card_rect.min.x + pad, card_rect.center().y - logo_sz * 0.5),
        Vec2::splat(logo_sz),
    );

    if let Some(tid) = image_cache.get_or_request(ctx, &entry.poster_url, ImageKind::Logo) {
        painter.image(
            tid,
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        theme::paint_monogram_at(&painter, logo_rect, &entry.title, 8.0);
    }

    let text_x = logo_rect.max.x + 10.0;
    let text_w = (card_rect.max.x - pad - text_x).max(20.0);

    let (title_galley, truncated) = theme::layout_single_line_truncated(
        &painter,
        &entry.title,
        FontId::proportional(13.0),
        theme::TEXT_PRIMARY,
        text_w,
    );
    painter.galley(
        Pos2::new(text_x, card_rect.min.y + 12.0),
        title_galley,
        theme::TEXT_PRIMARY,
    );

    let (sub_galley, _) = theme::layout_single_line_truncated(
        &painter,
        "● Canlı İzle",
        FontId::proportional(11.0),
        theme::ACCENT_GREEN,
        text_w,
    );
    painter.galley(
        Pos2::new(text_x, card_rect.min.y + 34.0),
        sub_galley,
        theme::ACCENT_GREEN,
    );

    if truncated {
        resp = resp.on_hover_text(&entry.title);
    }

    resp.clicked()
}

/// Virtualized vertical card grid using `ScrollArea::show_viewport` so `cols` is computed
/// from the exact post-scrollbar width and only visible rows are painted (O(visible) for 80k+ items).
#[allow(clippy::too_many_arguments)]
pub fn show_virtual_card_grid<F>(
    ui: &mut egui::Ui,
    id_salt: &str,
    total_items: usize,
    target_card_w: f32,
    gap_x: f32,
    gap_y: f32,
    height_fn: impl Fn(f32) -> f32,
    mut render_item: F,
) where
    F: FnMut(&mut egui::Ui, usize, Rect),
{
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            if total_items == 0 {
                ui.add_space(16.0);
                ui.label(
                    RichText::new("Aramanızla veya seçili filtreyle eşleşen içerik bulunamadı.")
                        .color(theme::TEXT_SECONDARY),
                );
                return;
            }

            let avail_w = ui.max_rect().width().max(1.0);
            let usable_w = (avail_w - SCROLLBAR_SAFE_GUTTER).max(1.0);
            let metrics =
                compute_card_grid_metrics(usable_w, target_card_w, gap_x, gap_y, height_fn);
            let total_rows = total_items.div_ceil(metrics.cols);
            let row_pitch = metrics.card_outer_h + metrics.gap_y;
            let total_h = (total_rows as f32 * row_pitch - metrics.gap_y).max(0.0);

            ui.set_width(avail_w);
            ui.set_height(total_h);

            let first_row =
                ((viewport.min.y / row_pitch).floor().max(0.0) as usize).min(total_rows);
            let last_row =
                (((viewport.max.y / row_pitch).ceil().max(0.0) as usize) + 1).min(total_rows);
            let origin = ui.max_rect().min;

            for r in first_row..last_row {
                let y = origin.y + (r as f32) * row_pitch;
                for c in 0..metrics.cols {
                    let idx = r * metrics.cols + c;
                    if idx >= total_items {
                        break;
                    }
                    let x = origin.x + (c as f32) * (metrics.card_outer_w + metrics.gap_x);
                    let card_rect = Rect::from_min_size(
                        Pos2::new(x, y),
                        Vec2::new(metrics.card_outer_w, metrics.card_outer_h),
                    );
                    render_item(ui, idx, card_rect);
                }
            }
        });
}

/// Non-scrolling exact-fit multi-row card grid block (for Home dashboard & Home Global Search).
/// Fits whole cards per row inside `ui.available_width()` with zero horizontal clipping.
#[allow(clippy::too_many_arguments)]
pub fn show_static_card_grid<F>(
    ui: &mut egui::Ui,
    total_items: usize,
    max_rows: Option<usize>,
    target_card_w: f32,
    gap_x: f32,
    gap_y: f32,
    height_fn: impl Fn(f32) -> f32,
    mut render_item: F,
) where
    F: FnMut(&mut egui::Ui, usize, Rect),
{
    if total_items == 0 {
        return;
    }

    let avail_w = ui.available_width().max(1.0);
    let usable_w = (avail_w - SCROLLBAR_SAFE_GUTTER).max(1.0);
    let metrics = compute_card_grid_metrics(usable_w, target_card_w, gap_x, gap_y, height_fn);
    let shown_items = match max_rows {
        Some(mr) => total_items.min(mr.saturating_mul(metrics.cols)),
        None => total_items,
    };
    if shown_items == 0 {
        return;
    }

    let rows = shown_items.div_ceil(metrics.cols);
    let row_pitch = metrics.card_outer_h + metrics.gap_y;
    let total_h = (rows as f32 * row_pitch - metrics.gap_y).max(0.0);

    let (canvas_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, total_h), Sense::hover());
    for idx in 0..shown_items {
        let r = idx / metrics.cols;
        let c = idx % metrics.cols;
        let x = canvas_rect.min.x + (c as f32) * (metrics.card_outer_w + metrics.gap_x);
        let y = canvas_rect.min.y + (r as f32) * row_pitch;
        let card_rect = Rect::from_min_size(
            Pos2::new(x, y),
            Vec2::new(metrics.card_outer_w, metrics.card_outer_h),
        );
        render_item(ui, idx, card_rect);
    }
}
