use crate::models::Account;
use crate::ui::theme;
use crate::util::{format_unix_date, parse_m3u_credentials};
use egui::{CornerRadius, RichText, Stroke};

#[derive(Default)]
pub struct LoginFormState {
    pub profile_name: String,
    pub server_url: String,
    pub username: String,
    pub password: String,
    pub show_password: bool,
    pub m3u_paste_input: String,
    pub show_m3u_helper: bool,
    pub status_error: Option<String>,
    pub status_info: Option<String>,
    pub is_busy: bool,
    pub sync_message: String,
    pub sync_fraction: f32,
}

impl LoginFormState {
    pub fn new() -> Self {
        Self {
            profile_name: "IPTV Hesabım".to_string(),
            ..Self::default()
        }
    }
}

pub enum LoginAction {
    None,
    Submit {
        profile_name: String,
        server_url: String,
        username: String,
        password: String,
    },
    SwitchSavedAccount(i64),
    DeleteSavedAccount(i64),
    CancelAddAccount,
}

pub fn show_login_screen(
    ctx: &egui::Context,
    form: &mut LoginFormState,
    saved_accounts: &[Account],
    can_cancel: bool,
) -> LoginAction {
    let mut action = LoginAction::None;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG_ROOT))
        .show(ctx, |ui| {
            ui.centered_and_justified(|ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(
                            RichText::new("KOVAN IPTV")
                                .size(34.0)
                                .strong()
                                .color(theme::ACCENT_CYAN),
                        );
                        ui.label(
                            RichText::new(
                                "Xtream Codes ile Canlı TV, Filmler ve Diziler — Hızlı, Yerel, Kalıcı",
                            )
                            .size(14.0)
                            .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(24.0);

                        let card_width = ui.available_width().min(540.0);
                        egui::Frame::new()
                            .fill(theme::BG_SIDEBAR)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(egui::Margin::same(24))
                            .show(ui, |ui| {
                                ui.set_width(card_width);
                                ui.with_layout(
                                    egui::Layout::top_down(egui::Align::LEFT),
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("Xtream Codes API Girişi")
                                                    .size(20.0)
                                                    .strong()
                                                    .color(theme::TEXT_PRIMARY),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if can_cancel
                                                        && ui.button("← Geri Dön").clicked()
                                                    {
                                                        action = LoginAction::CancelAddAccount;
                                                    }
                                                },
                                            );
                                        });

                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(
                                                "Bilgileriniz bu bilgisayarda yerel olarak güvenle saklanır; uygulamayı yeniden açtığınızda otomatik giriş yapılır.",
                                            )
                                            .size(12.5)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                        ui.add_space(14.0);

                                        // Expandable M3U auto-fill helper
                                        if ui
                                            .selectable_label(
                                                form.show_m3u_helper,
                                                "🔗 M3U Linkinden Otomatik Doldur (İsteğe Bağlı)",
                                            )
                                            .clicked()
                                        {
                                            form.show_m3u_helper = !form.show_m3u_helper;
                                        }

                                        if form.show_m3u_helper {
                                            ui.add_space(6.0);
                                            egui::Frame::new()
                                                .fill(theme::BG_SURFACE)
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(egui::Margin::same(10))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(
                                                            "M3U veya get.php linkinizi yapıştırın:",
                                                        )
                                                        .size(12.0)
                                                        .color(theme::TEXT_SECONDARY),
                                                    );
                                                    ui.horizontal(|ui| {
                                                        ui.add(
                                                            egui::TextEdit::singleline(
                                                                &mut form.m3u_paste_input,
                                                            )
                                                            .desired_width(card_width - 140.0)
                                                            .hint_text(
                                                                "http://sunucu:8080/get.php?username=...&password=...",
                                                            ),
                                                        );
                                                        if ui.button("Ayrıştır").clicked() {
                                                            if let Some((srv, usr, pwd)) =
                                                                parse_m3u_credentials(
                                                                    &form.m3u_paste_input,
                                                                )
                                                            {
                                                                form.server_url = srv;
                                                                form.username = usr;
                                                                form.password = pwd;
                                                                form.status_info = Some(
                                                                    "M3U linkinden sunucu, kullanıcı adı ve şifre dolduruldu."
                                                                        .to_string(),
                                                                );
                                                                form.status_error = None;
                                                            } else {
                                                                form.status_error = Some(
                                                                    "Geçerli bir Xtream M3U linki bulunamadı (username ve password parametreleri gerekli)."
                                                                        .to_string(),
                                                                );
                                                            }
                                                        }
                                                    });
                                                });
                                            ui.add_space(10.0);
                                        }

                                        ui.add_space(8.0);
                                        ui.label(RichText::new("Profil Adı").size(13.0).color(theme::TEXT_SECONDARY));
                                        ui.add_enabled(
                                            !form.is_busy,
                                            egui::TextEdit::singleline(&mut form.profile_name)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("Örn: Ev IPTV"),
                                        );

                                        ui.add_space(8.0);
                                        ui.label(RichText::new("Sunucu Adresi (URL)").size(13.0).color(theme::TEXT_SECONDARY));
                                        let url_resp = ui.add_enabled(
                                            !form.is_busy,
                                            egui::TextEdit::singleline(&mut form.server_url)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("http://ornek-sunucu.com:8080"),
                                        );
                                        // Smart auto-extract if user pastes a full M3U URL right into the Server URL box!
                                        if url_resp.changed() && form.server_url.contains("username=") && form.server_url.contains("password=") {
                                            if let Some((srv, usr, pwd)) = parse_m3u_credentials(&form.server_url) {
                                                form.server_url = srv;
                                                if form.username.is_empty() {
                                                    form.username = usr;
                                                }
                                                if form.password.is_empty() {
                                                    form.password = pwd;
                                                }
                                                form.status_info = Some("Yapıştırılan M3U adresinden giriş bilgileri otomatik ayrıştırıldı.".to_string());
                                            }
                                        }

                                        ui.add_space(8.0);
                                        ui.label(RichText::new("Kullanıcı Adı").size(13.0).color(theme::TEXT_SECONDARY));
                                        ui.add_enabled(
                                            !form.is_busy,
                                            egui::TextEdit::singleline(&mut form.username)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("Xtream kullanıcı adınız"),
                                        );

                                        ui.add_space(8.0);
                                        ui.label(RichText::new("Şifre").size(13.0).color(theme::TEXT_SECONDARY));
                                        let mut enter_pressed = false;
                                        ui.horizontal(|ui| {
                                            let pass_edit = egui::TextEdit::singleline(&mut form.password)
                                                .password(!form.show_password)
                                                .desired_width(card_width - 96.0)
                                                .hint_text("Xtream şifreniz");
                                            let r = ui.add_enabled(!form.is_busy, pass_edit);
                                            if r.lost_focus()
                                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                            {
                                                enter_pressed = true;
                                            }
                                            if ui
                                                .button(if form.show_password {
                                                    "Gizle"
                                                } else {
                                                    "Göster"
                                                })
                                                .clicked()
                                            {
                                                form.show_password = !form.show_password;
                                            }
                                        });

                                        ui.add_space(16.0);

                                        if let Some(err) = &form.status_error {
                                            egui::Frame::new()
                                                .fill(egui::Color32::from_rgb(69, 20, 25))
                                                .stroke(Stroke::new(1.0_f32, theme::ACCENT_RED))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(egui::Margin::same(10))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(format!("⚠ {err}"))
                                                            .color(egui::Color32::from_rgb(
                                                                254, 202, 202,
                                                            )),
                                                    );
                                                });
                                            ui.add_space(10.0);
                                        }

                                        if let Some(info) = &form.status_info {
                                            egui::Frame::new()
                                                .fill(egui::Color32::from_rgb(12, 54, 70))
                                                .stroke(Stroke::new(1.0_f32, theme::ACCENT_CYAN))
                                                .corner_radius(CornerRadius::same(8))
                                                .inner_margin(egui::Margin::same(10))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(format!("ℹ {info}"))
                                                            .color(theme::TEXT_PRIMARY),
                                                    );
                                                });
                                            ui.add_space(10.0);
                                        }

                                        if form.is_busy {
                                            ui.horizontal(|ui| {
                                                ui.spinner();
                                                ui.label(
                                                    RichText::new(if form.sync_message.is_empty() {
                                                        "Bağlanılıyor..."
                                                    } else {
                                                        &form.sync_message
                                                    })
                                                    .color(theme::ACCENT_CYAN),
                                                );
                                            });
                                            ui.add_space(6.0);
                                            theme::paint_progress_bar(
                                                ui,
                                                card_width,
                                                8.0,
                                                form.sync_fraction.max(0.08),
                                                theme::ACCENT_CYAN,
                                            );
                                        } else {
                                            let submit_btn = egui::Button::new(
                                                RichText::new("Giriş Yap ve Hesabı Kaydet")
                                                    .size(15.0)
                                                    .strong()
                                                    .color(egui::Color32::from_rgb(8, 15, 25)),
                                            )
                                            .fill(theme::ACCENT_CYAN)
                                            .min_size(egui::vec2(card_width, 42.0));

                                            if ui.add(submit_btn).clicked() || enter_pressed {
                                                if form.server_url.trim().is_empty()
                                                    || form.username.trim().is_empty()
                                                    || form.password.trim().is_empty()
                                                {
                                                    form.status_error = Some(
                                                        "Lütfen Sunucu Adresi, Kullanıcı Adı ve Şifre alanlarını doldurun."
                                                            .to_string(),
                                                    );
                                                } else {
                                                    form.status_error = None;
                                                    form.status_info = None;
                                                    action = LoginAction::Submit {
                                                        profile_name: if form
                                                            .profile_name
                                                            .trim()
                                                            .is_empty()
                                                        {
                                                            "IPTV Hesabım".to_string()
                                                        } else {
                                                            form.profile_name.trim().to_string()
                                                        },
                                                        server_url: form
                                                            .server_url
                                                            .trim()
                                                            .to_string(),
                                                        username: form.username.trim().to_string(),
                                                        password: form.password.trim().to_string(),
                                                    };
                                                }
                                            }
                                        }
                                    },
                                );
                            });

                        // Saved Accounts list (if any exist)
                        if !saved_accounts.is_empty() && !form.is_busy {
                            ui.add_space(18.0);
                            egui::Frame::new()
                                .fill(theme::BG_SIDEBAR)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(egui::Margin::same(18))
                                .show(ui, |ui| {
                                    ui.set_width(card_width);
                                    ui.with_layout(
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.label(
                                                RichText::new("Kayıtlı Hesaplarım")
                                                    .size(16.0)
                                                    .strong(),
                                            );
                                            ui.add_space(8.0);
                                            for acc in saved_accounts {
                                                egui::Frame::new()
                                                    .fill(theme::BG_SURFACE)
                                                    .corner_radius(CornerRadius::same(10))
                                                    .inner_margin(egui::Margin::same(12))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.vertical(|ui| {
                                                                ui.label(
                                                                    RichText::new(&acc.name)
                                                                        .strong()
                                                                        .size(14.0),
                                                                );
                                                                let exp = acc
                                                                    .exp_date
                                                                    .map(format_unix_date)
                                                                    .unwrap_or_else(|| {
                                                                        "Sınırsız".to_string()
                                                                    });
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "{} • {} • Bitiş: {}",
                                                                        acc.username,
                                                                        acc.server_url,
                                                                        exp
                                                                    ))
                                                                    .size(11.5)
                                                                    .color(theme::TEXT_SECONDARY),
                                                                );
                                                            });
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    if ui
                                                                        .button("Sil")
                                                                        .clicked()
                                                                    {
                                                                        action = LoginAction::DeleteSavedAccount(acc.id);
                                                                    }
                                                                    if ui
                                                                        .add(
                                                                            egui::Button::new(
                                                                                RichText::new(
                                                                                    "Aç",
                                                                                )
                                                                                .color(
                                                                                    theme::BG_ROOT,
                                                                                )
                                                                                .strong(),
                                                                            )
                                                                            .fill(
                                                                                theme::ACCENT_CYAN,
                                                                            ),
                                                                        )
                                                                        .clicked()
                                                                    {
                                                                        action = LoginAction::SwitchSavedAccount(acc.id);
                                                                    }
                                                                },
                                                            );
                                                        });
                                                    });
                                                ui.add_space(6.0);
                                            }
                                        },
                                    );
                                });
                        }
                        ui.add_space(28.0);
                    });
                });
            });
        });

    action
}
