use crate::models::{ContentKind, HwAccelMode, Nv12Frame, ResolutionPreset};
use crate::util::parse_duration_secs;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::ffi::CString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const FFMPEG_AUDIO_RATE: u32 = 48_000;
const FFMPEG_AUDIO_CHANNELS: usize = 2;
/// Max buffered f32 audio samples (~4 seconds stereo 48kHz)
const MAX_AUDIO_BUFFER_SAMPLES: usize = (FFMPEG_AUDIO_RATE as usize) * FFMPEG_AUDIO_CHANNELS * 4;
/// Bounded pre-decoded NV12 frame queue capacity (absorbs HTTP/decoder jitter)
const FRAME_QUEUE_CAPACITY: usize = 18;
/// Initial pre-buffer before starting playback clock (e.g. 60ms @ 50fps)
const INITIAL_PREBUFFER_FRAMES: usize = 3;
/// Max recycled NV12 buffers kept in pool
const BUFFER_POOL_CAPACITY: usize = 24;

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);
static GLOBAL_FRAME_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct PlayRequest {
    pub kind: ContentKind,
    pub item_id: i64,
    pub parent_series_id: Option<i64>,
    pub season_num: Option<u32>,
    pub episode_num: Option<u32>,
    pub title: String,
    pub subtitle: String,
    pub poster_url: String,
    pub url: String,
    pub fallback_url: Option<String>,
    pub container_ext: String,
    pub start_secs: f64,
    pub known_duration_secs: f64,
    pub audio_track_index: usize,
    pub subtitle_track_index: Option<usize>,
    pub resolution: ResolutionPreset,
    pub hwaccel: HwAccelMode,
    pub user_agent: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrack {
    pub index: usize,
    pub stream_spec: String,
    pub lang: String,
    pub label: String,
    pub codec: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackStatus {
    Idle,
    Connecting,
    Buffering,
    Playing,
    Paused,
    Reconnecting { attempt: u32, max: u32 },
    Ended,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct PlayerSnapshot {
    pub status: PlaybackStatus,
    pub request: Option<PlayRequest>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub video_info: String,
    pub decoder_info: String,
    pub stream_fps: f64,
    pub audio_tracks: Vec<MediaTrack>,
    pub subtitle_tracks: Vec<MediaTrack>,
    pub active_audio_track: usize,
    pub active_subtitle_track: Option<usize>,
    pub volume: f32,
    pub muted: bool,
    pub frame_seq: u64,
    pub latest_frame: Option<Arc<Nv12Frame>>,
    pub audio_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GpuBackend {
    Nvdec,
    Vaapi(String),
    Software,
}

impl GpuBackend {
    fn label(&self) -> &'static str {
        match self {
            GpuBackend::Nvdec => "GPU • NVDEC",
            GpuBackend::Vaapi(_) => "GPU • VAAPI",
            GpuBackend::Software => "CPU",
        }
    }
}

/// Scans `/sys/class/drm/renderD*` for an Intel (`0x8086`) or AMD (`0x1002`) VAAPI render node,
/// skipping NVIDIA (`0x10de`) nodes which fail libva initialization.
pub fn detect_vaapi_render_node() -> Option<String> {
    let entries = std::fs::read_dir("/sys/class/drm").ok()?;
    let mut candidates: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("renderD") {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    candidates.sort();

    for name in candidates {
        let vendor_path = format!("/sys/class/drm/{name}/device/vendor");
        if let Ok(vendor) = std::fs::read_to_string(&vendor_path) {
            let v = vendor.trim().to_ascii_lowercase();
            if v == "0x8086" || v == "0x1002" {
                let dev_path = format!("/dev/dri/{name}");
                if Path::new(&dev_path).exists() {
                    return Some(dev_path);
                }
            }
        }
    }
    None
}

pub fn has_nvidia_gpu() -> bool {
    Path::new("/dev/nvidia0").exists()
}

fn build_backend_chain(mode: HwAccelMode) -> Vec<GpuBackend> {
    let mut chain = Vec::new();
    match mode {
        HwAccelMode::Auto => {
            if has_nvidia_gpu() {
                chain.push(GpuBackend::Nvdec);
            }
            if let Some(node) = detect_vaapi_render_node() {
                chain.push(GpuBackend::Vaapi(node));
            }
            chain.push(GpuBackend::Software);
        }
        HwAccelMode::Nvdec => {
            chain.push(GpuBackend::Nvdec);
            chain.push(GpuBackend::Software);
        }
        HwAccelMode::Vaapi => {
            if let Some(node) = detect_vaapi_render_node() {
                chain.push(GpuBackend::Vaapi(node));
            }
            chain.push(GpuBackend::Software);
        }
        HwAccelMode::None => {
            chain.push(GpuBackend::Software);
        }
    }
    chain
}

struct SharedState {
    status: PlaybackStatus,
    request: Option<PlayRequest>,
    position_secs: f64,
    duration_secs: f64,
    video_info: String,
    decoder_info: String,
    stream_fps: f64,
    audio_tracks: Vec<MediaTrack>,
    subtitle_tracks: Vec<MediaTrack>,
    active_audio_track: usize,
    active_subtitle_track: Option<usize>,
    frame_seq: u64,
    latest_frame: Option<Arc<Nv12Frame>>,
}

impl Default for SharedState {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Idle,
            request: None,
            position_secs: 0.0,
            duration_secs: 0.0,
            video_info: String::new(),
            decoder_info: String::new(),
            stream_fps: 0.0,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            active_audio_track: 0,
            active_subtitle_track: None,
            frame_seq: 0,
            latest_frame: None,
        }
    }
}

struct AudioShared {
    ring: Mutex<VecDeque<f32>>,
    /// Volume stored as f32 bits (`0.0..=1.5`)
    volume_bits: AtomicU32,
    muted: AtomicBool,
    paused: AtomicBool,
    /// Total source 48kHz stereo frames consumed by audio sink for the current session
    frames_played: AtomicU64,
    audio_active_in_stream: AtomicBool,
    /// Monotonic epoch and timestamp of last CPAL callback for smooth sub-callback interpolation
    epoch: Instant,
    last_cb_ns: AtomicU64,
}

impl AudioShared {
    fn new(volume: f32, muted: bool) -> Self {
        Self {
            ring: Mutex::new(VecDeque::with_capacity(48_000 * 2)),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.5).to_bits()),
            muted: AtomicBool::new(muted),
            paused: AtomicBool::new(false),
            frames_played: AtomicU64::new(0),
            audio_active_in_stream: AtomicBool::new(false),
            epoch: Instant::now(),
            last_cb_ns: AtomicU64::new(0),
        }
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    fn set_volume(&self, vol: f32) {
        self.volume_bits
            .store(vol.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
    }

    fn reset_buffer(&self) {
        if let Ok(mut q) = self.ring.lock() {
            q.clear();
        }
        self.frames_played.store(0, Ordering::SeqCst);
        self.last_cb_ns.store(0, Ordering::SeqCst);
        self.audio_active_in_stream.store(false, Ordering::SeqCst);
    }
}

struct AudioSink {
    _stream: Option<cpal::Stream>,
    available: bool,
}

impl AudioSink {
    fn try_open(shared: Arc<AudioShared>) -> Self {
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            tracing::warn!("Ses çıkış aygıtı bulunamadı; sessiz zamanlayıcı moduna geçiliyor.");
            return Self {
                _stream: None,
                available: false,
            };
        };

        let chosen_config = Self::pick_config(&device);
        let Some((stream_config, sample_format)) = chosen_config else {
            tracing::warn!("Desteklenen ses yapılandırması bulunamadı.");
            return Self {
                _stream: None,
                available: false,
            };
        };

        let out_rate = stream_config.sample_rate.0 as f64;
        let out_channels = stream_config.channels as usize;
        let step_ratio = (FFMPEG_AUDIO_RATE as f64) / out_rate.max(8000.0);

        let err_fn = |err| tracing::warn!("CPAL ses akışı hatası: {err}");

        let stream_res = match sample_format {
            cpal::SampleFormat::F32 => {
                let mut frac_pos: f64 = 0.0;
                let mut cur_l: f32 = 0.0;
                let mut cur_r: f32 = 0.0;
                let mut next_l: f32 = 0.0;
                let mut next_r: f32 = 0.0;
                let mut primed = false;

                device.build_output_stream(
                    &stream_config,
                    move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                        fill_audio_f32(
                            data,
                            out_channels,
                            step_ratio,
                            &shared,
                            &mut frac_pos,
                            &mut cur_l,
                            &mut cur_r,
                            &mut next_l,
                            &mut next_r,
                            &mut primed,
                        );
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::I16 => {
                let mut frac_pos: f64 = 0.0;
                let mut cur_l: f32 = 0.0;
                let mut cur_r: f32 = 0.0;
                let mut next_l: f32 = 0.0;
                let mut next_r: f32 = 0.0;
                let mut primed = false;

                device.build_output_stream(
                    &stream_config,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        let mut tmp = vec![0.0f32; data.len()];
                        fill_audio_f32(
                            &mut tmp,
                            out_channels,
                            step_ratio,
                            &shared,
                            &mut frac_pos,
                            &mut cur_l,
                            &mut cur_r,
                            &mut next_l,
                            &mut next_r,
                            &mut primed,
                        );
                        for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                            *dst = (src.clamp(-1.0, 1.0) * 32767.0) as i16;
                        }
                    },
                    err_fn,
                    None,
                )
            }
            cpal::SampleFormat::U16 => {
                let mut frac_pos: f64 = 0.0;
                let mut cur_l: f32 = 0.0;
                let mut cur_r: f32 = 0.0;
                let mut next_l: f32 = 0.0;
                let mut next_r: f32 = 0.0;
                let mut primed = false;

                device.build_output_stream(
                    &stream_config,
                    move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
                        let mut tmp = vec![0.0f32; data.len()];
                        fill_audio_f32(
                            &mut tmp,
                            out_channels,
                            step_ratio,
                            &shared,
                            &mut frac_pos,
                            &mut cur_l,
                            &mut cur_r,
                            &mut next_l,
                            &mut next_r,
                            &mut primed,
                        );
                        for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                            *dst = ((src.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0) as u16;
                        }
                    },
                    err_fn,
                    None,
                )
            }
            _ => {
                return Self {
                    _stream: None,
                    available: false,
                };
            }
        };

        match stream_res {
            Ok(stream) => {
                if let Err(e) = stream.play() {
                    tracing::warn!("CPAL ses akışı başlatılamadı: {e}");
                    return Self {
                        _stream: None,
                        available: false,
                    };
                }
                tracing::info!(
                    "CPAL ses motoru hazır ({} Hz, {} kanal)",
                    stream_config.sample_rate.0,
                    stream_config.channels
                );
                Self {
                    _stream: Some(stream),
                    available: true,
                }
            }
            Err(e) => {
                tracing::warn!("CPAL ses çıkışı açılamadı: {e}");
                Self {
                    _stream: None,
                    available: false,
                }
            }
        }
    }

    fn pick_config(device: &cpal::Device) -> Option<(cpal::StreamConfig, cpal::SampleFormat)> {
        if let Ok(mut ranges) = device.supported_output_configs() {
            if let Some(cfg) = ranges.find(|r| {
                r.channels() == 2
                    && r.sample_format() == cpal::SampleFormat::F32
                    && r.min_sample_rate().0 <= FFMPEG_AUDIO_RATE
                    && r.max_sample_rate().0 >= FFMPEG_AUDIO_RATE
            }) {
                return Some((
                    cfg.with_sample_rate(cpal::SampleRate(FFMPEG_AUDIO_RATE))
                        .into(),
                    cpal::SampleFormat::F32,
                ));
            }
        }
        let default = device.default_output_config().ok()?;
        let fmt = default.sample_format();
        Some((default.into(), fmt))
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_audio_f32(
    data: &mut [f32],
    out_channels: usize,
    step_ratio: f64,
    shared: &AudioShared,
    frac_pos: &mut f64,
    cur_l: &mut f32,
    cur_r: &mut f32,
    next_l: &mut f32,
    next_r: &mut f32,
    primed: &mut bool,
) {
    if shared.paused.load(Ordering::Relaxed)
        || !shared.audio_active_in_stream.load(Ordering::Relaxed)
    {
        data.fill(0.0);
        return;
    }

    let muted = shared.muted.load(Ordering::Relaxed);
    let gain = if muted { 0.0 } else { shared.volume() };
    let Ok(mut q) = shared.ring.try_lock() else {
        data.fill(0.0);
        return;
    };

    if q.len() < 4 {
        data.fill(0.0);
        return;
    }

    let mut consumed_src_frames: u64 = 0;

    if !*primed && q.len() >= 4 {
        *cur_l = q.pop_front().unwrap_or(0.0);
        *cur_r = q.pop_front().unwrap_or(0.0);
        *next_l = q.pop_front().unwrap_or(0.0);
        *next_r = q.pop_front().unwrap_or(0.0);
        consumed_src_frames += 2;
        *frac_pos = 0.0;
        *primed = true;
    }

    let out_ch = out_channels.max(1);
    for frame in data.chunks_exact_mut(out_ch) {
        while *frac_pos >= 1.0 {
            if q.len() >= 2 {
                *cur_l = *next_l;
                *cur_r = *next_r;
                *next_l = q.pop_front().unwrap_or(0.0);
                *next_r = q.pop_front().unwrap_or(0.0);
                consumed_src_frames += 1;
                *frac_pos -= 1.0;
            } else {
                *cur_l = 0.0;
                *cur_r = 0.0;
                *next_l = 0.0;
                *next_r = 0.0;
                *primed = false;
                break;
            }
        }

        let t = (*frac_pos as f32).clamp(0.0, 1.0);
        let l = ((*cur_l + (*next_l - *cur_l) * t) * gain).clamp(-1.0, 1.0);
        let r = ((*cur_r + (*next_r - *cur_r) * t) * gain).clamp(-1.0, 1.0);

        if out_ch == 1 {
            frame[0] = (l + r) * 0.5;
        } else {
            frame[0] = l;
            frame[1] = r;
            for extra in frame.iter_mut().skip(2) {
                *extra = 0.0;
            }
        }

        *frac_pos += step_ratio;
    }

    if consumed_src_frames > 0 {
        shared
            .frames_played
            .fetch_add(consumed_src_frames, Ordering::Relaxed);
        let now_ns = shared.epoch.elapsed().as_nanos() as u64;
        shared.last_cb_ns.store(now_ns, Ordering::Relaxed);
    }
}

// ============================================================================
// Decoupled BufferPool, OutputFormatLatch & FrameQueue
// ============================================================================

struct BufferPool {
    buffers: Mutex<Vec<Vec<u8>>>,
    frame_len: usize,
}

impl BufferPool {
    fn new(frame_len: usize) -> Self {
        Self {
            buffers: Mutex::new(Vec::with_capacity(BUFFER_POOL_CAPACITY)),
            frame_len,
        }
    }

    fn acquire(&self) -> Vec<u8> {
        if let Ok(mut pool) = self.buffers.lock() {
            if let Some(mut buf) = pool.pop() {
                if buf.len() != self.frame_len {
                    buf.resize(self.frame_len, 0);
                }
                return buf;
            }
        }
        vec![0u8; self.frame_len]
    }

    fn recycle_arc(&self, frame: Arc<Nv12Frame>) {
        if let Ok(owned) = Arc::try_unwrap(frame) {
            if owned.data.len() == self.frame_len {
                if let Ok(mut pool) = self.buffers.lock() {
                    if pool.len() < BUFFER_POOL_CAPACITY {
                        pool.push(owned.data);
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OutputVideoFormat {
    width: u32,
    height: u32,
    fps: f64,
}

struct OutputFormatLatch {
    state: Mutex<(Option<OutputVideoFormat>, bool)>,
    cv: Condvar,
}

impl OutputFormatLatch {
    fn new() -> Self {
        Self {
            state: Mutex::new((None, false)),
            cv: Condvar::new(),
        }
    }

    fn publish(&self, fmt: OutputVideoFormat) {
        let mut g = self.state.lock().unwrap();
        if g.0.is_none() {
            g.0 = Some(fmt);
            self.cv.notify_all();
        }
    }

    fn mark_closed(&self) {
        let mut g = self.state.lock().unwrap();
        g.1 = true;
        self.cv.notify_all();
    }

    fn wait_cancellable(&self, cancel: &AtomicBool) -> Option<OutputVideoFormat> {
        let mut g = self.state.lock().unwrap();
        loop {
            if let Some(fmt) = g.0 {
                return Some(fmt);
            }
            if g.1 || cancel.load(Ordering::SeqCst) {
                return None;
            }
            let (guard, _) = self.cv.wait_timeout(g, Duration::from_millis(20)).unwrap();
            g = guard;
        }
    }
}

struct FrameQueueInner {
    queue: VecDeque<Arc<Nv12Frame>>,
    eof: bool,
}

struct FrameQueue {
    inner: Mutex<FrameQueueInner>,
    not_empty: Condvar,
    not_full: Condvar,
}

impl FrameQueue {
    fn new() -> Self {
        Self {
            inner: Mutex::new(FrameQueueInner {
                queue: VecDeque::with_capacity(FRAME_QUEUE_CAPACITY),
                eof: false,
            }),
            not_empty: Condvar::new(),
            not_full: Condvar::new(),
        }
    }

    fn push(&self, frame: Arc<Nv12Frame>, cancel: &AtomicBool) -> bool {
        let mut g = self.inner.lock().unwrap();
        while g.queue.len() >= FRAME_QUEUE_CAPACITY && !cancel.load(Ordering::SeqCst) {
            let (guard, _) = self
                .not_full
                .wait_timeout(g, Duration::from_millis(15))
                .unwrap();
            g = guard;
        }
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        g.queue.push_back(frame);
        self.not_empty.notify_one();
        true
    }

    fn mark_eof(&self) {
        let mut g = self.inner.lock().unwrap();
        g.eof = true;
        self.not_empty.notify_all();
        self.not_full.notify_all();
    }
}

struct ActiveSession {
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    child_pid: Arc<AtomicU32>,
    worker: Option<JoinHandle<()>>,
}

impl ActiveSession {
    fn stop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        let pid = self.child_pid.load(Ordering::SeqCst);
        if pid > 0 {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGCONT);
                libc::kill(pid as libc::pid_t, libc::SIGKILL);
            }
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

pub struct MediaPlayer {
    state: Arc<Mutex<SharedState>>,
    audio_shared: Arc<AudioShared>,
    audio_sink: AudioSink,
    session: Option<ActiveSession>,
    repaint_ctx: Option<egui::Context>,
}

impl MediaPlayer {
    pub fn new(initial_volume: f32, initial_muted: bool) -> Self {
        let audio_shared = Arc::new(AudioShared::new(initial_volume, initial_muted));
        let audio_sink = AudioSink::try_open(Arc::clone(&audio_shared));
        Self {
            state: Arc::new(Mutex::new(SharedState::default())),
            audio_shared,
            audio_sink,
            session: None,
            repaint_ctx: None,
        }
    }

    pub fn set_repaint_ctx(&mut self, ctx: egui::Context) {
        self.repaint_ctx = Some(ctx);
    }

    pub fn audio_available(&self) -> bool {
        self.audio_sink.available
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.audio_shared.set_volume(volume);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.audio_shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        let s = self.state.lock().unwrap();
        PlayerSnapshot {
            status: s.status.clone(),
            request: s.request.clone(),
            position_secs: s.position_secs,
            duration_secs: s.duration_secs,
            video_info: s.video_info.clone(),
            decoder_info: s.decoder_info.clone(),
            stream_fps: s.stream_fps,
            audio_tracks: s.audio_tracks.clone(),
            subtitle_tracks: s.subtitle_tracks.clone(),
            active_audio_track: s.active_audio_track,
            active_subtitle_track: s.active_subtitle_track,
            volume: self.audio_shared.volume(),
            muted: self.audio_shared.muted.load(Ordering::Relaxed),
            frame_seq: s.frame_seq,
            latest_frame: s.latest_frame.clone(),
            audio_available: self.audio_sink.available,
        }
    }

    pub fn play(&mut self, req: PlayRequest) {
        self.stop_internal(false);

        {
            let mut s = self.state.lock().unwrap();
            s.status = PlaybackStatus::Connecting;
            s.request = Some(req.clone());
            s.position_secs = req.start_secs.max(0.0);
            s.duration_secs = req.known_duration_secs.max(0.0);
            s.video_info.clear();
            s.decoder_info.clear();
            s.stream_fps = 0.0;
            s.audio_tracks.clear();
            s.subtitle_tracks.clear();
            s.active_audio_track = req.audio_track_index;
            s.active_subtitle_track = req.subtitle_track_index;
        }

        self.audio_shared.paused.store(false, Ordering::SeqCst);
        self.audio_shared.reset_buffer();

        let cancel = Arc::new(AtomicBool::new(false));
        let paused = Arc::new(AtomicBool::new(false));
        let child_pid = Arc::new(AtomicU32::new(0));

        let state = Arc::clone(&self.state);
        let audio_shared = Arc::clone(&self.audio_shared);
        let audio_available = self.audio_sink.available;
        let cancel_cl = Arc::clone(&cancel);
        let paused_cl = Arc::clone(&paused);
        let pid_cl = Arc::clone(&child_pid);
        let ctx_cl = self.repaint_ctx.clone();

        let worker = thread::Builder::new()
            .name("kovan-player-supervisor".to_string())
            .spawn(move || {
                run_playback_supervisor(
                    req,
                    state,
                    audio_shared,
                    audio_available,
                    cancel_cl,
                    paused_cl,
                    pid_cl,
                    ctx_cl,
                );
            })
            .ok();

        self.session = Some(ActiveSession {
            cancel,
            paused,
            child_pid,
            worker,
        });

        if let Some(ctx) = &self.repaint_ctx {
            ctx.request_repaint();
        }
    }

    pub fn stop(&mut self) {
        self.stop_internal(true);
    }

    fn stop_internal(&mut self, reset_state: bool) {
        if let Some(mut sess) = self.session.take() {
            sess.stop();
        }
        self.audio_shared.paused.store(false, Ordering::SeqCst);
        self.audio_shared.reset_buffer();

        if reset_state {
            let mut s = self.state.lock().unwrap();
            s.status = PlaybackStatus::Idle;
            s.request = None;
            s.position_secs = 0.0;
            s.duration_secs = 0.0;
            s.video_info.clear();
            s.decoder_info.clear();
            s.stream_fps = 0.0;
            s.audio_tracks.clear();
            s.subtitle_tracks.clear();
            s.latest_frame = None;
            s.frame_seq = s.frame_seq.wrapping_add(1);
        }
    }

    pub fn toggle_pause(&mut self) {
        let Some(sess) = &self.session else {
            return;
        };
        let was_paused = sess.paused.load(Ordering::SeqCst);
        let now_paused = !was_paused;
        sess.paused.store(now_paused, Ordering::SeqCst);
        self.audio_shared.paused.store(now_paused, Ordering::SeqCst);

        let pid = sess.child_pid.load(Ordering::SeqCst);
        if pid > 0 {
            unsafe {
                libc::kill(
                    pid as libc::pid_t,
                    if now_paused {
                        libc::SIGSTOP
                    } else {
                        libc::SIGCONT
                    },
                );
            }
        }

        let mut s = self.state.lock().unwrap();
        if now_paused && s.status == PlaybackStatus::Playing {
            s.status = PlaybackStatus::Paused;
        } else if !now_paused && s.status == PlaybackStatus::Paused {
            s.status = PlaybackStatus::Playing;
        }
        if let Some(ctx) = &self.repaint_ctx {
            ctx.request_repaint();
        }
    }

    pub fn seek_to(&mut self, target_secs: f64) {
        let next_req = {
            let s = self.state.lock().unwrap();
            let Some(mut req) = s.request.clone() else {
                return;
            };
            if req.kind == ContentKind::Live {
                return;
            }
            let max_dur = if s.duration_secs > 2.0 {
                s.duration_secs - 1.0
            } else {
                f64::MAX
            };
            req.start_secs = target_secs.clamp(0.0, max_dur);
            req.known_duration_secs = s.duration_secs.max(req.known_duration_secs);
            req
        };
        self.play(next_req);
    }

    pub fn seek_relative(&mut self, delta_secs: f64) {
        let pos = self.state.lock().unwrap().position_secs;
        self.seek_to(pos + delta_secs);
    }

    pub fn select_audio_track(&mut self, track_idx: usize) {
        let next_req = {
            let s = self.state.lock().unwrap();
            let Some(mut req) = s.request.clone() else {
                return;
            };
            req.audio_track_index = track_idx;
            if req.kind != ContentKind::Live {
                req.start_secs = s.position_secs.max(0.0);
                req.known_duration_secs = s.duration_secs.max(req.known_duration_secs);
            }
            req
        };
        self.play(next_req);
    }

    pub fn select_subtitle_track(&mut self, track_idx: Option<usize>) {
        let next_req = {
            let s = self.state.lock().unwrap();
            let Some(mut req) = s.request.clone() else {
                return;
            };
            req.subtitle_track_index = track_idx;
            if req.kind != ContentKind::Live {
                req.start_secs = s.position_secs.max(0.0);
                req.known_duration_secs = s.duration_secs.max(req.known_duration_secs);
            }
            req
        };
        self.play(next_req);
    }

    pub fn change_resolution(&mut self, preset: ResolutionPreset) {
        let next_req = {
            let s = self.state.lock().unwrap();
            let Some(mut req) = s.request.clone() else {
                return;
            };
            req.resolution = preset;
            if req.kind != ContentKind::Live {
                req.start_secs = s.position_secs.max(0.0);
                req.known_duration_secs = s.duration_secs.max(req.known_duration_secs);
            }
            req
        };
        self.play(next_req);
    }

    pub fn retry(&mut self) {
        let next_req = {
            let s = self.state.lock().unwrap();
            let Some(mut req) = s.request.clone() else {
                return;
            };
            if req.kind != ContentKind::Live {
                req.start_secs = s.position_secs.max(0.0);
            }
            req
        };
        self.play(next_req);
    }
}

impl Drop for MediaPlayer {
    fn drop(&mut self) {
        self.stop_internal(false);
    }
}

enum SingleRunOutcome {
    Cancelled,
    EndedCleanly,
    NoAudioStream,
    Failed {
        produced_frames: bool,
        reason: String,
    },
}

#[allow(clippy::too_many_arguments)]
fn run_playback_supervisor(
    mut req: PlayRequest,
    state: Arc<Mutex<SharedState>>,
    audio_shared: Arc<AudioShared>,
    audio_available: bool,
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    child_pid: Arc<AtomicU32>,
    ctx: Option<egui::Context>,
) {
    let backends = build_backend_chain(req.hwaccel);
    let mut backend_idx: usize = 0;
    let mut with_audio = true;
    let mut used_fallback_url = false;
    let mut live_reconnect_attempts: u32 = 0;
    const MAX_LIVE_RECONNECTS: u32 = 5;

    loop {
        if cancel.load(Ordering::SeqCst) {
            return;
        }

        let backend = &backends[backend_idx.min(backends.len() - 1)];
        {
            let mut s = state.lock().unwrap();
            s.decoder_info = backend.label().to_string();
        }

        let outcome = run_single_ffmpeg_session(
            &req,
            backend,
            with_audio,
            &state,
            &audio_shared,
            audio_available,
            &cancel,
            &paused,
            &child_pid,
            ctx.as_ref(),
        );

        match outcome {
            SingleRunOutcome::Cancelled => return,
            SingleRunOutcome::EndedCleanly => {
                if req.kind == ContentKind::Live && live_reconnect_attempts < MAX_LIVE_RECONNECTS {
                    live_reconnect_attempts += 1;
                    set_status(
                        &state,
                        PlaybackStatus::Reconnecting {
                            attempt: live_reconnect_attempts,
                            max: MAX_LIVE_RECONNECTS,
                        },
                        ctx.as_ref(),
                    );
                    if sleep_cancellable(
                        Duration::from_secs(live_reconnect_attempts.min(4) as u64),
                        &cancel,
                    ) {
                        return;
                    }
                    continue;
                }
                set_status(&state, PlaybackStatus::Ended, ctx.as_ref());
                return;
            }
            SingleRunOutcome::NoAudioStream => {
                if with_audio {
                    tracing::info!(
                        "Akışta ses izi bulunamadı; sessiz (yalnızca video) moda geçiliyor."
                    );
                    with_audio = false;
                    continue;
                }
                set_status(
                    &state,
                    PlaybackStatus::Error("Akışta görüntü bulunamadı.".to_string()),
                    ctx.as_ref(),
                );
                return;
            }
            SingleRunOutcome::Failed {
                produced_frames,
                reason,
            } => {
                // Step down hardware backend chain if failed before producing any frames
                if !produced_frames && backend_idx + 1 < backends.len() {
                    tracing::info!(
                        "{} başlatılamadı, sonraki çözücüye geçiliyor ({})",
                        backend.label(),
                        backends[backend_idx + 1].label()
                    );
                    backend_idx += 1;
                    continue;
                }

                // If Live TV `.ts` failed before producing any frames, auto-fallback to `.m3u8`
                if req.kind == ContentKind::Live && !produced_frames && !used_fallback_url {
                    if let Some(fb) = req.fallback_url.clone() {
                        tracing::info!(
                            "Birincil canlı yayın akışı açılamadı, alternatif formata geçiliyor: {fb}"
                        );
                        req.url = fb;
                        used_fallback_url = true;
                        backend_idx = 0;
                        with_audio = true;
                        set_status(&state, PlaybackStatus::Connecting, ctx.as_ref());
                        continue;
                    }
                }

                // Auto-reconnect live TV on mid-stream disconnect
                if req.kind == ContentKind::Live
                    && produced_frames
                    && live_reconnect_attempts < MAX_LIVE_RECONNECTS
                {
                    live_reconnect_attempts += 1;
                    set_status(
                        &state,
                        PlaybackStatus::Reconnecting {
                            attempt: live_reconnect_attempts,
                            max: MAX_LIVE_RECONNECTS,
                        },
                        ctx.as_ref(),
                    );
                    let wait_secs = (live_reconnect_attempts as u64).min(5);
                    if sleep_cancellable(Duration::from_secs(wait_secs), &cancel) {
                        return;
                    }
                    continue;
                }

                let friendly = if reason.trim().is_empty() {
                    "Yayın açılamadı. Sunucu bağlantısını veya kanal durumunu kontrol edin."
                        .to_string()
                } else {
                    format!("Yayın hatası: {reason}")
                };
                set_status(&state, PlaybackStatus::Error(friendly), ctx.as_ref());
                return;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_single_ffmpeg_session(
    req: &PlayRequest,
    backend: &GpuBackend,
    with_audio: bool,
    state: &Arc<Mutex<SharedState>>,
    audio_shared: &Arc<AudioShared>,
    audio_available: bool,
    cancel: &Arc<AtomicBool>,
    paused: &Arc<AtomicBool>,
    child_pid: &Arc<AtomicU32>,
    ctx: Option<&egui::Context>,
) -> SingleRunOutcome {
    let seq = SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
    let fifo_path = if with_audio {
        let p = std::env::temp_dir().join(format!("kovan_iptv_{}_{}.pcm", std::process::id(), seq));
        let _ = std::fs::remove_file(&p);
        if create_fifo(&p).is_err() {
            return SingleRunOutcome::Failed {
                produced_frames: false,
                reason: "Geçici ses kanalı (FIFO) oluşturulamadı".to_string(),
            };
        }
        Some(p)
    } else {
        None
    };

    audio_shared.reset_buffer();

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "info", "-nostdin"]);

    let is_http = req.url.starts_with("http://") || req.url.starts_with("https://");
    if is_http {
        cmd.args([
            "-reconnect",
            "1",
            "-reconnect_at_eof",
            "0",
            "-reconnect_delay_max",
            "5",
            "-rw_timeout",
            "15000000",
            "-user_agent",
            if req.user_agent.trim().is_empty() {
                "VLC/3.0.20 LibVLC/3.0.20"
            } else {
                req.user_agent.trim()
            },
        ]);
        // Only pass -reconnect_streamed for Live TV! Passing it on VOD disables HTTP Range seeking!
        if req.kind == ContentKind::Live {
            cmd.args(["-reconnect_streamed", "1"]);
        }
    }

    if req.kind == ContentKind::Live {
        cmd.args([
            "-fflags",
            "+genpts+discardcorrupt",
            "-probesize",
            "2500000",
            "-analyzeduration",
            "2500000",
        ]);
    } else if req.start_secs > 0.5 {
        cmd.args(["-ss", &format!("{:.3}", req.start_secs)]);
    }

    match backend {
        GpuBackend::Nvdec => {
            cmd.args(["-hwaccel", "cuda"]);
        }
        GpuBackend::Vaapi(dev_node) => {
            cmd.args(["-hwaccel", "vaapi", "-hwaccel_device", dev_node]);
        }
        GpuBackend::Software => {
            cmd.args(["-threads", "0"]);
        }
    }

    cmd.args(["-i", &req.url]);

    // Preserve native framerate (23.976 / 25 / 30 / 50 / 60 FPS) with zero 30fps judder
    cmd.args(["-map", "0:v:0", "-fps_mode", "cfr", "-fpsmax", "60"]);

    // Resolution scaling: Native skips CPU swscale completely (GPU scales in OpenGL for 0% CPU!)
    if let Some(max_w) = req.resolution.max_width() {
        let vf = format!("scale='min({max_w},iw)':-2:flags=fast_bilinear");
        cmd.args(["-vf", &vf]);
    }

    cmd.args(["-f", "rawvideo", "-pix_fmt", "nv12", "pipe:1"]);

    if let Some(ref fifo) = fifo_path {
        let audio_map = format!("0:a:{}", req.audio_track_index);
        cmd.args([
            "-map",
            &audio_map,
            "-f",
            "f32le",
            "-ac",
            "2",
            "-ar",
            &FFMPEG_AUDIO_RATE.to_string(),
            &fifo.to_string_lossy(),
            "-y",
        ]);
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child: Child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            cleanup_fifo(fifo_path.as_deref());
            return SingleRunOutcome::Failed {
                produced_frames: false,
                reason: format!("FFmpeg başlatılamadı: {e}"),
            };
        }
    };

    child_pid.store(child.id(), Ordering::SeqCst);

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        child_pid.store(0, Ordering::SeqCst);
        cleanup_fifo(fifo_path.as_deref());
        return SingleRunOutcome::Failed {
            produced_frames: false,
            reason: "FFmpeg video çıkışı açılamadı".to_string(),
        };
    };

    let stderr = child.stderr.take();
    let local_stop = Arc::new(AtomicBool::new(false));
    let no_audio_detected = Arc::new(AtomicBool::new(false));
    let last_error_line = Arc::new(Mutex::new(String::new()));
    let format_latch = Arc::new(OutputFormatLatch::new());

    // 1. Spawn stderr metadata & Output #0 format parser thread
    let stderr_handle = stderr.map(|err_pipe| {
        let state_cl = Arc::clone(state);
        let no_audio_cl = Arc::clone(&no_audio_detected);
        let last_err_cl = Arc::clone(&last_error_line);
        let latch_cl = Arc::clone(&format_latch);
        let ctx_cl = ctx.cloned();
        thread::Builder::new()
            .name("kovan-ffmpeg-stderr".to_string())
            .spawn(move || {
                parse_ffmpeg_stderr(
                    err_pipe,
                    state_cl,
                    no_audio_cl,
                    last_err_cl,
                    latch_cl,
                    ctx_cl,
                );
            })
            .ok()
    });

    // 2. Spawn non-blocking FIFO audio reader thread
    let audio_handle = fifo_path.clone().map(|fifo| {
        let audio_cl = Arc::clone(audio_shared);
        let cancel_cl = Arc::clone(cancel);
        let local_stop_cl = Arc::clone(&local_stop);
        thread::Builder::new()
            .name("kovan-ffmpeg-audio".to_string())
            .spawn(move || {
                read_audio_fifo(&fifo, audio_cl, audio_available, cancel_cl, local_stop_cl);
            })
            .ok()
    });

    // 3. Wait for exact Output #0 NV12 dimensions & native FPS before reading Frame 0
    let mut frames_decoded: u64 = 0;
    if let Some(out_fmt) = format_latch.wait_cancellable(cancel) {
        let frame_bytes = Nv12Frame::byte_len(out_fmt.width, out_fmt.height);
        let pool = Arc::new(BufferPool::new(frame_bytes));
        let queue = Arc::new(FrameQueue::new());

        // Spawn decoupled high-precision A/V Presenter thread
        let presenter_handle = {
            let queue_cl = Arc::clone(&queue);
            let pool_cl = Arc::clone(&pool);
            let state_cl = Arc::clone(state);
            let audio_cl = Arc::clone(audio_shared);
            let cancel_cl = Arc::clone(cancel);
            let paused_cl = Arc::clone(paused);
            let ctx_cl = ctx.cloned();
            let start_secs = req.start_secs;
            let use_audio_clock = audio_available && with_audio;
            thread::Builder::new()
                .name("kovan-av-presenter".to_string())
                .spawn(move || {
                    run_av_presenter(
                        start_secs,
                        queue_cl,
                        pool_cl,
                        state_cl,
                        audio_cl,
                        use_audio_clock,
                        cancel_cl,
                        paused_cl,
                        ctx_cl,
                    );
                })
                .ok()
        };

        // Decoder Reader loop: reads NV12 frames continuously into bounded FrameQueue (never sleeps for A/V sync!)
        loop {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            let mut buf = pool.acquire();
            match read_exact_cancellable(&mut stdout, &mut buf, cancel) {
                Ok(true) => {}
                Ok(false) => break,
                Err(_) => break,
            }

            let pts = req.start_secs + (frames_decoded as f64) / out_fmt.fps.max(1.0);
            frames_decoded += 1;
            let frame_seq = GLOBAL_FRAME_SEQ.fetch_add(1, Ordering::Relaxed);
            let frame = Arc::new(Nv12Frame {
                width: out_fmt.width,
                height: out_fmt.height,
                seq: frame_seq,
                pts,
                data: buf,
            });
            if !queue.push(frame, cancel) {
                break;
            }
        }

        queue.mark_eof();
        if let Some(h) = presenter_handle {
            let _ = h.join();
        }
    }

    // Teardown cleanly
    local_stop.store(true, Ordering::SeqCst);
    let pid = child.id();
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGCONT);
    }
    if cancel.load(Ordering::SeqCst) {
        let _ = child.kill();
    }
    let exit_status = child.wait();
    child_pid.store(0, Ordering::SeqCst);

    if let Some(Some(h)) = audio_handle {
        let _ = h.join();
    }
    if let Some(Some(h)) = stderr_handle {
        let _ = h.join();
    }
    cleanup_fifo(fifo_path.as_deref());

    if cancel.load(Ordering::SeqCst) {
        return SingleRunOutcome::Cancelled;
    }

    if no_audio_detected.load(Ordering::SeqCst) && frames_decoded == 0 {
        return SingleRunOutcome::NoAudioStream;
    }

    let ok_exit = exit_status.map(|s| s.success()).unwrap_or(false);
    if ok_exit && frames_decoded > 0 {
        SingleRunOutcome::EndedCleanly
    } else {
        let reason = last_error_line.lock().unwrap().clone();
        SingleRunOutcome::Failed {
            produced_frames: frames_decoded > 0,
            reason,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_av_presenter(
    start_secs: f64,
    queue: Arc<FrameQueue>,
    pool: Arc<BufferPool>,
    state: Arc<Mutex<SharedState>>,
    audio_shared: Arc<AudioShared>,
    use_audio_clock: bool,
    cancel: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    ctx: Option<egui::Context>,
) {
    // Wait for initial small pre-buffer (3 frames = 60ms @ 50fps) so playback starts silk-smooth
    {
        let mut g = queue.inner.lock().unwrap();
        while g.queue.len() < INITIAL_PREBUFFER_FRAMES && !g.eof && !cancel.load(Ordering::SeqCst) {
            let (guard, _) = queue
                .not_empty
                .wait_timeout(g, Duration::from_millis(15))
                .unwrap();
            g = guard;
        }
    }

    if cancel.load(Ordering::SeqCst) {
        return;
    }

    let mut first_frame_wall: Option<Instant> = None;
    let mut paused_accum = Duration::ZERO;
    let mut pause_started: Option<Instant> = None;

    loop {
        if cancel.load(Ordering::SeqCst) {
            break;
        }

        if paused.load(Ordering::SeqCst) {
            if pause_started.is_none() {
                pause_started = Some(Instant::now());
            }
            thread::sleep(Duration::from_millis(10));
            continue;
        } else if let Some(ps) = pause_started.take() {
            paused_accum += ps.elapsed();
        }

        // Wait for at least 1 frame in queue
        let peek_pts = {
            let mut g = queue.inner.lock().unwrap();
            while g.queue.is_empty() && !g.eof && !cancel.load(Ordering::SeqCst) {
                let (guard, _) = queue
                    .not_empty
                    .wait_timeout(g, Duration::from_millis(10))
                    .unwrap();
                g = guard;
            }
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            match g.queue.front() {
                Some(f) => f.pts,
                None => break, // EOF and queue drained
            }
        };

        if first_frame_wall.is_none() {
            first_frame_wall = Some(Instant::now());
            set_status(&state, PlaybackStatus::Playing, ctx.as_ref());
        }

        let master_pts = compute_master_clock(
            start_secs,
            &audio_shared,
            use_audio_clock,
            first_frame_wall,
            paused_accum,
            false,
        );

        let delta = peek_pts - master_pts;
        if delta > 0.003 {
            // Precision sleep up to 6ms so 50fps/60fps wakeups stay rock-steady
            thread::sleep(Duration::from_secs_f64(delta.min(0.006)));
            continue;
        }

        // Pop due frame (dropping stale queued frames if we fell behind by >15ms)
        let frame_to_show = {
            let mut g = queue.inner.lock().unwrap();
            while g.queue.len() > 1 {
                let next_pts = g.queue[1].pts;
                if next_pts <= master_pts - 0.012 {
                    if let Some(dropped) = g.queue.pop_front() {
                        pool.recycle_arc(dropped);
                    }
                } else {
                    break;
                }
            }
            let f = g.queue.pop_front();
            if f.is_some() {
                queue.not_full.notify_one();
            }
            f
        };

        if let Some(frame) = frame_to_show {
            let frame_seq = frame.seq;
            let pos = master_pts.max(frame.pts);
            let prev = {
                let mut s = state.lock().unwrap();
                s.position_secs = pos;
                s.frame_seq = frame_seq;
                if s.status == PlaybackStatus::Connecting || s.status == PlaybackStatus::Buffering {
                    s.status = PlaybackStatus::Playing;
                }
                s.latest_frame.replace(frame)
            };
            if let Some(old_frame) = prev {
                pool.recycle_arc(old_frame);
            }
            if let Some(c) = &ctx {
                c.request_repaint();
            }
        }
    }
}

/// Smooth microsecond-interpolated master clock (interpolates between CPAL audio callbacks up to 45ms).
fn compute_master_clock(
    start_secs: f64,
    audio_shared: &AudioShared,
    use_audio_clock: bool,
    first_frame_wall: Option<Instant>,
    paused_accum: Duration,
    is_paused: bool,
) -> f64 {
    if use_audio_clock {
        let played = audio_shared.frames_played.load(Ordering::Relaxed);
        if played > 0 {
            let base = (played as f64) / (FFMPEG_AUDIO_RATE as f64);
            let interp = if is_paused {
                0.0
            } else {
                let last_ns = audio_shared.last_cb_ns.load(Ordering::Relaxed);
                let now_ns = audio_shared.epoch.elapsed().as_nanos() as u64;
                if last_ns > 0 && now_ns >= last_ns {
                    ((now_ns - last_ns).min(45_000_000) as f64) * 1e-9
                } else {
                    0.0
                }
            };
            return start_secs + base + interp;
        }
    }
    if let Some(wall0) = first_frame_wall {
        let elapsed = wall0.elapsed().saturating_sub(paused_accum).as_secs_f64();
        return start_secs + elapsed;
    }
    start_secs
}

fn read_exact_cancellable(
    reader: &mut impl Read,
    buf: &mut [u8],
    cancel: &AtomicBool,
) -> std::io::Result<bool> {
    let mut filled = 0;
    while filled < buf.len() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(false);
        }
        match reader.read(&mut buf[filled..]) {
            Ok(0) => return Ok(false),
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

fn create_fifo(path: &Path) -> std::io::Result<()> {
    let c_path = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid fifo path"))?;
    let rc = unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn cleanup_fifo(path: Option<&Path>) {
    if let Some(p) = path {
        let _ = std::fs::remove_file(p);
    }
}

fn read_audio_fifo(
    fifo_path: &Path,
    audio_shared: Arc<AudioShared>,
    audio_available: bool,
    cancel: Arc<AtomicBool>,
    local_stop: Arc<AtomicBool>,
) {
    let Ok(c_path) = CString::new(fifo_path.to_string_lossy().as_bytes()) else {
        return;
    };

    let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
    if fd < 0 {
        return;
    }

    let mut raw = vec![0u8; 16384];
    let mut leftover = Vec::<u8>::with_capacity(4);
    let mut writer_seen = false;

    loop {
        if cancel.load(Ordering::Relaxed) || local_stop.load(Ordering::Relaxed) {
            break;
        }

        let n = unsafe { libc::read(fd, raw.as_mut_ptr() as *mut libc::c_void, raw.len()) };
        if n > 0 {
            writer_seen = true;
            audio_shared
                .audio_active_in_stream
                .store(true, Ordering::Relaxed);

            if !audio_available {
                continue;
            }

            let slice = &raw[..n as usize];
            let mut combined_buf;
            let bytes = if leftover.is_empty() {
                slice
            } else {
                combined_buf = Vec::with_capacity(leftover.len() + slice.len());
                combined_buf.extend_from_slice(&leftover);
                combined_buf.extend_from_slice(slice);
                leftover.clear();
                &combined_buf
            };

            let usable = (bytes.len() / 4) * 4;
            if usable < bytes.len() {
                leftover.extend_from_slice(&bytes[usable..]);
            }

            while !cancel.load(Ordering::Relaxed) && !local_stop.load(Ordering::Relaxed) {
                let len = audio_shared.ring.lock().map(|q| q.len()).unwrap_or(0);
                if len < MAX_AUDIO_BUFFER_SAMPLES {
                    break;
                }
                thread::sleep(Duration::from_millis(6));
            }

            if let Ok(mut q) = audio_shared.ring.lock() {
                let (chunks, _) = bytes[..usable].as_chunks::<4>();
                for &chunk in chunks {
                    let sample = f32::from_le_bytes(chunk);
                    q.push_back(if sample.is_finite() { sample } else { 0.0 });
                }
            }
        } else if n == 0 {
            if writer_seen {
                break;
            }
            thread::sleep(Duration::from_millis(8));
        } else {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::WouldBlock
                || err.kind() == std::io::ErrorKind::Interrupted
            {
                thread::sleep(Duration::from_millis(4));
            } else {
                break;
            }
        }
    }

    unsafe {
        libc::close(fd);
    }
}

/// Reads FFmpeg stderr splitting on BOTH `\n` and `\r` so Output #0 metadata is parsed immediately.
fn parse_ffmpeg_stderr(
    mut stderr: std::process::ChildStderr,
    state: Arc<Mutex<SharedState>>,
    no_audio_detected: Arc<AtomicBool>,
    last_error_line: Arc<Mutex<String>>,
    format_latch: Arc<OutputFormatLatch>,
    ctx: Option<egui::Context>,
) {
    let mut audio_tracks: Vec<MediaTrack> = Vec::new();
    let mut subtitle_tracks: Vec<MediaTrack> = Vec::new();
    let mut input_video_codec = String::new();
    let mut input_fps: f64 = 25.0;
    let mut in_output_section = false;
    let mut chunk = [0u8; 4096];
    let mut line_buf = Vec::<u8>::with_capacity(512);

    let mut handle_line = |raw_line: &str| {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            return;
        }

        if trimmed.contains("Output file does not contain any stream")
            || trimmed.contains("matches no streams")
            || trimmed.contains("Stream map '0:a:")
        {
            no_audio_detected.store(true, Ordering::SeqCst);
        }

        if trimmed.starts_with("Output #0") {
            in_output_section = true;
            return;
        }

        // Parse Duration: HH:MM:SS.xx (only in Input #0)
        if !in_output_section {
            if let Some(rest) = trimmed.strip_prefix("Duration:") {
                if let Some(dur_token) = rest.split(',').next() {
                    let dur_clean = dur_token.trim();
                    if dur_clean != "N/A" {
                        if let Some(secs) = parse_duration_secs(dur_clean) {
                            if secs > 0.0 {
                                let mut s = state.lock().unwrap();
                                s.duration_secs = secs;
                                drop(s);
                                if let Some(c) = &ctx {
                                    c.request_repaint();
                                }
                            }
                        }
                    }
                }
            }
        }

        if trimmed.starts_with("Stream #0:") {
            if let Some((spec_part, rest)) = trimmed.split_once(": ") {
                if in_output_section {
                    // Output #0 Video stream gives the EXACT NV12 dimensions & FPS written to pipe:1!
                    if let Some(video_rest) = rest.strip_prefix("Video:") {
                        if let Some((w, h)) = parse_resolution_dims(video_rest) {
                            let fps = parse_fps_token(video_rest)
                                .unwrap_or(input_fps)
                                .clamp(5.0, 60.0);
                            format_latch.publish(OutputVideoFormat {
                                width: w,
                                height: h,
                                fps,
                            });

                            let fps_str = if (fps - fps.round()).abs() < 0.05 {
                                format!("{} FPS", fps.round() as u32)
                            } else {
                                format!("{fps:.2} FPS")
                            };
                            let info_str = if input_video_codec.is_empty() {
                                format!("{w}x{h} • {fps_str}")
                            } else {
                                format!("{w}x{h} • {input_video_codec} • {fps_str}")
                            };
                            let mut s = state.lock().unwrap();
                            s.video_info = info_str;
                            s.stream_fps = fps;
                            drop(s);
                            if let Some(c) = &ctx {
                                c.request_repaint();
                            }
                        }
                    }
                    return;
                }

                // Input #0 stream descriptors
                let lang = extract_paren_lang(spec_part);
                if let Some(video_rest) = rest.strip_prefix("Video:") {
                    input_video_codec = video_rest
                        .split([',', ' '])
                        .find(|t| !t.trim().is_empty())
                        .unwrap_or("")
                        .to_uppercase();
                    if let Some(fps) = parse_fps_token(video_rest) {
                        input_fps = fps.clamp(5.0, 60.0);
                    }
                    if let Some((w, h)) = parse_resolution_dims(video_rest) {
                        let mut s = state.lock().unwrap();
                        if s.video_info.is_empty() {
                            s.video_info = format!("{w}x{h} • {input_video_codec}");
                        }
                    }
                } else if let Some(audio_rest) = rest.strip_prefix("Audio:") {
                    let codec = audio_rest
                        .split([',', ' '])
                        .find(|t| !t.trim().is_empty())
                        .unwrap_or("audio")
                        .to_uppercase();
                    let idx = audio_tracks.len();
                    let label = if lang.is_empty() {
                        format!("Ses {} ({codec})", idx + 1)
                    } else {
                        format!("Ses {} — {} ({codec})", idx + 1, lang.to_uppercase())
                    };
                    audio_tracks.push(MediaTrack {
                        index: idx,
                        stream_spec: spec_part.to_string(),
                        lang,
                        label,
                        codec,
                    });
                    let mut s = state.lock().unwrap();
                    s.audio_tracks = audio_tracks.clone();
                } else if let Some(sub_rest) = rest.strip_prefix("Subtitle:") {
                    let codec = sub_rest
                        .split([',', ' '])
                        .find(|t| !t.trim().is_empty())
                        .unwrap_or("sub")
                        .to_uppercase();
                    let idx = subtitle_tracks.len();
                    let label = if lang.is_empty() {
                        format!("Altyazı {} ({codec})", idx + 1)
                    } else {
                        format!("Altyazı {} — {} ({codec})", idx + 1, lang.to_uppercase())
                    };
                    subtitle_tracks.push(MediaTrack {
                        index: idx,
                        stream_spec: spec_part.to_string(),
                        lang,
                        label,
                        codec,
                    });
                    let mut s = state.lock().unwrap();
                    s.subtitle_tracks = subtitle_tracks.clone();
                }
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
            }
        }

        if trimmed.contains("HTTP error")
            || trimmed.contains("Connection refused")
            || trimmed.contains("Server returned")
            || trimmed.contains("Invalid data found")
            || trimmed.contains("No such file")
            || trimmed.contains("timed out")
            || trimmed.contains("Error opening")
            || trimmed.contains("Device creation failed")
            || trimmed.contains("403 Forbidden")
            || trimmed.contains("404 Not Found")
        {
            if let Ok(mut e) = last_error_line.lock() {
                *e = trimmed.to_string();
            }
        }
    };

    loop {
        match stderr.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                for &b in &chunk[..n] {
                    if b == b'\n' || b == b'\r' {
                        if !line_buf.is_empty() {
                            let s = String::from_utf8_lossy(&line_buf);
                            handle_line(&s);
                            line_buf.clear();
                        }
                    } else {
                        line_buf.push(b);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    if !line_buf.is_empty() {
        let s = String::from_utf8_lossy(&line_buf);
        handle_line(&s);
    }

    format_latch.mark_closed();
}

fn extract_paren_lang(spec: &str) -> String {
    if let (Some(start), Some(end)) = (spec.find('('), spec.find(')')) {
        if end > start + 1 {
            let lang = spec[start + 1..end].trim();
            if lang != "und" {
                return lang.to_string();
            }
        }
    }
    String::new()
}

fn parse_resolution_dims(s: &str) -> Option<(u32, u32)> {
    for part in s.split(',') {
        for word in part.split_whitespace() {
            if let Some((w_s, h_s)) = word.split_once('x') {
                if let (Ok(w), Ok(h)) = (w_s.parse::<u32>(), h_s.parse::<u32>()) {
                    if (64..=7680).contains(&w) && (64..=4320).contains(&h) {
                        return Some((w, h));
                    }
                }
            }
        }
    }
    None
}

fn parse_fps_token(s: &str) -> Option<f64> {
    for part in s.split(',') {
        let p = part.trim();
        if let Some(num) = p.strip_suffix(" fps") {
            if let Ok(v) = num.trim().parse::<f64>() {
                if v.is_finite() && v > 1.0 && v <= 240.0 {
                    return Some(v);
                }
            }
        }
    }
    for part in s.split(',') {
        let p = part.trim();
        if let Some(num) = p.strip_suffix(" tbr") {
            if let Ok(v) = num.trim().parse::<f64>() {
                if v.is_finite() && v > 1.0 && v <= 240.0 {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn set_status(
    state: &Arc<Mutex<SharedState>>,
    status: PlaybackStatus,
    ctx: Option<&egui::Context>,
) {
    if let Ok(mut s) = state.lock() {
        s.status = status;
    }
    if let Some(c) = ctx {
        c.request_repaint();
    }
}

fn sleep_cancellable(dur: Duration, cancel: &AtomicBool) -> bool {
    let deadline = Instant::now() + dur;
    while Instant::now() < deadline {
        if cancel.load(Ordering::SeqCst) {
            return true;
        }
        thread::sleep(Duration::from_millis(25));
    }
    cancel.load(Ordering::SeqCst)
}

// ============================================================================
// External Player Detection & Launch (MPV / VLC / FFplay)
// ============================================================================

pub fn detect_external_players() -> Vec<String> {
    let mut found = Vec::new();
    for bin in ["mpv", "vlc", "ffplay"] {
        if find_in_path(bin).is_some() {
            found.push(bin.to_string());
        }
    }
    found
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn launch_external_player(
    preferred: &str,
    url: &str,
    title: &str,
    user_agent: &str,
    start_secs: f64,
    is_live: bool,
) -> Result<String, String> {
    let available = detect_external_players();
    let chosen = if preferred != "auto" && available.iter().any(|p| p == preferred) {
        preferred.to_string()
    } else if let Some(first) = available.first() {
        first.clone()
    } else {
        return Err("Sistemde harici oynatıcı (mpv, vlc veya ffplay) bulunamadı.".to_string());
    };

    let mut cmd = Command::new(&chosen);
    match chosen.as_str() {
        "mpv" => {
            cmd.arg(format!("--force-media-title={title}"))
                .arg(format!("--user-agent={user_agent}"));
            if !is_live && start_secs > 2.0 {
                cmd.arg(format!("--start={start_secs:.1}"));
            }
            cmd.arg(url);
        }
        "vlc" => {
            cmd.arg(format!("--meta-title={title}"))
                .arg(format!(":http-user-agent={user_agent}"));
            if !is_live && start_secs > 2.0 {
                cmd.arg(format!("--start-time={start_secs:.0}"));
            }
            cmd.arg(url);
        }
        _ => {
            cmd.args(["-window_title", title, "-autoexit"]);
            if url.starts_with("http://") || url.starts_with("https://") {
                cmd.args(["-user_agent", user_agent]);
            }
            if !is_live && start_secs > 2.0 {
                cmd.args(["-ss", &format!("{start_secs:.1}")]);
            }
            cmd.arg(url);
        }
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    cmd.spawn()
        .map_err(|e| format!("{chosen} başlatılamadı: {e}"))?;
    Ok(chosen)
}
