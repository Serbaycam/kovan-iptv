use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Style, Visuals};
use std::sync::Arc;

pub const BG_ROOT: Color32 = Color32::from_rgb(11, 14, 20); // #0B0E14
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(17, 22, 33); // #111621
pub const BG_SURFACE: Color32 = Color32::from_rgb(24, 31, 46); // #181F2E
pub const BG_SURFACE_ELEVATED: Color32 = Color32::from_rgb(31, 41, 61); // #1F293D
pub const BG_HOVER: Color32 = Color32::from_rgb(40, 53, 78); // #28354E
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(44, 56, 80); // #2C3850

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249); // #F1F5F9
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184); // #94A3B8
pub const TEXT_MUTED: Color32 = Color32::from_rgb(100, 116, 139); // #64748B

pub const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248); // #38BDF8
pub const ACCENT_CYAN_DIM: Color32 = Color32::from_rgb(14, 116, 144);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11); // #F59E0B
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(16, 185, 129); // #10B981
pub const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68); // #EF4444
pub const ACCENT_PURPLE: Color32 = Color32::from_rgb(168, 85, 247); // #A855F7

/// Loads system Noto Sans (with complete Turkish glyph support) into `egui::Context`
/// and applies the Kovan Dark Cinema theme.
pub fn configure_fonts_and_theme(ctx: &egui::Context) -> bool {
    let loaded_noto = install_turkish_fonts(ctx);

    let mut style: Style = (*ctx.style()).clone();
    let mut visuals = Visuals::dark();

    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.panel_fill = BG_ROOT;
    visuals.window_fill = BG_SIDEBAR;
    visuals.extreme_bg_color = Color32::from_rgb(8, 10, 15);
    visuals.faint_bg_color = BG_SURFACE;
    visuals.code_bg_color = BG_SURFACE;

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(56, 189, 248, 55);
    visuals.selection.stroke = Stroke::new(1.2_f32, ACCENT_CYAN);

    visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = BG_SIDEBAR;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = BG_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, ACCENT_CYAN);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = ACCENT_CYAN_DIM;
    visuals.widgets.active.weak_bg_fill = ACCENT_CYAN_DIM;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, ACCENT_CYAN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = egui::Margin::same(16);
    ctx.set_style(style);

    loaded_noto
}

pub fn install_turkish_fonts(ctx: &egui::Context) -> bool {
    let mut fonts = FontDefinitions::default();
    let regular_candidates = [
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/gnu-free/FreeSans.otf",
    ];

    let mut loaded = false;
    for path in regular_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "turkish_sans".to_owned(),
                Arc::new(FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "turkish_sans".to_owned());
            loaded = true;
            break;
        }
    }

    ctx.set_fonts(fonts);
    loaded
}

/// Draws a compact colored pill badge (e.g., `4K`, `FHD`, `CANLI`, `★ 8.4`).
pub fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(fg).size(10.5).strong());
        });
}

pub fn quality_badge_color(badge_str: &str) -> (Color32, Color32) {
    match badge_str {
        "4K" | "UHD" => (Color32::from_rgb(120, 53, 15), ACCENT_AMBER),
        "QHD" | "2K" => (
            Color32::from_rgb(6, 95, 70),
            Color32::from_rgb(110, 231, 183),
        ),
        "HEVC" | "RAW" => (
            Color32::from_rgb(88, 28, 135),
            Color32::from_rgb(233, 213, 255),
        ),
        "FHD" => (Color32::from_rgb(12, 74, 110), ACCENT_CYAN),
        "HD" => (Color32::from_rgb(6, 78, 59), ACCENT_GREEN),
        _ => (BG_SURFACE_ELEVATED, TEXT_SECONDARY),
    }
}

/// Paints a sleek monogram fallback card when a channel logo or poster has no image.
pub fn paint_monogram(ui: &mut egui::Ui, rect: egui::Rect, title: &str, rounding: f32) {
    paint_monogram_at(ui.painter(), rect, title, rounding);
}

/// Paints a sleek monogram fallback card using an explicit (clipped) painter.
pub fn paint_monogram_at(painter: &egui::Painter, rect: egui::Rect, title: &str, rounding: f32) {
    let mut hash: u32 = 2166136261;
    for b in title.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    let palette = [
        Color32::from_rgb(24, 52, 82),
        Color32::from_rgb(56, 33, 74),
        Color32::from_rgb(20, 68, 66),
        Color32::from_rgb(76, 42, 32),
        Color32::from_rgb(35, 48, 84),
        Color32::from_rgb(58, 52, 24),
    ];
    let bg = palette[(hash as usize) % palette.len()];

    painter.rect_filled(rect, CornerRadius::same(rounding as u8), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(rounding as u8),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
        egui::StrokeKind::Inside,
    );

    let initials: String = title
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let label = if initials.is_empty() {
        "TV".to_string()
    } else {
        initials
    };

    let font_size = (rect.width().min(rect.height()) * 0.34).clamp(12.0, 32.0);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(font_size),
        Color32::from_rgba_unmultiplied(241, 245, 249, 210),
    );
}

/// Lays out single-line text elided with `'…'` to fit strictly within `max_width`.
/// Returns `(galley, was_truncated)`.
pub fn layout_single_line_truncated(
    painter: &egui::Painter,
    text: &str,
    font_id: egui::FontId,
    color: Color32,
    max_width: f32,
) -> (Arc<egui::Galley>, bool) {
    let clamped_w = max_width.max(1.0);
    let full_w = painter
        .layout_no_wrap(text.to_string(), font_id.clone(), color)
        .size()
        .x;
    let was_truncated = full_w > clamped_w + 0.5;
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font_id, color);
    job.wrap = egui::text::TextWrapping {
        max_width: clamped_w,
        max_rows: 1,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    (galley, was_truncated)
}

/// Draws a thin modern progress bar (used on Continue Watching cards & EPG).
pub fn paint_progress_bar(ui: &mut egui::Ui, width: f32, height: f32, ratio: f32, fill: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    paint_progress_bar_at(ui.painter(), rect, ratio, fill);
}

/// Paints a thin modern progress bar inside an explicit rect using an explicit painter.
pub fn paint_progress_bar_at(painter: &egui::Painter, rect: egui::Rect, ratio: f32, fill: Color32) {
    let r = (rect.height() * 0.5).clamp(2.0, 6.0) as u8;
    painter.rect_filled(
        rect,
        CornerRadius::same(r),
        Color32::from_rgba_unmultiplied(255, 255, 255, 28),
    );
    let clamped = ratio.clamp(0.0, 1.0);
    if clamped > 0.01 {
        let filled =
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * clamped, rect.height()));
        painter.rect_filled(filled, CornerRadius::same(r), fill);
    }
}
