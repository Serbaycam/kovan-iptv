# Kovan IPTV — Mühendislik Kuralları ve Geliştirici Bağlamı (AGENTS.md)

Bu dosya, bu kod tabanında çalışacak gelecekteki geliştiriciler ve yapay zeka asistanları için **kritik mimari değişmezleri (invariants)** ve doğrulama komutlarını özetler. Ayrıntılı mimari açıklamalar için [`docs/MIMARI_VE_GELISTIRICI_REHBERI.md`](docs/MIMARI_VE_GELISTIRICI_REHBERI.md) dosyasına bakın.

## Kritik Mimari Değişmezler (Asla Bozma)

1. **`max_connections = 1` Kuralına Mutlak Uyum (`src/player.rs`):**
   - Bir akışı oynatırken sunucuya **asla eşzamanlı ikinci bir HTTP bağlantısı** açma (`ffprobe` + `ffmpeg` birlikte çalıştırma, `-vf subtitles=http://...` kullanma).
   - Tüm süre, çözünürlük, FPS, ses izi ve altyazı izi bilgilerini tek `ffmpeg` sürecinin `stderr` akışından (`parse_ffmpeg_stderr`) oku.
2. **VOD/Dizi Akışlarında `-reconnect_streamed 1` Yasaktır (`src/player.rs`):**
   - `-reconnect_streamed 1` yalnızca `ContentKind::Live` için eklenebilir. VOD/Dizi (`.mkv`/`.mp4`) akışlarında bu bayrak FFmpeg'in HTTP `Range:` sarma desteğini devre dışı bırakır ve büyük MKV dosyalarında aramayı kilitler.
3. **Xtream JSON DTO'larında Çakışan Alanlara `#[serde(alias)]` Yasaktır (`src/xtream.rs`):**
   - Gerçek XUI.ONE/Xtream panelleri aynı JSON nesnesinde hem `"release_date"` hem `"releaseDate"` alanlarını birlikte döndürür. `#[serde(alias)]` bu durumda `duplicate field` hatasıyla tüm dizileri düşürür. Daima ayrı alanlar + `first_non_empty(...)` kullan.
   - Liste ayrıştırmada `src/xtream_serde.rs` içindeki sıfır-DOM `Box<serde_json::value::RawValue>` desenini koru.
4. **GPU `NV12` ve Doğal FPS Boru Hattını Koru (`src/player.rs`, `src/ui/gl_video.rs`):**
   - Video boru hattına sabit `-vf fps=30` ekleme; `-fps_mode cfr -fpsmax 60` ile kaynak FPS'i (50/60/25/23.976) koru.
   - `NV12` karelerini CPU'da `RGBA`'ya çevirme veya `egui::ColorImage` kopyalama; doğrudan `GlVideoRenderer` (`GL_R8` + `GL_RG8` BT.709 shader, `UNPACK_ALIGNMENT = 1`) ile çiz.
   - `BufferPool` bellek geri dönüşümünü ve `FrameQueue` -> `A/V Presenter` ayrımını koru.
5. **Arayüzde Kare Başına Katalog Klonlama Yasaktır (`src/app.rs`):**
   - Gerçek sağlayıcılarda 80.000+ içerik bulunur. `eframe::App::update` içinde `live_streams`, `vod_streams` veya `series_items` vektörlerini asla klonlama veya sıralama; yalnızca `FilterCacheKey` değiştiğinde güncellenen `Vec<usize>` indeks önbelleklerini (`cached_live_indices`, `cached_vod_indices`, `cached_series_indices`, `cached_home_vod_indices`, `cached_home_series_indices`) kullan.
6. **C-FFI / CMake Bağımlılığı Ekleme (`Cargo.toml`):**
   - Yuvarlanan Linux dağıtımlarıyla tam uyumluluk için `openssl-sys`, `ffmpeg-sys-next` veya `cmake` gerektiren crate'ler ekleme. Saf Rust TLS (`rustls` + `ring`) ve `rusqlite` (`bundled`) çizgisini koru.
7. **Gizlilik ve Güvenlik:**
   - Gerçek Xtream sunucu adresi, kullanıcı adı, şifre veya `.db` dosyalarını asla repoya ekleme. Canlı sunucu testleri yalnızca `tests/live_verify_env.rs` gibi ortam değişkeni tabanlı `#[ignore]` testlerde yapılmalıdır.
8. **Piksel Hassasiyetli Kart Izgarası ve UTF-8 Metin Güvenliği (`src/ui/layout.rs`, `src/app.rs`):**
   - İçerik kartı ızgaralarında asla `egui::Frame` iç genişliğine göre manuel sütun hesabı veya `ui.horizontal_wrapped` kullanma; daima `src/ui/layout.rs` içindeki `show_virtual_card_grid` / `show_static_card_grid` + `compute_card_grid_metrics` + `StrokeKind::Inside` çizicilerini kullan (`tests/ui_e2e_matrix_test.rs` tüm pencere genişliklerinde `0.0 px` kart kırpılmasını doğrular).
   - Dinamik veya Xtream kaynaklı dizgelerde ham bayt dilimleme (`&s[..4]`) yasaktır; daima `extract_year`, `chars()` veya `theme::layout_single_line_truncated` kullan.

## Zorunlu Doğrulama Komutları (Her Değişiklikten Sonra)

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
./baslat.sh --self-test
```
