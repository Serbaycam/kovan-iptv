use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, Semaphore};

const MAX_TEXTURES_IN_MEMORY: usize = 360;
const MAX_CONCURRENT_DOWNLOADS: usize = 6;

#[derive(Debug, Clone, Copy)]
pub enum ImageKind {
    Logo,
    Poster,
    Backdrop,
}

impl ImageKind {
    fn max_dims(&self) -> (u32, u32) {
        match self {
            ImageKind::Logo => (160, 160),
            ImageKind::Poster => (320, 480),
            ImageKind::Backdrop => (960, 540),
        }
    }
}

struct DecodedImage {
    url: String,
    image: Option<egui::ColorImage>,
}

pub struct ImageCache {
    disk_dir: PathBuf,
    runtime: Handle,
    http: reqwest::Client,
    semaphore: Arc<Semaphore>,
    tx: mpsc::UnboundedSender<DecodedImage>,
    rx: mpsc::UnboundedReceiver<DecodedImage>,
    textures: HashMap<String, egui::TextureHandle>,
    lru_order: VecDeque<String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
}

impl ImageCache {
    pub fn new(disk_dir: PathBuf, runtime: Handle, user_agent: &str) -> Self {
        let _ = std::fs::create_dir_all(&disk_dir);
        let http = reqwest::Client::builder()
            .user_agent(if user_agent.trim().is_empty() {
                "VLC/3.0.20 LibVLC/3.0.20"
            } else {
                user_agent
            })
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            disk_dir,
            runtime,
            http,
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS)),
            tx,
            rx,
            textures: HashMap::new(),
            lru_order: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
        }
    }

    /// Uploads any newly decoded background images into `egui` GPU textures.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut uploaded_any = false;
        // Upload up to 16 images per frame to keep UI locked at 60 FPS
        for _ in 0..16 {
            let Ok(item) = self.rx.try_recv() else {
                break;
            };
            self.in_flight.remove(&item.url);
            if let Some(color_img) = item.image {
                let tex = ctx.load_texture(
                    format!("img:{}", hash_url(&item.url)),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                self.insert_texture(item.url, tex);
                uploaded_any = true;
            } else {
                self.failed.insert(item.url);
            }
        }
        if uploaded_any {
            ctx.request_repaint();
        }
    }

    pub fn get_or_request(
        &mut self,
        ctx: &egui::Context,
        url: &str,
        kind: ImageKind,
    ) -> Option<egui::TextureId> {
        let trimmed = url.trim();
        if trimmed.is_empty()
            || (!trimmed.starts_with("http://") && !trimmed.starts_with("https://"))
        {
            return None;
        }
        if let Some(tex) = self.textures.get(trimmed) {
            return Some(tex.id());
        }
        if self.failed.contains(trimmed) || self.in_flight.contains(trimmed) {
            return None;
        }

        self.in_flight.insert(trimmed.to_string());
        let url_owned = trimmed.to_string();
        let disk_path = self.disk_dir.join(hash_url(trimmed));
        let http = self.http.clone();
        let sem = Arc::clone(&self.semaphore);
        let tx = self.tx.clone();
        let ctx_cl = ctx.clone();

        self.runtime.spawn(async move {
            let _permit = match sem.acquire().await {
                Ok(p) => p,
                Err(_) => return,
            };

            // 1. Check disk cache first
            let bytes = match tokio::fs::read(&disk_path).await {
                Ok(b) if !b.is_empty() => Some(b),
                _ => match http.get(&url_owned).send().await {
                    Ok(resp) if resp.status().is_success() => match resp.bytes().await {
                        Ok(b) if !b.is_empty() && b.len() <= 8 * 1024 * 1024 => {
                            let vec = b.to_vec();
                            let _ = tokio::fs::write(&disk_path, &vec).await;
                            Some(vec)
                        }
                        _ => None,
                    },
                    _ => None,
                },
            };

            let decoded = match bytes {
                Some(data) => {
                    let (max_w, max_h) = kind.max_dims();
                    tokio::task::spawn_blocking(move || decode_and_resize(&data, max_w, max_h))
                        .await
                        .ok()
                        .flatten()
                }
                None => None,
            };

            let _ = tx.send(DecodedImage {
                url: url_owned,
                image: decoded,
            });
            ctx_cl.request_repaint();
        });

        None
    }

    fn insert_texture(&mut self, url: String, tex: egui::TextureHandle) {
        if let std::collections::hash_map::Entry::Occupied(mut e) = self.textures.entry(url.clone())
        {
            let _ = e.insert(tex);
            return;
        }
        while self.textures.len() >= MAX_TEXTURES_IN_MEMORY {
            if let Some(oldest) = self.lru_order.pop_front() {
                self.textures.remove(&oldest);
            } else {
                break;
            }
        }
        self.lru_order.push_back(url.clone());
        self.textures.insert(url, tex);
    }

    pub fn clear_disk_cache(&mut self) -> usize {
        self.textures.clear();
        self.lru_order.clear();
        self.failed.clear();
        let mut removed = 0;
        if let Ok(entries) = std::fs::read_dir(&self.disk_dir) {
            for entry in entries.flatten() {
                if std::fs::remove_file(entry.path()).is_ok() {
                    removed += 1;
                }
            }
        }
        removed
    }

    pub fn disk_cache_size_mb(&self) -> f64 {
        let mut total: u64 = 0;
        if let Ok(entries) = std::fs::read_dir(&self.disk_dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            }
        }
        (total as f64) / (1024.0 * 1024.0)
    }
}

fn hash_url(url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    hex::encode(hasher.finalize())
}

fn decode_and_resize(data: &[u8], max_w: u32, max_h: u32) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(data).ok()?;
    let resized = if img.width() > max_w || img.height() > max_h {
        img.thumbnail(max_w, max_h)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}
