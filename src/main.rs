use kovan_iptv::app::KovanApp;
use kovan_iptv::db::Database;
use kovan_iptv::player::{
    detect_external_players, detect_vaapi_render_node, has_nvidia_gpu, MediaPlayer,
};
use kovan_iptv::ui::theme;
use kovan_iptv::util::resolve_data_dir;
use std::process::Command;

fn main() -> eframe::Result<()> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if std::env::args().any(|a| a == "--self-test") {
        match run_self_test() {
            Ok(()) => {
                println!("KOVAN_IPTV_SELF_TEST: OK");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("KOVAN_IPTV_SELF_TEST: FAILED: {e}");
                std::process::exit(1);
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kovan IPTV")
            .with_inner_size([1320.0, 820.0])
            .with_min_inner_size([920.0, 600.0]),
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        vsync: true,
        ..Default::default()
    };

    eframe::run_native(
        "Kovan IPTV",
        options,
        Box::new(|cc| Ok(Box::new(KovanApp::new(cc)))),
    )
}

fn run_self_test() -> anyhow::Result<()> {
    // 1. Verify FFmpeg is reachable
    let ffmpeg_out = Command::new("ffmpeg").arg("-version").output()?;
    if !ffmpeg_out.status.success() {
        anyhow::bail!("ffmpeg -version başarısız");
    }
    let first_line = String::from_utf8_lossy(&ffmpeg_out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    println!("[1/6] FFmpeg hazır: {first_line}");

    // 2. Report detected GPU hardware decoders
    println!(
        "[2/6] GPU donanım çözücüler: NVIDIA NVDEC={}, VAAPI={:?}",
        has_nvidia_gpu(),
        detect_vaapi_render_node()
    );

    // 3. Verify SQLite database open & migration
    let tmp_dir = std::env::temp_dir().join(format!("kovan_selftest_{}", std::process::id()));
    let db = Database::open_at(tmp_dir.join("selftest.db"))?;
    let settings = db.load_settings()?;
    db.save_settings(&settings)?;
    println!(
        "[3/6] SQLite veritabanı hazır (veri dizini: {:?}, varsayılan kalite: {:?})",
        resolve_data_dir(),
        settings.resolution_preset
    );
    let _ = std::fs::remove_dir_all(&tmp_dir);

    // 4. Verify Turkish Noto Sans font loads into egui::Context
    let ctx = egui::Context::default();
    let loaded_noto = theme::configure_fonts_and_theme(&ctx);
    println!("[4/6] Türkçe yazı tipi (Noto Sans) yüklendi: {loaded_noto}");

    // 5. Probe CPAL audio engine & MediaPlayer initialization
    let player = MediaPlayer::new(0.8, false);
    println!(
        "[5/6] Dahili oynatıcı motoru hazır (ses aygıtı aktif: {})",
        player.audio_available()
    );

    // 6. Detect external fallback players
    let ext = detect_external_players();
    println!("[6/6] Algılanan harici oynatıcılar: {ext:?}");

    Ok(())
}
