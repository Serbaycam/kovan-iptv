# Kovan IPTV — Mimari ve Geliştirici Rehberi

Bu rehber, **Kovan IPTV** projesinin **neden bu şekilde tasarlandığını**, geliştirme sürecinde **gerçek IPTV sunucuları ve hibrit Linux GPU'ları üzerinde hangi problemlerle karşılaşıp nasıl çözdüğümüzü**, her modülün sorumluluk sınırlarını ve **bundan sonraki geliştirmelerin nasıl güvenle ekleneceğini** belgelemek için hazırlanmıştır.

---

## 1. Mimari Genel Bakış ve Veri Akışları

### 1.1 Açılış, Otomatik Oturum ve Kendi Kendini Onaran Katalog Akışı

```mermaid
sequenceDiagram
    participant User as Kullanıcı
    participant App as KovanApp (UI Thread)
    participant DB as SQLite WAL (spawn_blocking)
    participant API as XtreamClient (Tokio)

    User->>App: Uygulamayı başlatır
    App->>DB: get_active_account() & load_settings()
    Note over App: GPU v2 ayar göçü (Native + Auto GPU)
    App-->>User: Pencere <15 ms içinde açılır
    App->>DB: Arka planda load_catalog(account_id)
    DB-->>App: BgEvent::LocalCatalogLoaded (80k+ kayıt)
    alt Katalog boş veya auto_sync_hours aşılmış
        App->>API: fetch_full_catalog() (kategoriler + canlı/VOD/dizi)
        API-->>DB: replace_catalog() (tek WAL transaction)
        DB-->>App: BgEvent::CatalogRefreshed
    else Canlı/VOD dolu ama Diziler boş (eski v1 önbellek)
        App->>API: fetch_series_catalog_only() (~1.2 sn)
        API-->>DB: replace_series_only()
        DB-->>App: BgEvent::SeriesRepaired
    else Güncel önbellek hazır
        App->>API: Sessiz authenticate() (süre/bağlantı kontrolü)
    end
```

### 1.2 GPU Hızlandırmalı Tek-Bağlantılı Oynatıcı Boru Hattı

```mermaid
flowchart TD
    URL["Akış URL\n(Canlı .ts/.m3u8 | VOD .mp4/.mkv)"] --> FF["Tek FFmpeg Süreci\n(-hwaccel cuda | vaapi | threads 0)\n(-fps_mode cfr -fpsmax 60)"]

    FF -->|"stderr (\r & \n bölünür)"| META["Stderr Parser Thread\nDuration, Video/Audio/Sub İzleri\nOutput #0 (W, H, FPS) -> Condvar Latch"]
    FF -->|"stdout (pipe:1)\nHam NV12 (1.5 byte/px)"| DEC["Decoder Reader Thread\nBufferPool (0 heap alloc)\n-> FrameQueue (18 kare)"]
    FF -->|"UNIX FIFO (/tmp/*.pcm)\nf32le 48kHz Stereo"| AUD["Non-Blocking FIFO Audio Reader\n-> AudioShared Ring Buffer"]

    AUD --> CPAL["CPAL Ses Çıkışı\n(ALSA / PipeWire)\nframes_played + last_cb_ns"]
    CPAL -->|"Mikrosaniye Enterpolasyonlu\nMaster Audio Clock"| PRES["A/V Presenter Thread\n3 Kare Ön-Tampon + Hassas Uyku\n-> Arc<Nv12Frame> + request_repaint()"]
    DEC --> PRES
    META --> DEC

    PRES --> GL["OpenGL BT.709 Fragment Shader\n(src/ui/gl_video.rs)\nGL_R8 (Y) + GL_RG8 (UV)\nDonanım Ölçekleme (%0 CPU)"]
```

---

## 2. Modül Modül Kod Haritası

| Dosya | Sorumluluk | Önemli Tipler / Fonksiyonlar |
| --- | --- | --- |
| [`src/main.rs`](../src/main.rs) | Uygulama giriş noktası, `rustls/ring` kurulumu, `eframe` GPU/VSync pencere ayarları ve `--self-test` donanım/sistem tanılama komutu. | `main`, `run_self_test` |
| [`src/models.rs`](../src/models.rs) | Tüm alan modelleri, ayar enum'ları ve GPU ham video kare taşıyıcısı. | `Account`, `CatalogSnapshot`, `LiveStream`, `VodStream`, `SeriesItem`, `SeriesDetails`, `EpgEntry`, `WatchHistoryEntry`, `AppSettings`, `ResolutionPreset`, `HwAccelMode`, `Nv12Frame` |
| [`src/util.rs`](../src/util.rs) | Türkçe karakter duyarsız arama katlama, kalite rozeti algılama, URL normalleştirme, M3U kimlik ayrıştırıcı, Base64 EPG çözücü ve XDG veri dizini çözümleyici. | `normalize_search_text`, `detect_quality_badge`, `normalize_server_url`, `parse_m3u_credentials`, `decode_epg_text`, `resolve_data_dir` |
| [`src/xtream_serde.rs`](../src/xtream_serde.rs) | Gerçek PHP Xtream/XUI.ONE panellerinin tutarsız JSON tiplerini hatasız çözen esnek Serde yardımcıları ve sıfır-DOM `RawValue` liste ayrıştırıcısı. | `de_str_loose`, `de_i64_loose`, `de_f64_loose`, `de_bool_loose`, `de_vec_or_map`, `de_opt_obj_or_empty_seq`, `de_string_vec_loose`, `de_episodes_map`, `parse_xtream_list` |
| [`src/xtream.rs`](../src/xtream.rs) | Asenkron Xtream Codes API istemcisi, katalog eşitleme, sadece-dizi hızlı onarım eşitleme, film/dizi detayları, kısa EPG ve akış URL üreticileri. | `XtreamClient`, `authenticate`, `fetch_full_catalog`, `fetch_series_catalog_only`, `fetch_vod_info`, `fetch_series_info`, `fetch_short_epg`, `live_stream_url`, `timeshift_stream_url`, `vod_stream_url`, `series_episode_url` |
| [`src/db.rs`](../src/db.rs) | WAL modunda çalışan thread-safe SQLite deposu; çoklu hesap, toplu katalog kaydı, 92% izlenme eşiğiyle devam/geçmiş takibi, favoriler, arama geçmişi ve ayar göçleri. | `Database`, `replace_catalog`, `replace_series_only`, `load_catalog`, `upsert_watch_history`, `list_continue_watching`, `episode_progress_map`, `toggle_favorite`, `load_settings` |
| [`src/player.rs`](../src/player.rs) | Tek-bağlantılı FFmpeg + CPAL oynatıcı motoru, GPU çözücü zinciri (`NVDEC -> VAAPI -> CPU`), `BufferPool`, 2 iş parçacıklı `FrameQueue` + `A/V Presenter`, mikrosaniye ses saati ve harici oynatıcı başlatıcısı. | `MediaPlayer`, `PlayRequest`, `PlayerSnapshot`, `detect_vaapi_render_node`, `has_nvidia_gpu`, `run_playback_supervisor`, `run_single_ffmpeg_session`, `run_av_presenter`, `launch_external_player` |
| [`src/ui/gl_video.rs`](../src/ui/gl_video.rs) | `eframe::egui_glow::CallbackFn` üzerinden doğrudan OpenGL'e BT.709 `NV12 -> RGB` çizimi yapan GPU shader bileşeni. | `GlVideoRenderer`, `paint`, `create_paint_callback`, `destroy` |
| [`src/ui/layout.rs`](../src/ui/layout.rs) | Piksel hassasiyetli, yarıda kart kesmeyen responsive ızgara matematiği, kırpılmış (`ui.painter_at` + `StrokeKind::Inside`) sabit boyutlu kart çizicileri ve `ScrollArea::show_viewport` sanal ızgarası. | `CardGridMetrics`, `compute_card_grid_metrics`, `poster_card_height`, `draw_poster_card_at`, `draw_continue_card_at`, `draw_compact_channel_card_at`, `show_virtual_card_grid`, `show_static_card_grid` |
| [`src/ui/player_view.rs`](../src/ui/player_view.rs) | Otomatik gizlenen ve dar gömülü pencerelere uyum sağlayan OSD kontrolleri, tam sahnede `← Listeye Dön` düğmesi, VOD sarma çubuğu, kalite/ses izi menüsü, canlı TV tam ekran hızlı kanal çekmecesi, bölüm sonu "Sonraki Bölüm" ekranı ve sağ-alt Mini Oynatıcı (PiP). | `PlayerUiState`, `PlayerAction`, `show_video_viewport`, `show_mini_player` |
| [`src/ui/login.rs`](../src/ui/login.rs) | Xtream Codes giriş ekranı, M3U linkinden otomatik doldurma kutusu, kayıtlı hesaplar listesi ve ilk eşitleme ilerleme çubuğu. | `LoginFormState`, `LoginAction`, `show_login_screen` |
| [`src/ui/theme.rs`](../src/ui/theme.rs) | Koyu sinema renk paleti, sistem Noto Sans Türkçe yazı tipi yükleyicisi ve kırpılmış ressam + piksel hassasiyetli elipsis yardımcıları. | `configure_fonts_and_theme`, `badge`, `quality_badge_color`, `paint_monogram`, `paint_monogram_at`, `paint_progress_bar`, `paint_progress_bar_at`, `layout_single_line_truncated` |
| [`src/image_cache.rs`](../src/image_cache.rs) | Eşzamanlılığı 6 ile sınırlı (`Semaphore`) asenkron afiş/logo indirici, SHA-256 disk önbelleği, arka plan yeniden boyutlandırma ve 360 dokuluk GPU LRU önbelleği. | `ImageCache`, `ImageKind`, `get_or_request`, `poll` |
| [`src/app.rs`](../src/app.rs) | Ana `eframe::App` durum makinesi; 7 sekme, sıfır-klonlamalı `FilterCacheKey` + `Vec<usize>` indeks görünümleri (`cached_home_*` dahil), `auto_resume` destekli detay modalları, 5 saniyelik otomatik geçmiş kaydı, katmanlı `Escape` ve headless test kurucusu. | `KovanApp`, `new_with_data_dir`, `update_ui`, `NavTab`, `SortOrder`, `FilterCacheKey`, `refresh_home_indices`, `refresh_live_indices`, `refresh_vod_indices`, `refresh_series_indices`, `last_rendered_card_bounds` |

### 2.1 Android Modül Haritası (`android/`)

| Dosya | Sorumluluk |
| --- | --- |
| [`android/app/src/main/java/tr/kovan/iptv/data/api/XtreamClient.kt`](../android/app/src/main/java/tr/kovan/iptv/data/api/XtreamClient.kt) | 24 MB+ VOD JSON listelerini tek seferde heap'e yüklemeden nesne-nesne okuyan akışlı (`streamObjectElements`) Xtream istemcisi; çakışan `release_date`/`releaseDate` alanlarını güvenli çözer. |
| [`android/app/src/main/java/tr/kovan/iptv/data/db/KovanDatabase.kt`](../android/app/src/main/java/tr/kovan/iptv/data/db/KovanDatabase.kt) | WAL modlu SQLite deposu, derlenmiş `SQLiteStatement` toplu yazımı, %92 tamamlanma eşiği ve indeksli sorgular. |
| [`android/app/src/main/java/tr/kovan/iptv/player/PlayerActivity.kt`](../android/app/src/main/java/tr/kovan/iptv/player/PlayerActivity.kt) | Media3 ExoPlayer + donanım `MediaCodec` video + Jellyfin `media3-ffmpeg-decoder` (`libffmpegJNI.so` DTS/DTS-HD/AC3/EAC3 ses) + parlaklık/ses/±10s dokunmatik hareketler ve Android PiP. |
| [`android/app/src/main/java/tr/kovan/iptv/ui/viewmodel/KovanViewModel.kt`](../android/app/src/main/java/tr/kovan/iptv/ui/viewmodel/KovanViewModel.kt) | Tüm katalog filtreleme, eşitleme, EPG, favori, izleme geçmişi ve çoklu hesap durum yönetimi (`StateFlow`). |
| [`android/app/src/main/java/tr/kovan/iptv/ui/screens/`](../android/app/src/main/java/tr/kovan/iptv/ui/screens/HomeScreen.kt) | Dark Cinema Jetpack Compose Material 3 ekranları (`LoginScreen`, `HomeScreen`, `LiveTvScreen`, `MoviesSeriesScreens`, `LibraryScreen`). |

---

## 3. Neler Yaptık ve Neden Böyle Yaptık? (Sahada Çözülen Kritik Problemler)

Bu bölüm, ileride aynı hatalara düşmemek için geliştirme ve gerçek sunucu testleri sırasında çözülen en kritik mühendislik kararlarını özetler.

### 3.1 C-FFI Bağımlılıkları Yerine Saf-Rust TLS + Gömülü SQLite + FFmpeg Alt Süreci
- **Problem:** Arch Linux gibi yuvarlanan (rolling) dağıtımlarda sistemde `OpenSSL 4.1`, `FFmpeg 9.1`, `GCC 16` bulunur ve `cmake`/`clang` kurulu olmayabilir. `openssl-sys`, `ffmpeg-sys-next` veya `aws-lc-sys` gibi C-FFI/CMake crate'leri bu ortamlarda derlenirken sık sık ABI/header hataları verir.
- **Çözüm:**
  - HTTP/TLS için `reqwest` + `rustls-tls-webpki-roots-no-provider` + `rustls` (`ring` özelliği, yalnızca `gcc` ile derlenir, CMake/OpenSSL gerekmez).
  - Veritabanı için `rusqlite` (`bundled` özelliği, kendi SQLite C kaynağını `gcc` ile derler).
  - Medya çözme için sistemdeki `/usr/bin/ffmpeg` alt süreci (NVDEC, VAAPI, x264, x265, dav1d, DTS-HD MA, AC3/EAC3 dahil tüm kodekleri sıfır FFI bakım maliyetiyle destekler).

### 3.2 `max_connections = 1` Kuralı ve Tek HTTP Bağlantılı Oynatıcı
- **Problem:** IPTV sağlayıcılarının büyük çoğunluğu hesap başına **en fazla 1 eşzamanlı bağlantıya (`max_connections = 1`)** izin verir. Önce `ffprobe` açıp aynı anda `ffmpeg` başlatmak veya ses ve görüntü için iki ayrı HTTP bağlantısı açmak sunucunun HTTP 403/458 döndürmesine veya yayını kesmesine yol açar.
- **Çözüm:**
  - Her yayın için **yalnızca tek bir `ffmpeg` süreci** ve tek HTTP bağlantısı açılır.
  - `ffmpeg` standart çıktısı (`pipe:1`) ham `NV12` videoyu, özel adlandırılmış UNIX FIFO (`/tmp/kovan_iptv_<pid>_<seq>.pcm`) ise `f32le` 48kHz stereo sesi taşır.
  - `stderr` akışı hem `\n` hem `\r` karakterlerinden bölünerek anlık okunur; böylece tek bağlantı üzerinden `Duration`, `Input #0` video/ses/altyazı izleri ve `Output #0` kesin `(width, height, fps)` değerleri yakalanır.
  - Ses izi olmayan sessiz kanallarda FFmpeg `rc=234` (`Output file does not contain any stream`) döndüğünde oynatıcı bunu anında yakalar ve <100 ms içinde yalnızca-video modunda yeniden başlatır.
  - FIFO okuyucu `O_RDONLY | O_NONBLOCK` ile açılır; böylece FFmpeg FIFO'yu açamadan çökse bile okuyucu iş parçacığı asla kilitlenmez (zero-deadlock).

### 3.3 Gerçek XUI.ONE / Xtream JSON Tuzakları ve "0 Dizi" Vakası
- **Problem:** Gerçek Xtream panelleri PHP `json_encode` çıktıları üretir:
  1. Sayısal kimlikler bazen `123`, bazen `"123"`, bazen `null` gelir.
  2. Boş diziler/listeler bazen `[]`, bazen `{}` veya `false` olarak döner (`"info": []`).
  3. `get_series_info` içindeki `episodes` alanı bazen `{"1": [...]}` sözlüğü, bazen `[[...]]` dizisidir.
  4. **En sinsi tuzak:** XUI.ONE panelleri `get_series` ve `get_series_info.info` içinde **aynı JSON nesnesinde hem `"release_date"` hem `"releaseDate"`** alanlarını birlikte döndürür. `#[serde(alias = "releaseDate")]` kullanıldığında `serde` bunu `duplicate field 'release_date'` hatasıyla reddeder; bu yüzden ilk sürümde sunucudaki **6.063 dizinin tamamı** elenip `0` görünmüştü.
- **Çözüm:**
  - Çakışabilecek hiçbir alanda `#[serde(alias = ...)]` kullanılmaz; `release_date`, `release_date_camel` (`rename = "releaseDate"`), `release_date_compact` (`rename = "releasedate"`), `year` ayrı alanlar olarak tanımlanıp `first_non_empty(...)` ile seçilir.
  - `de_vec_or_map` ara `serde_json::Value` DOM ağacı kurmak yerine `Box<serde_json::value::RawValue>` kullanır (73.553 filmlik `23.6 MB` JSON'da devasa bellek tasarrufu sağlar ve olası parse hatalarını ilk öğede `tracing::warn!` ile görünür kılar).

### 3.4 GPU Hızlandırma, Doğal 50/60 FPS ve Ölçülen Performans Sonuçları
Gerçek **2560x1440 @ 50 FPS (QHD)** canlı yayın akışı (`3 saniyelik` kesit) üzerinde hibrit **Intel Iris Xe + NVIDIA GTX 1650** laptopta yapılan doğrudan ölçümler:

| Boru Hattı | 3 sn Video İçin CPU Süresi | 1 Çekirdek Eşdeğeri | Not |
| --- | --- | --- | --- |
| Eski CPU `RGBA` + `scale=1920x1080` | `5.994 sn` | `%199.8` | 30 FPS zorlamalı judder + kare başı 8.3 MB kopya |
| CPU `YUV420P` + `fast_bilinear` | `3.926 sn` | `%130.9` | Yazılımsal çözme ve ölçekleme |
| Intel/VAAPI (`renderD129`) + Doğal `NV12` | `1.381 sn` | `%46.0` | `4.3x` daha az CPU |
| **NVIDIA NVDEC (`-hwaccel cuda`) + Doğal `NV12` + OpenGL Shader** | **`0.825 sn`** | **`%27.5`** | **`7.3x` daha az CPU, gerçek 50 FPS (`49.4 FPS` ölçüldü)** |

Bu sonuca ulaşmak için yapılan 6 kritik optimizasyon:
1. **Hibrit GPU DRM Keşfi:** `/dev/nvidia0` varsa önce **NVIDIA NVDEC (`-hwaccel cuda`)**, ardından `/sys/class/drm/renderD*/device/vendor` taramasıyla Intel (`0x8086`) / AMD (`0x1002`) VAAPI düğümü, en sonda çok çekirdekli CPU (`-threads 0`) denenir.
2. **OpenGL BT.709 `NV12 -> RGB` Shader (`src/ui/gl_video.rs`):** `NV12` (`1.5 byte/piksel`), `RGBA`'ya (`4 byte/piksel`) göre **%62.5 daha az bellek bant genişliği** taşır. `GL_R8` (Y) ve `GL_RG8` (UV) dokuları `GL_UNPACK_ALIGNMENT = 1` ile yalnızca yeni `frame.seq` geldiğinde `tex_sub_image_2d` ile güncellenir; ölçekleme ve renk dönüşümü ekran kartında `<0.05 ms` sürer. Hem Desktop OpenGL (`#version 140`) hem Wayland/EGL OpenGL ES (`#version 300 es`) desteklenir.
3. **Doğal Kare Hızı (`-fps_mode cfr -fpsmax 60`):** Eski `-vf fps=30` kaldırıldı. 50 FPS Türk/Avrupa PAL yayınları tam 50 FPS, 25 FPS diziler 25 FPS, 23.976 FPS filmler 23.976 FPS hızında akar.
4. **Ayrıştırılmış 2 İş Parçacıklı Boru Hattı + `BufferPool`:** Okuyucu iş parçacığı asla uyku beklemez, `BufferPool` üzerinden geri dönüştürülen belleklere okuyup 18 karelik `FrameQueue`'yu dolu tutar. Ayrı `A/V Presenter` iş parçacığı kareleri zamanında sunar ve eski kare belleğini `Arc::try_unwrap` ile havuza geri koyar (oynatma sırasında **sıfır `malloc`/`free`**).
5. **Mikrosaniye Enterpolasyonlu Ses Saati:** ALSA/PipeWire ses geri çağrıları (20–42 ms aralıklar) merdiven etkisi yaratmasın diye CPAL geri çağrısında `last_cb_ns` kaydedilir ve iki çağrı arasındaki süre en fazla 45 ms'ye kadar pürüzsüz enterpole edilir.
6. **VOD HTTP `Range:` Düzeltmesi:** `-reconnect_streamed 1` **yalnızca `ContentKind::Live`** için eklenir. VOD/Dizi (`.mkv`/`.mp4`) akışlarında çıkarıldığı için 11 GB'lık 32 Mbps MKV dosyalarında bile 60. saniyeye sarma `~2.7 sn` içinde tamamlanır.

### 3.5 80.000+ İçerikte 60 FPS Arayüz
- İlk sürümde `render_movies_view` ve `render_live_tv_view` her karede `Vec<VodStream>`/`Vec<LiveStream>` kopyalayıp sıralıyordu (73.553 filmde kare başına ~440.000 String tahsisi).
- Yeni tasarımda `FilterCacheKey` + `cached_live_indices / cached_vod_indices / cached_series_indices` ve `Ana Sayfa` en yeni içerikleri için `cached_home_vod_indices / cached_home_series_indices: Vec<usize>` yalnızca kategori, arama metni, sıralama, favori, yetişkin filtresi veya katalog sürümü değiştiğinde yeniden hesaplanır; diğer tüm karelerde **0 kopya, 0 sıralama, ~0 ms** maliyetle `ScrollArea::show_viewport` tabanlı sanal ızgara çizilir.

### 3.6 Piksel Hassasiyetli Kart Izgarası, Pencere Boyutlandırma ve UTF-8 Güvenliği (`src/ui/layout.rs`)
- **Problem 1 (Kartların Yarıda Kesilmesi):**
  1. `Filmler` ve `Diziler` ekranlarında sütun sayısı (`cols`), `ScrollArea::vertical()` **dışında** ve `156.0 px` iç genişlik üzerinden hesaplanıyordu. Oysa `egui::Frame::inner_margin(6)` (`+12 px`) + `stroke(1.0)` (`+2 px`) nedeniyle her kartın gerçek dış genişliği `170.0 px` idi ve kaydırma çubuğu payı da düşülmemişti. Pencere daraltılırken sağdaki kart **~%50 oranında kesildikten sonra** sütun sayısı düşüyordu.
  2. `Ana Sayfa` yatay şeritleri (`ScrollArea::horizontal`) sağ kenardaki kartı ortadan kesiyordu; `Ana Sayfa Genel Arama`daki `ui.horizontal_wrapped` ise `egui::Frame` bileşik widget'larının genişliğini önceden bilmediği için satır sonu kartını taşırıp kesiyordu.
- **Çözüm (`src/ui/layout.rs`):**
  - `show_virtual_card_grid`, `ScrollArea::vertical().show_viewport(...)` kullanarak sütun sayısını kaydırma çubuğu düşüldükten sonraki gerçek iç genişlikten (`ui.max_rect().width() - SCROLLBAR_SAFE_GUTTER`) hesaplar.
  - `compute_card_grid_metrics`, `N * W + (N - 1) * gap + 0.5` eşiğinin altına inildiği pikselde sütun sayısını anında `N → N - 1` düşürür (kart asla yarıda kesilmez; tam kart başlangıcından kesilir).
  - Tüm kart çizicileri (`draw_poster_card_at`, `draw_continue_card_at`, `draw_compact_channel_card_at`) `egui::Frame` dış genişlemesi olmadan doğrudan `Rect` üzerine `StrokeKind::Inside` ve kırpılmış `ui.painter_at(card_rect)` ile çizer; `Ana Sayfa` ve `Genel Arama` da `show_static_card_grid` kullanır.
- **Problem 2 (UTF-8 Bayt Dilimleme Çökmesi ve UI Taşmaları):**
  - Dizilerde `&release_date[..4]` dilimlemesi, `"Yakında"` veya `"202İ"` gibi çok baytlı Türkçe metinlerde bayt sınırı hatasıyla uygulamayı çökertiyordu → tüm yıl gösterimleri karakter güvenli `extract_year(...)`, tüm tek satır kırpmalar ise `theme::layout_single_line_truncated(...)` ile değiştirildi.
  - Canlı TV EPG panelindeki `+26 px` dış marjin taşması, uzun kanal adlarının `★` yıldızını ezmesi, `auto_resume` ayarının modallarda uygulanmaması, gömülü oynatıcı OSD taşmaları ve katmanlı `Escape` önceliği giderildi.

### 3.7 Yerel Android İstemcisi Mimarisi (`android/`)
- Linux masaüstü kodundan tamamen bağımsız olarak `android/` klasöründe 64-bit (`arm64-v8a`) yerel **Kotlin + Jetpack Compose (Material 3) + AndroidX Media3 ExoPlayer** istemcisi geliştirildi.
- **Sıfır-OOM Akışlı JSON:** `XtreamClient.kt` içindeki `streamObjectElements`, 73.553 filmlik `24 MB+` JSON akışını tek seferde belleğe almadan nesne bazlı okuyup `KovanDatabase.kt`'ye derlenmiş `SQLiteStatement` ile yazar.
- **Donanım Video + FFmpeg Ses:** Android `MediaCodec` donanım video çözücüsü ile birlikte `org.jellyfin.media3:media3-ffmpeg-decoder` (`libffmpegJNI.so`, `EXTENSION_RENDERER_MODE_ON`) paketlenir; böylece MKV film ve dizilerdeki **DTS, DTS-HD MA, AC3, EAC3** ses izleri Android cihazlarda sessiz kalmadan oynatılır.
- **Dikey & Yatay Adaptif UX (`v1.1.0`):** `CommonComponents.kt` içindeki aramalı ve öğe sayılı dikey `CategoryListPanel` / `CategoryListSheet`, dikeyde tek el konforlu alt çekmece olarak, yatayda ise sol `NavigationRail` yanında sabit/gizlenebilir ikinci panel olarak açılır. Detay modalları yatayda 2 sütunlu (sol poster+eylemler / sağ özet veya sezon-bölüm listesi) düzene geçer ve `WindowInsets.safeDrawing` ile ekran kamera deliği korunur.

---

## 4. SQLite Veritabanı Şeması ve Kalıcılık Kuralları

Veritabanı `~/.local/share/kovan-iptv/iptv.db` konumunda `journal_mode = WAL`, `synchronous = NORMAL`, `foreign_keys = ON` ile açılır:

- **`accounts`**: Çoklu Xtream profilleri (`UNIQUE(server_url, username)`), aktif hesap bayrağı (`is_active`), bitiş tarihi, bağlantı limitleri ve `last_sync_at`.
- **`categories`**: `(account_id, kind, category_id)` birincil anahtarlı canlı/film/dizi kategorileri.
- **`live_streams` / `vod_streams` / `series_items`**: Önceden hesaplanmış Türkçe-normalleştirilmiş `search_key` sütunu ve indeksleri (`idx_*_cat`, `idx_*_search`) ile anlık filtreleme.
- **`vod_details_cache` / `series_details_cache`**: Film ve dizi detay JSON önbelleği (tekrar açıldığında sunucuya beklemeden açılır).
- **`watch_history`**: `(account_id, kind, item_id)` anahtarlı izleme geçmişi.
  - Film/dizi oynatılırken her **5 saniyede bir** ve duraklatma/durdurma/kapatma anında güncellenir.
  - `position_secs / duration_secs >= 0.92` olduğunda otomatik `completed = 1` (`✓ İZLENDİ`) işaretlenir ve "İzlemeye Devam Et" satırından düşer.
  - `parent_series_id` indeksi sayesinde bir dizinin tüm sezon/bölüm izlenme oranları tek sorguda çekilir.
- **`favorites`**: Kanal, film ve dizi favorileri.
- **`search_history`**: En son kullanılan 15 benzersiz arama terimi.
- **`settings`**: `app_settings` JSON satırı ve tek seferlik sürüm göçü anahtarları (`gpu_v2_migrated`).

---

## 5. Test Mimarisi ve Doğrulama

| Test Dosyası | Kapsam | Çalıştırma |
| --- | --- | --- |
| [`tests/xtream_quirks_test.rs`](../tests/xtream_quirks_test.rs) | Türkçe arama katlama, M3U URL ayrıştırma, kalite rozetleri (`4K`/`QHD`/`FHD`), Base64 EPG, bozuk PHP JSON ve gerçek XUI.ONE yinelenen `release_date`/`releaseDate` senaryoları. | `cargo test` |
| [`tests/db_persistence_test.rs`](../tests/db_persistence_test.rs) | Çoklu hesap otomatik oturum, 5.500 öğelik toplu yazma/okuma hızı, %92 tamamlanma eşiği, favoriler ve ayar kalıcılığı. | `cargo test` |
| [`tests/ui_headless_smoke_test.rs`](../tests/ui_headless_smoke_test.rs) | Gerçek `egui::Context::run` ile giriş ekranı, video viewport (Playing/Ended/Error), tam ekran kanal çekmecesi ve Mini Oynatıcı'nın sıfır panikle çizildiğini doğrular. | `cargo test` |
| [`tests/ui_e2e_matrix_test.rs`](../tests/ui_e2e_matrix_test.rs) | `KovanApp::update_ui` üzerinde uçtan uca UI matrisi: `60–3840 px` aralığında 7.561 genişlikte kart sınırı testi, `500–2400 px` aralığında 808 gerçek `egui` karesinde `0.0 px` kart kırpılma garantisi, tüm 7 sekme/4 sıralama/Türkçe UTF-8 (`"Yakında"`, `"202İ"`), VOD/Dizi modalları, `auto_resume`, katmanlı `Escape` ve SQLite yeniden yükleme. | `cargo test` |
| [`tests/e2e_mock_xtream_player_test.rs`](../tests/e2e_mock_xtream_player_test.rs) | Yerel HTTP Mock Xtream sunucusu + FFmpeg ile üretilmiş gerçek `.ts`, `.mp4` ve sessiz `.mp4` dosyalarıyla uçtan uca giriş, eşitleme, otomatik oturum, `NV12` kare çözme, sarma ve sessiz-akış yedeğini test eder. | `cargo test` |
| [`tests/live_verify_env.rs`](../tests/live_verify_env.rs) | İsteğe bağlı (`#[ignore]`) gerçek sunucu doğrulaması. Kimlik bilgisi repoda **asla** tutulmaz; yalnızca `KOVAN_LIVE_URL`, `KOVAN_LIVE_USER`, `KOVAN_LIVE_PASS` ortam değişkenleriyle çalıştırılır. | `KOVAN_LIVE_URL=... cargo test --test live_verify_env -- --ignored --nocapture` |
| [`android/app/src/test/java/tr/kovan/iptv/XtreamParserTest.kt`](../android/app/src/test/java/tr/kovan/iptv/XtreamParserTest.kt) | Android tarafı Türkçe arama normalleştirme, M3U ayrıştırma, kalite rozetleri, Base64 EPG, XUI.ONE çift `release_date`/`releaseDate` ve dizi/bölüm JSON birim testleri. | `cd android && gradle testDebugUnitTest` |

---

## 6. Bundan Sonraki Geliştirmeler İçin Yol Haritası ve Tarifler

Projeye yeni özellik eklemek isteyen geliştiriciler için mimariye tam uyumlu adım adım tarifler:

### 6.1 Gömülü ve Harici Altyazı Desteği (2. HTTP Bağlantısı Açmadan!)
- **Dikkat:** FFmpeg'de `-vf subtitles=http://...` kullanmak **ikinci bir HTTP bağlantısı** açar ve `max_connections = 1` kuralını bozar!
- **Doğru Yöntem:**
  1. `src/player.rs` içinde `run_single_ffmpeg_session` zaten `0:s:<idx>` altyazı izlerini `subtitle_tracks` içine topluyor.
  2. Metin altyazılar (`subrip`/`ass`/`mov_text`) için aynı FFmpeg sürecine üçüncü bir hafif çıkış olarak `-map 0:s:<idx> -f webvtt <sub_fifo>` ekleyin; Rust tarafında küçük bir WebVTT zaman/metin kuyruğu tutup `player_view.rs` içinde videonun alt kısmına `egui::Painter::text` (siyah yarı saydam arkaplanlı) ile çizin.
  3. Harici `.srt` dosyaları için dosyayı doğrudan Rust'ta ayrıştırıp `master_pts` ile eşleştirerek aynı `egui` katmanında çizin.

### 6.2 Tam Çok Günlü XMLTV EPG Rehberi (`xmltv.php`)
- `src/xtream.rs` içine `{base}/xmltv.php?username=...&password=...` indiren (gzip akışlı) bir metod ve `quick-xml` (zaten bağımlılık ağacında mevcut) ile akışsal XML ayrıştırıcı ekleyin.
- `src/db.rs` içine `epg_programs(account_id, epg_channel_id, start_ts, stop_ts, title, description)` tablosu ekleyin (`(account_id, epg_channel_id, start_ts)` indeksli).
- `src/app.rs`'te `NavTab::EpgGrid` sekmesi ile yatay zaman eksenli 24 saatlik TV rehberi çizin.

### 6.3 Canlı Yayın Kaydetme (DVR / Timeshift Kayıt)
- `max_connections = 1` kuralını korumak için kaydı ikinci bir FFmpeg ile değil, mevcut `run_single_ffmpeg_session` içindeki aynı FFmpeg sürecine `-map 0 -c copy -f mpegts <kayit.ts>` (veya `tee` muxer) eklemesiyle yapın.

### 6.4 Bağımsız M3U / M3U8 Oynatma Listesi Modu
- `Account` modeline `account_type: AccountType { Xtream, M3uUrl }` ekleyin (`src/models.rs` + `src/db.rs`).
- `#EXTINF:-1 tvg-id="..." tvg-logo="..." group-title="...",Kanal Adı` satırlarını ayrıştıran `src/m3u.rs` modülü yazıp aynı `CatalogSnapshot` yapısına dönüştürün — böylece mevcut tüm arayüz, arama, favoriler, geçmiş ve GPU oynatıcı hiç değişmeden M3U listeleriyle de çalışır!

### 6.5 Çoklu Ekran (Multi-View — 2x2 Spor Modu)
- Yalnızca `max_connections >= 2` olan hesaplarda etkinleştirin (`account.max_connections`).
- `KovanApp` içindeki tek `MediaPlayer` + `GlVideoRenderer` yerine 4 yuvalı bir dizi (`[Option<MediaPlayer>; 4]`, yalnızca seçili yuvanın sesi açık, diğerleri sessiz) kullanarak `show_video_viewport`'u 2x2 ızgarada çağırın.

### 6.6 Ebeveyn Kilidi (PIN Koruması)
- `AppSettings` içine `adult_pin_hash: Option<String>` (`sha2` ile tuzlanmış hash) ekleyin; Ayarlar ekranında `hide_adult` kapatılmak istendiğinde PIN doğrulama modalı gösterin.
