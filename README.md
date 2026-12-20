# Kovan IPTV

**Kovan IPTV**, Rust ile sıfırdan geliştirilmiş, **GPU hızlandırmalı** (NVIDIA NVDEC / Intel & AMD VAAPI + OpenGL `NV12 -> RGB` BT.709 Shader), düşük bellekli ve yerel SQLite önbellekli **Xtream Codes API** Linux masaüstü IPTV oynatıcısıdır.

Canlı TV, Filmler (VOD) ve Diziler için tek bir yerde 50/60 FPS akıcılığında, donmayan ve oturum/izleme geçmişini kalıcı olarak saklayan modern bir sinema arayüzü sunar.

---

## Öne Çıkan Özellikler

- **Tek Seferde Giriş & Anında Otomatik Oturum:** Xtream Codes bilgilerinizi (`Sunucu Adresi`, `Kullanıcı Adı`, `Şifre`) bir kez girmeniz yeterlidir. Bilgileriniz ve tüm kanal/film/dizi kataloğunuz yerel SQLite WAL veritabanında (`~/.local/share/kovan-iptv/iptv.db`) saklanır; sonraki açılışlarda şifre sormadan anında açılır. Çoklu hesap profili desteği mevcuttur.
- **M3U Linkinden Otomatik Doldurma:** Giriş ekranına `http://.../get.php?username=...&password=...` biçiminde bir M3U linki yapıştırdığınızda sunucu, kullanıcı adı ve şifre otomatik ayrıştırılır.
- **GPU Hızlandırmalı 50/60 FPS Oynatıcı:**
  - **Donanım Çözme:** NVIDIA NVDEC (`-hwaccel cuda`) ve Intel/AMD VAAPI (`/dev/dri/renderD*` satıcı algılama) otomatik seçimi; desteklenmeyen profillerde şeffaf CPU yedeği.
  - **OpenGL `NV12 -> RGB` BT.709 Shader:** Ham `NV12` kareler CPU'da renk dönüşümü ve ölçekleme yapılmadan doğrudan ekran kartında işlenir (**1440p50 canlı yayında CPU kullanımı %200'den %27.5'e — 7.3 kat düşer**).
  - **Doğal Kare Hızı:** 50 FPS spor/ulusal yayınlar, 25 FPS diziler ve 23.976/24 FPS filmler kendi doğal kare hızında oynatılır (`30 FPS` zorlaması / judder yoktur).
  - **`max_connections = 1` Dostu:** Tek FFmpeg HTTP bağlantısıyla hem görüntü/ses hem süre/kodek/ses izi bilgisi okunur; sessiz akışlarda otomatik video-only yedeği, canlı TV kopmalarında `.ts -> .m3u8` geçişi ve otomatik yeniden bağlanma bulunur.
- **Canlı TV, Filmler ve Diziler:**
  - **Canlı TV:** 3 panelli akıllı arayüz, Türkçe karakter duyarlı anlık arama (`çukur`/`cukur`, `İSTANBUL`/`istanbul`), kalite rozetleri (`4K`, `QHD`, `FHD`, `HD`, `HEVC`), Base64 çözümlü anlık **EPG Yayın Akışı**, arşiv (`Catch-up`) oynatma, tam ekranda hızlı kanal listesi (`C`) ve son kanala tek tuşla dönüş (`Backspace`).
  - **Filmler (VOD) & Diziler:** 80.000+ içerikte sıfır-klonlamalı, pencere daraltıldığında kartları asla yarıda kesmeyen piksel hassasiyetli 60 FPS sanal poster ızgarası (`src/ui/layout.rs`), sıralama (Son Eklenenler, A-Z, IMDB Puanı, Yıl), özet/oyuncu/yönetmen detay penceresi, YouTube fragman butonu, sezon sekmeleri, bölüm bazlı `✓ İZLENDİ` işareti ve **Sonraki Bölüme Geç** düğmesi.
  - **İzlemeye Devam Et & Mini Oynatıcı (PiP):** Film/dizilerde izleme konumu her 5 saniyede bir ve duraklatma/kapatma anında otomatik kaydedilir. Başka sekmelerde gezinirken video sağ alt köşede **Mini Oynatıcı** olarak çalmaya devam eder.
  - **Harici Oynatıcı Desteği:** Tek tıkla `mpv`, `vlc` veya `ffplay` üzerinde kalınan saniyeden devam ettirilebilir.

---

## Yüksek Seviye Mimari

```mermaid
flowchart LR
    API["Xtream Codes API\n(player_api.php)"] -->|"Zero-DOM RawValue\n(src/xtream.rs)"| DB["SQLite WAL\n(~/.local/share/kovan-iptv)"]
    DB -->|"Asenkron Yükleme +\nVec<usize> İndeks Önbelleği"| UI["eframe / egui\n60 FPS Koyu Sinema UI\n(src/app.rs)"]

    STREAM["Canlı TV (.ts/.m3u8)\nVOD & Dizi (.mp4/.mkv)"] -->|"Tek HTTP Bağlantısı\nFFmpeg + NVDEC / VAAPI"| DEC["Decoder Reader\n(BufferPool + 18-Kare Kuyruk)"]
    DEC -->|"Mikrosaniye Ses Saati\nA/V Presenter"| GL["OpenGL BT.709 Shader\nNV12 -> RGB (GL_R8 + GL_RG8)\n(src/ui/gl_video.rs)"]
    STREAM -->|"UNIX FIFO f32le 48kHz"| CPAL["CPAL Ses Motoru\n(ALSA / PipeWire)"]
    GL --> UI
```

---

## Sistem Gereksinimleri (Linux)

Uygulama çalışma zamanında `ffmpeg` ve sistem ses/grafik kütüphanelerini (Wayland veya X11 + OpenGL 3.1 / GLES 3.0) kullanır:

- **Arch Linux:**
  ```bash
  sudo pacman -S ffmpeg alsa-lib pkgconf
  ```
- **Ubuntu / Debian:**
  ```bash
  sudo apt install ffmpeg libasound2-dev pkg-config build-essential
  ```
- **Fedora:**
  ```bash
  sudo dnf install ffmpeg alsa-lib-devel pkgconf-pkg-config gcc
  ```

Kaynak koddan derlemek için [Rust (`rustup`)](https://rustup.rs) yeterlidir. **C-FFI OpenSSL, FFmpeg-sys veya CMake gerekmez** (TLS saf Rust `rustls/ring`, SQLite gömülü `rusqlite/bundled` kullanır).

---

## Kurulum ve Çalıştırma

### 1. Hızlı Başlatma (Önerilen)
```bash
git clone https://github.com/Serbaycam/kovan-iptv.git
cd kovan-iptv
./baslat.sh
```
`./baslat.sh`, derlenmiş `kovan-iptv` ikili dosyası yoksa otomatik olarak `cargo build --release` çalıştırıp başlatır; `target/release/kovan-iptv` daha yeniyse `kovan-iptv` dosyasını otomatik günceller ve anında açar.

### 2. Uygulama Menüsüne Ekleme (KDE / GNOME / XFCE)
```bash
./install-desktop.sh
```
Bu betik `~/.local/share/applications/kovan-iptv.desktop` kısayolunu mevcut proje klasörüne göre otomatik oluşturur.

### 3. Sistem Öz-Testi ve Geliştirici Komutları
```bash
# Derleme (Release)
cargo build --release

# FFmpeg, GPU çözücü (NVDEC/VAAPI), SQLite, Türkçe yazı tipi ve ses alt sistemi testi
./baslat.sh --self-test

# Tüm çevrimdışı birim, kalıcılık, headless UI ve Mock Xtream E2E testleri
cargo test

# Katı kod kalitesi ve biçim denetimi
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

---

## Klavye Kısayolları

| Kısayol | İşlev |
| --- | --- |
| `Boşluk` | Oynat / Duraklat |
| `F` / `F11` / Çift Tık | Tam Ekran Aç / Kapat |
| `Esc` | Katmanlı çıkış: Arama odağını bırak → Ses/Kalite veya Kanal çekmecesini kapat → Detay modalını kapat → Tam ekrandan çık → Tam sahne oynatıcıdan listeye dön |
| `←` / `→` | Film ve Dizide `-10s` / `+10s` sar |
| `Shift + ←` / `→` | Film ve Dizide `-60s` / `+60s` sar |
| `↑` / `↓` | Ses Artır / Azalt (`%0 - %150`) |
| `M` | Sesi Kapat / Aç |
| `PageUp` / `PageDown` | Sonraki / Önceki Canlı TV Kanalı |
| `Backspace` | Önceki İzlenen Kanala Dön (Recall) |
| `C` | Tam Ekranda Hızlı Kanal Listesi Çekmecesi |
| `Ctrl + F` veya `/` | Hızlı Arama Kutusuna Odaklan |

---

## Yerel Veri Konumu

Tüm kullanıcı verileri yalnızca kendi bilgisayarınızda saklanır (hiçbir dış telemetri yoktur):

- **Veritabanı:** `~/.local/share/kovan-iptv/iptv.db` (hesaplar, katalog önbelleği, izleme geçmişi, favoriler, ayarlar)
- **Afiş/Logo Disk Önbelleği:** `~/.local/share/kovan-iptv/image_cache/`
- Test veya özel konum için `KOVAN_IPTV_DATA_DIR=/ozel/dizin` ortam değişkeni kullanılabilir.

---

## Geliştirici Dokümantasyonu ve Gelecek Geliştirmeler

Bu projeyi genişletmek, mimari kararları ve sahada çözülen gerçek Xtream/GPU/FPS sorunlarını ayrıntılarıyla incelemek için:

- **[Mimari ve Geliştirici Rehberi](docs/MIMARI_VE_GELISTIRICI_REHBERI.md):** Modül haritası, GPU `NV12` shader ve A/V senkronizasyon matematiği, performans ölçümleri, XUI.ONE/Xtream JSON tuzakları, veritabanı şeması ve yeni özellik ekleme tarifleri (altyazı, XMLTV EPG, DVR kayıt, M3U modu, çoklu ekran).
- **[AGENTS.md](AGENTS.md):** Gelecekteki geliştiriciler ve yapay zeka kodlama oturumları için mimari değişmezler (invariants), yasaklı kalıplar ve doğrulama kuralları.

---

## Android Uygulaması (`android/`)

Kovan IPTV'nin Linux masaüstü uygulamasından tamamen bağımsız, yerel **Kotlin + Jetpack Compose (Material 3) + AndroidX Media3 ExoPlayer** ile geliştirilmiş 64-bit (`arm64-v8a`) Android istemcisi `android/` klasöründe yer alır (Android 8.0+ / API 26–35).

### Android Özellikleri
- **Donanım Video + FFmpeg Ses Motoru:** Android `MediaCodec` donanım video çözücü ile **Jellyfin `media3-ffmpeg-decoder` (`libffmpegJNI.so`)** entegrasyonu sayesinde MKV film ve dizilerdeki **DTS, DTS-HD MA, AC3, EAC3, TrueHD** ses izleri telefonda sessiz kalmadan oynatılır.
- **Sıfır-OOM Akışlı JSON Ayrıştırıcı:** 70.000+ film ve 6.000+ dizi içeren 24 MB+ Xtream JSON yanıtları tek seferde belleğe yüklenmeden akışla okunup yerel SQLite WAL veritabanına kaydedilir.
- **Mobil Oynatıcı Kontrolleri:** Sol kenar yukarı/aşağı parlaklık, sağ kenar ses, çift dokunuşla ±10s sarma, ekran kilidi, yatay/dikey döndürme, Android **Resim İçinde Resim (PiP)**, ses/altyazı izi seçimi, canlı kanal zapping, sonraki bölüm ve harici oynatıcıya aktarım.
- **Dikey & Yatay Adaptif Arayüz (v1.1.0):** Yatay baloncuk kategoriler yerine aramalı, öğe sayılı **dikey Kategori Listesi** (dikeyde tam yükseklik liste çekmecesi, yatayda solda sabit/gizlenebilir panel); yatay modda alt çubuk yerine sol **`NavigationRail`**, çift panelli Canlı TV/Film/Dizi tarayıcısı, yan yana detay ekranları, dinamik poster sütunları (`GridCells.Adaptive`) ve kamera deliği (`safeDrawing`) koruması.
- **Tam Özellik Eşitliği:** Tek seferde Xtream/M3U giriş, çoklu hesap, Canlı TV + Base64 EPG + Arşiv (`Catch-up`), Filmler, Diziler (`✓ İZLENDİ` rozeti ve 5 saniyede bir otomatik konum kaydı), Favoriler ve İzleme Geçmişi.

### Android APK Derleme & Telefona Kurulum
```bash
# Birim testleri + imzalı arm64-v8a Release APK derleme (JDK 21 + Android SDK 35)
cd android
gradle testDebugUnitTest assembleRelease

# USB Hata Ayıklama açıksa doğrudan telefona yükleme:
adb install -r app/build/outputs/apk/release/app-release.apk
```
Üretilen APK dosyası ayrıca USB/Quick Share/Drive ile telefona aktarılıp doğrudan dosya yöneticisinden dokunarak kurulabilir (*Bilinmeyen uygulamalara izin ver* onayından sonra).
