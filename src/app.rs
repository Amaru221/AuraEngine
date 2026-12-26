//! Application state, orchestration and event handling.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use eframe::egui;
use egui::{Color32, TextureHandle};

use crate::config::{Assignment, Config, MediaKind, Scaling};
use crate::engine::installer::{self, InstallEvent};
use crate::engine::{Engine, PauseEnv};
use crate::hotkeys::{self, HotkeyAction, Hotkeys};
use crate::i18n::{self, Strings};
use crate::online::{self, MotionBgsCategory, Provider, RemoteItem, SearchError};
use crate::platform::{ipc, static_wallpaper, win};
use crate::proxy::{self, ProxyEvent, ProxyJob, ProxyStore, ProxyUiState};
use crate::update::{self, UpdateEvent, UpdateInfo};
use crate::scanner::thumbs::{self, ThumbRequest, ThumbResult};
use crate::scanner::{self, MediaItem, ScanEvent};
use crate::theme;
use crate::tray::{self, Tray, TrayAction};
use crate::util;

pub const HUD_COLS: usize = 5;
pub const HUD_ROWS: usize = 3;
pub const HUD_PAGE_SIZE: usize = HUD_COLS * HUD_ROWS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Library,
    Explore,
    Monitors,
    Settings,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Live,
    Images,
    Favorites,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    Recent,
    Name,
    Size,
}

impl SortOrder {
    pub fn all() -> [SortOrder; 3] {
        [SortOrder::Recent, SortOrder::Name, SortOrder::Size]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub duration: Duration,
    pub until: Instant,
}

pub struct ThumbEntry {
    pub texture: TextureHandle,
    pub aspect: f32,
    /// Monotonic use counter, used to evict textures that have not been
    /// visible for a while instead of keeping every decoded frame forever.
    pub last_used: u64,
}

pub struct RemoteSearchResult {
    pub page: u32,
    pub seq: u64,
    pub result: Result<Vec<RemoteItem>, SearchError>,
}

pub enum DownloadEvent {
    Progress {
        id: String,
        downloaded: u64,
        total: u64,
    },
    Done {
        id: String,
        path: Result<PathBuf, String>,
        apply: bool,
        target: Option<String>,
        title: String,
    },
    Cancelled {
        id: String,
    },
}

/// Progress of a library-wide 1080p proxy generation run.
#[derive(Clone, Debug)]
pub struct ProxyBatch {
    pub total: usize,
    pub processed: usize,
    pub created: usize,
    pub skipped: usize,
    pub failed: usize,
}

/// Styled popover opened from a card's Apply button.
#[derive(Clone)]
pub struct ApplyMenuState {
    pub path: PathBuf,
    /// When set, the wallpaper is still remote and selecting a screen
    /// downloads it first.
    pub remote: Option<RemoteItem>,
    pub anchor: egui::Rect,
}

/// Styled popover asking confirmation before deleting a local file.
#[derive(Clone)]
pub struct DeleteConfirmState {
    pub path: PathBuf,
    pub name: String,
    pub anchor: egui::Rect,
}

pub struct AuraApp {
    pub cfg: Config,
    pub strings: &'static Strings,
    pub nav: Nav,

    pub engine: Engine,
    pub monitors: Vec<win::MonitorInfo>,

    pub items: Vec<MediaItem>,
    pub scanning: bool,
    pub scan_tx: Sender<ScanEvent>,
    pub scan_rx: Receiver<ScanEvent>,
    /// Identifies the newest scan; older events are ignored.
    scan_seq: u64,
    scan_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    pub query: String,
    pub filter: Filter,
    pub sort: SortOrder,
    pub folder_filter: Option<String>,
    /// Cached result of `(query, filter, sort, folder, items, favorites)`.
    /// Rebuilt only when one of those inputs changes, not on every frame.
    filtered: Arc<Vec<usize>>,
    filter_key: (String, Filter, SortOrder, Option<String>, usize, usize),
    filter_dirty: bool,
    /// O(1) favorite lookups for cards and filters.
    pub favorites: HashSet<PathBuf>,

    pub thumb_tx: Sender<ThumbRequest>,
    pub thumb_rx: Receiver<ThumbResult>,
    pub thumbs: HashMap<String, ThumbEntry>,
    pub thumb_requests: HashSet<String>,
    /// Keys whose thumbnail generation failed. Kept so broken files (or a
    /// missing mpv) are not retried again on every repaint.
    pub thumb_failed: HashSet<String>,
    thumb_tick: u64,

    pub remote: Arc<Vec<RemoteItem>>,
    pub remote_provider: Provider,
    pub motionbgs_category: MotionBgsCategory,
    pub remote_query: String,
    pub remote_page: u32,
    pub remote_loading: bool,
    pub remote_error: Option<SearchError>,
    pub remote_tx: Sender<RemoteSearchResult>,
    pub remote_rx: Receiver<RemoteSearchResult>,
    remote_seq: u64,
    /// Explore is fetched on first visit instead of during startup.
    pub explore_loaded: bool,

    pub download_tx: Sender<DownloadEvent>,
    pub download_rx: Receiver<DownloadEvent>,
    pub downloading: HashSet<String>,
    pub download_progress: HashMap<String, (u64, u64)>,
    download_cancel: HashMap<String, Arc<std::sync::atomic::AtomicBool>>,

    pub install_rx: Option<Receiver<InstallEvent>>,
    pub installing: bool,
    pub install_stage: String,
    pub install_progress: (u64, u64),

    /// Persistent index of generated 1080p proxies.
    pub proxies: ProxyStore,
    pub ffmpeg_path: Option<PathBuf>,
    pub ffmpeg_encoder: Option<String>,
    ffmpeg_rx: Option<Receiver<Option<String>>>,
    pub ffmpeg_installing: bool,
    ffmpeg_install_rx: Option<Receiver<InstallEvent>>,
    pub ffmpeg_install_stage: String,
    pub ffmpeg_install_progress: (u64, u64),
    proxy_job_tx: Sender<ProxyJob>,
    proxy_ev_rx: Receiver<ProxyEvent>,
    pub proxy_queue: VecDeque<PathBuf>,
    /// Active job: source and progress in 0..=1.
    pub proxy_active: Option<(PathBuf, f32)>,
    proxy_cancel: Option<Arc<AtomicBool>>,
    pub proxy_batch: Option<ProxyBatch>,
    pub confirm_clear_proxies: bool,
    /// Window focus edge detector and throttle for re-checking whether ffmpeg
    /// was installed (or removed) while Aura is running.
    window_was_focused: bool,
    last_ffmpeg_refresh: Instant,
    /// Throttles the periodic proxy cache revalidation (external file changes).
    last_proxy_revalidate: Instant,

    pub accent: Color32,
    /// Wallpaper accent extraction runs off the UI thread; `accent_seq`
    /// discards results for wallpapers that were replaced in the meantime.
    accent_tx: Sender<(u64, Option<Color32>)>,
    accent_rx: Receiver<(u64, Option<Color32>)>,
    accent_seq: u64,
    /// Bitmask shared with the pause watcher: 1 fullscreen, 2 occlusion,
    /// 4 battery. Disabled checks are never queried.
    pause_flags: Arc<AtomicU8>,
    /// Shared with the pause watcher: whether any wallpaper instance is alive.
    watcher_busy: Arc<std::sync::atomic::AtomicBool>,
    pub toasts: VecDeque<Toast>,
    /// Startup wallpaper restores emit "wallpaper applied" toasts that would
    /// replace the update notice; ignore informational toasts briefly.
    pub suppress_info_until: Option<Instant>,

    pub hud_open: bool,
    pub hud_index: usize,
    pub hud_items: Vec<MediaItem>,
    pub hud_page_anim: f32,
    /// Smoothly animated position of the Cinematic/Dock carousel.
    pub hud_carousel: f32,
    /// Set by the HUD each frame while its slide/carousel animation has not
    /// settled, so an idle HUD can stop repainting at 60 Hz.
    pub hud_animating: bool,
    /// Screen chooser modal inside the HUD (Enter / click opens it).
    pub hud_apply_open: bool,
    pub hud_apply_index: usize,
    /// Remaining frames to keep asking Windows for HUD keyboard focus after
    /// opening the overlay from a global hotkey.
    pub hud_focus_attempts: u8,

    pub update_available: Option<UpdateInfo>,
    pub update_checked: bool,
    pub update_checking: bool,
    pub update_downloading: bool,
    pub update_progress: (u64, u64),
    pub update_ready: Option<PathBuf>,
    pub update_error: Option<String>,
    pub update_manual: bool,
    pub update_notified: bool,
    pub update_toast_at: Option<Instant>,
    pub update_rx: Option<Receiver<UpdateEvent>>,

    pub tray: Option<Tray>,
    pub hotkeys: Option<Hotkeys>,

    pub last_tick: Instant,
    pub pause_rx: Receiver<PauseEnv>,
    pub dirty: bool,
    pub last_edit: Instant,

    pub hidden: bool,
    pub quitting: bool,
    pub startup_done: bool,
    /// The window is created hidden and revealed only after a couple of painted
    /// frames, which removes the white/transparent flash on startup.
    pub revealed: bool,
    /// Frames fully presented since startup. `clear_color` runs before
    /// `update`, so it reads the number of frames already on screen.
    startup_frames: u8,
    /// Set once `theme::apply` has run with the system theme already known.
    /// Before that, egui may resolve the other (default) theme slot.
    theme_synced: bool,
    pub initial_action: Option<String>,
    pub main_hwnd: Option<isize>,
    pub parked: Option<bool>,
    pub applied_accent: Color32,
    pub mpv_version: Option<String>,
    mpv_version_rx: Receiver<Option<String>>,
    pub restore_done: bool,

    pub monitor_scaling: HashMap<String, Scaling>,
    pub retry_counts: HashMap<String, u32>,
    pub confirm_reset: bool,
    /// Set by the global "focus search" shortcut; consumed by the Library
    /// toolbar on the next frame.
    pub focus_search: bool,
    /// Last card applied from the library, used to debounce the two clicks of
    /// a double click so they do not restart the wallpaper twice.
    pub last_apply_click: Option<(PathBuf, Instant)>,
    /// Screen rectangles of the Displays map for the current frame, used to
    /// route a file dropped onto the map to that specific monitor.
    pub monitor_map_rects: Vec<(String, egui::Rect)>,
    /// Ctrl+click multi-selection in the library (for batch favorite/clear).
    pub selection: HashSet<PathBuf>,
    pub apply_menu: Option<ApplyMenuState>,
    pub delete_confirm: Option<DeleteConfirmState>,
    /// Screen currently selected on the Displays page (defaults to screen 1).
    pub selected_monitor: Option<String>,
    /// Target screen for the bottom playback bar (`None` = all screens).
    pub playback_target: Option<String>,
    pub playback_target_open: bool,
    pub playback_target_anchor: egui::Rect,
    pub settings_query: String,
    pub settings_show_keys: bool,
    pub last_saved_at: Option<Instant>,
    /// Whether the HUD snapshot was narrowed by a Library filter/search.
    pub hud_filtered: bool,
}

/// Global shortcuts are suspended while a fullscreen app is foreground so the
/// game receives its own key combinations. The HUD owns the foreground while
/// it is open, so shortcuts stay enabled then.
fn hotkeys_enabled(fullscreen: bool, hud_open: bool) -> bool {
    !fullscreen || hud_open
}

/// Index of the wallpaper after `delta` from `current` on a list of `len`
/// items. With no active wallpaper, "next" starts at the first item and
/// "previous" wraps to the last one.
fn step_index(current: Option<usize>, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    match current {
        Some(index) => (index as isize + delta).rem_euclid(len as isize) as usize,
        None if delta < 0 => len - 1,
        None => 0,
    }
}

const PAUSE_FULLSCREEN: u8 = 1;
const PAUSE_OCCLUSION: u8 = 2;
const PAUSE_BATTERY: u8 = 4;

/// Number of frames that must be on screen before revealing the window.
/// Viewport commands are applied before the current frame is painted, so the
/// window shows a buffer that is already painted.
const REVEAL_AFTER_FRAMES: u8 = 3;

/// Frames cleared with the opaque theme background. One extra frame after the
/// reveal guarantees that any buffer DWM composites while showing the window is
/// dark, never the white default surface.
const OPAQUE_CLEAR_FRAMES: u8 = REVEAL_AFTER_FRAMES + 1;

fn pause_flags(cfg: &Config) -> u8 {
    let mut flags = 0;
    if cfg.pause_on_fullscreen {
        flags |= PAUSE_FULLSCREEN;
    }
    if cfg.pause_on_occlusion {
        flags |= PAUSE_OCCLUSION;
    }
    if cfg.pause_on_battery {
        flags |= PAUSE_BATTERY;
    }
    flags
}

/// Assignment that drives `monitor`: the device name, the wildcard fallback or
/// the stable panel identity (after Windows renumbered the device).
fn monitor_assignment<'a>(
    assignments: &'a BTreeMap<String, Assignment>,
    monitor: &win::MonitorInfo,
) -> Option<&'a Assignment> {
    assignments.get(&monitor.key).or_else(|| {
        if monitor.id.is_empty() {
            return assignments.get("*");
        }
        assignments
            .values()
            .find(|assignment| {
                !assignment.monitor_id.is_empty()
                    && assignment.monitor_id.eq_ignore_ascii_case(&monitor.id)
            })
            .or_else(|| assignments.get("*"))
    })
}

/// Windows display numbers where `path` is assigned **on a connected screen**.
///
/// Device names of disconnected monitors are deliberately ignored: after a GPU
/// driver update Windows renumbers the displays, so a stale `\\.\DISPLAY1`
/// entry would render a number for a screen that no longer exists (and could
/// now belong to another panel).
fn assigned_display_numbers(
    assignments: &BTreeMap<String, Assignment>,
    monitors: &[win::MonitorInfo],
    path: &Path,
) -> Vec<u32> {
    let mut numbers = Vec::new();
    for monitor in monitors {
        let Some(assignment) = monitor_assignment(assignments, monitor) else {
            continue;
        };
        if assignment.path.as_path() != path {
            continue;
        }
        if monitor.ordinal > 0 {
            numbers.push(monitor.ordinal);
        }
    }
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

impl AuraApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        hidden: bool,
        initial_action: Option<String>,
    ) -> Self {
        util::ensure_dirs();
        std::thread::Builder::new()
            .name("aura-cache-cleanup".into())
            .spawn(util::cleanup_caches)
            .ok();
        let first_run = !util::config_path().exists();
        let mut cfg = Config::load();
        if first_run {
            // Adopt the autostart state created by the installer.
            cfg.start_with_windows = win::autostart_enabled();
        }
        let strings = i18n::strings(cfg.language);

        // Fill legacy assignments with their thumbnail keys once, instead of
        // calling `metadata` + SHA-256 from the Displays page every frame.
        for assignment in cfg.assignments.values_mut() {
            if assignment.thumb_key.is_empty() && assignment.path.exists() {
                if let Some(item) = scanner::item_for(&assignment.path) {
                    assignment.thumb_key = item.thumb_key;
                }
            }
        }

        let configured_accent = if cfg.accent_from_wallpaper {
            theme::DEFAULT_ACCENT
        } else {
            cfg.accent_color
                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                .unwrap_or(theme::DEFAULT_ACCENT)
        };

        theme::install_fonts(&cc.egui_ctx);
        theme::set_opacities(
            cfg.window_opacity,
            cfg.nav_opacity,
            cfg.title_opacity,
        );
        theme::set_preset(cfg.theme_preset, cfg.theme_bg);
        theme::apply(&cc.egui_ctx, configured_accent);

        let mut engine = Engine::new(cfg.mpv_path.clone());
        // Probe mpv once, on a worker thread: spawning `mpv --version` is fast
        // but it delayed the first frame (and it used to run every frame from
        // the Settings page, pinning a CPU core).
        let (mpv_version_tx, mpv_version_rx) = crossbeam_channel::bounded(1);
        if let Some(mpv) = engine.mpv_path().map(Path::to_path_buf) {
            std::thread::Builder::new()
                .name("aura-mpv-version".into())
                .spawn(move || {
                    let _ = mpv_version_tx.send(crate::engine::mpv::version(&mpv));
                })
                .ok();
        }
        // Enumerate the desktop once at startup. `Engine::tick` will refresh
        // the list later; calling it here as well created every WorkerW host
        // twice before the first frame.
        let monitors = win::monitors();
        // Windows renumbers display devices after a GPU driver update or a
        // port change. Re-link the saved assignments to the panels before
        // restoring them, otherwise the app forgets which screen had a
        // wallpaper and shows numbers that no longer exist.
        let monitors_reconciled = cfg.reconcile_monitors(&monitors);
        engine.set_monitors(monitors.clone());

        let (scan_tx, scan_rx) = crossbeam_channel::unbounded();
        let (thumb_tx, thumb_rx) = thumbs::spawn_worker();
        let (remote_tx, remote_rx) = crossbeam_channel::unbounded();
        let (download_tx, download_rx) = crossbeam_channel::unbounded();
        let (pause_tx, pause_rx) = crossbeam_channel::bounded::<PauseEnv>(1);
        let (accent_tx, accent_rx) = crossbeam_channel::unbounded();
        let pause_flags = Arc::new(AtomicU8::new(pause_flags(&cfg)));
        let watcher_busy = Arc::new(std::sync::atomic::AtomicBool::new(false));

        // Fullscreen/occlusion/battery detection enumerates every top-level
        // window, so it runs off the UI thread. Disabled checks (and checks
        // that are irrelevant for the current configuration) are skipped
        // entirely instead of enumerating all windows for nothing.
        let watcher_flags = pause_flags.clone();
        let watcher_busy_flag = watcher_busy.clone();
        std::thread::Builder::new()
            .name("aura-pause-watch".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(700));
                let flags = watcher_flags.load(Ordering::Relaxed);
                // Nothing is playing and every pause check is disabled: do not
                // enumerate all top-level windows for nothing.
                if flags == 0 && !watcher_busy_flag.load(Ordering::Relaxed) {
                    let _ = pause_tx.try_send(PauseEnv::default());
                    continue;
                }
                // Fullscreen is always measured because it also suspends the
                // global shortcuts; occlusion is config-gated. Both checks
                // share a single window enumeration.
                let monitors = win::monitors();
                let state = win::desktop_window_state(
                    &monitors,
                    flags & PAUSE_OCCLUSION != 0,
                );
                let env = PauseEnv {
                    fullscreen: !state.fullscreen_monitors.is_empty(),
                    fullscreen_monitors: state.fullscreen_monitors,
                    occluded: !state.occluded_monitors.is_empty(),
                    occluded_monitors: state.occluded_monitors,
                    battery: flags & PAUSE_BATTERY != 0 && win::on_battery(),
                };
                let _ = pause_tx.try_send(env);
            })
            .ok();

        let proxies = ProxyStore::load();
        let (proxy_job_tx, proxy_ev_rx) = proxy::spawn_worker();

        let mut app = Self {
            engine,
            monitors,
            items: Vec::new(),
            scanning: true,
            scan_tx,
            scan_rx,
            scan_seq: 0,
            scan_cancel: None,
            query: String::new(),
            filter: Filter::All,
            sort: SortOrder::Recent,
            folder_filter: None,
            filtered: Arc::new(Vec::new()),
            filter_key: (String::new(), Filter::All, SortOrder::Recent, None, 0, 0),
            filter_dirty: true,
            favorites: cfg.favorites.iter().cloned().collect(),
            thumb_tx,
            thumb_rx,
            thumbs: HashMap::new(),
            thumb_requests: HashSet::new(),
            thumb_failed: HashSet::new(),
            thumb_tick: 0,
            remote: Arc::new(Vec::new()),
            remote_provider: Provider::Bing,
            motionbgs_category: MotionBgsCategory::All,
            remote_query: String::new(),
            remote_page: 1,
            remote_loading: false,
            remote_error: None,
            remote_tx,
            remote_rx,
            remote_seq: 0,
            explore_loaded: false,
            download_tx,
            download_rx,
            downloading: HashSet::new(),
            download_progress: HashMap::new(),
            download_cancel: HashMap::new(),
            install_rx: None,
            installing: false,
            install_stage: String::new(),
            install_progress: (0, 0),
            proxies,
            ffmpeg_path: None,
            ffmpeg_encoder: None,
            ffmpeg_rx: None,
            ffmpeg_installing: false,
            ffmpeg_install_rx: None,
            ffmpeg_install_stage: String::new(),
            ffmpeg_install_progress: (0, 0),
            proxy_job_tx,
            proxy_ev_rx,
            proxy_queue: VecDeque::new(),
            proxy_active: None,
            proxy_cancel: None,
            proxy_batch: None,
            confirm_clear_proxies: false,
            window_was_focused: false,
            last_ffmpeg_refresh: Instant::now(),
            last_proxy_revalidate: Instant::now(),
            accent: configured_accent,
            accent_tx,
            accent_rx,
            accent_seq: 0,
            pause_flags,
            watcher_busy,
            toasts: VecDeque::new(),
            suppress_info_until: Some(Instant::now() + Duration::from_secs(5)),
            hud_open: false,
            hud_index: 0,
            hud_items: Vec::new(),
            hud_page_anim: 0.0,
            hud_carousel: 0.0,
            hud_animating: false,
            hud_apply_open: false,
            hud_apply_index: 0,
            hud_focus_attempts: 0,
            update_available: None,
            update_checked: false,
            update_checking: false,
            update_downloading: false,
            update_progress: (0, 0),
            update_ready: None,
            update_error: None,
            update_manual: false,
            update_notified: false,
            update_toast_at: None,
            update_rx: None,
            tray: None,
            hotkeys: hotkeys::create(),
            last_tick: Instant::now(),
            pause_rx,
            dirty: monitors_reconciled,
            last_edit: Instant::now(),
            hidden,
            quitting: false,
            startup_done: false,
            revealed: false,
            startup_frames: 0,
            theme_synced: false,
            initial_action,
            main_hwnd: None,
            parked: None,
            applied_accent: configured_accent,
            mpv_version: None,
            mpv_version_rx,
            restore_done: false,
            monitor_scaling: HashMap::new(),
            retry_counts: HashMap::new(),
            confirm_reset: false,
            focus_search: false,
            last_apply_click: None,
            monitor_map_rects: Vec::new(),
            selection: HashSet::new(),
            apply_menu: None,
            delete_confirm: None,
            selected_monitor: None,
            playback_target: None,
            playback_target_open: false,
            playback_target_anchor: egui::Rect::NOTHING,
            settings_query: String::new(),
            settings_show_keys: false,
            last_saved_at: None,
            hud_filtered: false,
            cfg,
            strings,
            nav: Nav::Library,
        };

        let tray_state = app.tray_state();
        app.tray = tray::create(app.strings, tray_state);

        // Low-frequency safety net: keeps tray/IPC polling alive even when a
        // minimized window stops receiving redraw requests. The normal frame
        // pacing below is much cheaper than the old unconditional 5 Hz wakeup.
        let repaint_ctx = cc.egui_ctx.clone();
        std::thread::Builder::new()
            .name("aura-ticker".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(2000));
                repaint_ctx.request_repaint();
            })
            .ok();

        // The window is revealed from `update` once a fully themed frame has
        // been presented. Do not force it visible from a timer: on a cold
        // start that raced the first OpenGL frame and flashed the white
        // default window background.

        app.refresh_ffmpeg();
        app.rescan();
        app.init_updates(&cc.egui_ctx);

        if app.cfg.start_with_windows != win::autostart_enabled() {
            let _ = win::set_autostart(app.cfg.start_with_windows);
        }

        app
    }

    // -----------------------------------------------------------------------
    // Persistence & toasts
    // -----------------------------------------------------------------------

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.last_edit = Instant::now();
    }

    pub fn save_now(&mut self) {
        match self.cfg.save() {
            Ok(()) => self.last_saved_at = Some(Instant::now()),
            Err(err) => log::error!("save config: {err:#}"),
        }
        self.dirty = false;
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let duration = match kind {
            ToastKind::Info => Duration::from_secs(4),
            ToastKind::Error => Duration::from_secs(7),
        };
        self.toast_for(text, kind, duration);
    }

    pub fn toast_for(&mut self, text: impl Into<String>, kind: ToastKind, duration: Duration) {
        let now = Instant::now();
        // Cap the queue so a burst of background notifications cannot build an
        // arbitrarily long backlog.
        if self.toasts.len() >= 5 {
            self.toasts.pop_front();
            if let Some(next) = self.toasts.front_mut() {
                next.until = now + next.duration;
            }
        }
        self.toasts.push_back(Toast {
            text: text.into(),
            kind,
            duration,
            until: now + duration,
        });
    }

    pub fn info(&mut self, text: impl Into<String>) {
        if let Some(until) = self.suppress_info_until {
            if Instant::now() < until {
                return;
            }
        }
        self.toast(text, ToastKind::Info);
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Error);
    }

    pub fn set_language(&mut self, lang: crate::config::Lang) {
        self.cfg.language = lang;
        self.strings = i18n::strings(lang);
        let state = self.tray_state();
        self.tray = tray::create(self.strings, state);
        self.mark_dirty();
    }

    // -----------------------------------------------------------------------
    // Library
    // -----------------------------------------------------------------------

    pub fn rescan(&mut self) {
        if let Some(previous) = self.scan_cancel.take() {
            previous.store(true, Ordering::Relaxed);
        }
        self.scan_seq = self.scan_seq.wrapping_add(1);
        self.scanning = true;
        self.scan_cancel = Some(scanner::scan_async(
            self.cfg.library_dirs.clone(),
            self.scan_tx.clone(),
            self.scan_seq,
        ));
    }

    pub fn invalidate_filter(&mut self) {
        self.filter_dirty = true;
    }

    /// Filtered indices into `self.items`, cached between frames. Returning
    /// indices avoids cloning the whole library; the cache means a 25k-item
    /// collection is not re-scanned and re-lower-cased on every repaint.
    pub fn filtered_indices(&mut self) -> Arc<Vec<usize>> {
        let key = (
            self.query.clone(),
            self.filter,
            self.sort,
            self.folder_filter.clone(),
            self.items.len(),
            self.cfg.favorites.len(),
        );
        if self.filter_dirty || self.filter_key != key {
            let query = self.query.trim().to_lowercase();
            let empty = query.is_empty();
            let mut indices = Vec::with_capacity(self.items.len());
            for (index, item) in self.items.iter().enumerate() {
                let kind_ok = match self.filter {
                    Filter::All => true,
                    Filter::Live => item.kind == MediaKind::Video,
                    Filter::Images => item.kind == MediaKind::Image,
                    Filter::Favorites => self.favorites.contains(&item.path),
                };
                let folder_ok = self
                    .folder_filter
                    .as_ref()
                    .is_none_or(|folder| &item.folder == folder);
                if kind_ok && folder_ok && (empty || item.search_key.contains(&query)) {
                    indices.push(index);
                }
            }
            match self.sort {
                SortOrder::Recent => {}
                SortOrder::Name => indices.sort_by(|&a, &b| {
                    self.items[a]
                        .name
                        .to_lowercase()
                        .cmp(&self.items[b].name.to_lowercase())
                }),
                SortOrder::Size => {
                    indices.sort_by(|&a, &b| self.items[b].size.cmp(&self.items[a].size))
                }
            }
            self.filtered = Arc::new(indices);
            self.filter_key = key;
            self.filter_dirty = false;
        }
        self.filtered.clone()
    }

    /// Full filtered snapshot. Used when opening the quick switcher.
    pub fn filtered_items(&mut self) -> Vec<MediaItem> {
        self.filtered_indices()
            .iter()
            .map(|&index| self.items[index].clone())
            .collect()
    }

    /// Display numbers (1, 2, …) where `path` is currently applied. The
    /// library and explore cards use this to show the real multi-monitor
    /// state instead of the single global `last_applied` value.
    pub fn applied_display_numbers(&self, path: &Path) -> Vec<u32> {
        assigned_display_numbers(&self.cfg.assignments, &self.monitors, path)
    }

    /// Assignment that drives `monitor`, resolving device names that Windows
    /// renumbered through the panel identity.
    pub fn assignment_for_monitor(&self, monitor: &win::MonitorInfo) -> Option<&Assignment> {
        monitor_assignment(&self.cfg.assignments, monitor)
    }

    /// True when a **connected** monitor is currently running `path`. Stale
    /// assignments for disconnected screens must not mark a card as applied.
    pub fn is_media_applied(&self, path: &Path) -> bool {
        self.monitors.iter().any(|monitor| {
            monitor_assignment(&self.cfg.assignments, monitor)
                .is_some_and(|assignment| assignment.path.as_path() == path)
        })
    }

    pub fn toggle_favorite(&mut self, path: &Path) {
        self.cfg.toggle_favorite(path);
        if self.favorites.contains(path) {
            self.favorites.remove(path);
        } else {
            self.favorites.insert(path.to_path_buf());
        }
        self.invalidate_filter();
        self.mark_dirty();
    }

    // -----------------------------------------------------------------------
    // Thumbnails
    // -----------------------------------------------------------------------

    pub fn thumb_key_for(item: &MediaItem) -> String {
        item.thumb_key.clone()
    }

    pub fn request_thumb(&mut self, item: &MediaItem) {
        self.request_thumb_by_key(item.thumb_key.clone(), &item.path, item.kind);
    }

    pub fn request_thumb_by_key(&mut self, key: String, path: &Path, kind: MediaKind) {
        if key.is_empty() {
            return;
        }
        self.touch_thumb(&key);
        if self.thumb_failed.contains(&key)
            || self.thumbs.contains_key(&key)
            || self.thumb_requests.len() >= 48
            || !self.thumb_requests.insert(key.clone())
        {
            return;
        }
        let _ = self.thumb_tx.send(ThumbRequest::Local {
            key,
            path: path.to_path_buf(),
            kind,
            mpv: self.engine.mpv_path().map(|p| p.to_path_buf()),
        });
    }

    pub fn request_remote_thumb(&mut self, item: &RemoteItem) {
        let key = item.thumb_key();
        self.touch_thumb(key);
        if self.thumb_failed.contains(key)
            || self.thumbs.contains_key(key)
            || self.thumb_requests.len() >= 48
            || !self.thumb_requests.insert(key.to_string())
        {
            return;
        }
        let _ = self.thumb_tx.send(ThumbRequest::Remote {
            key: key.to_string(),
            url: item.thumb_url.clone(),
        });
    }

    fn touch_thumb(&mut self, key: &str) {
        self.thumb_tick = self.thumb_tick.wrapping_add(1);
        let tick = self.thumb_tick;
        if let Some(entry) = self.thumbs.get_mut(key) {
            entry.last_used = tick;
        }
    }

    /// Bounds GPU memory: browsing several large catalogs used to keep every
    /// decoded texture alive for the rest of the session.
    fn trim_thumbs(&mut self) {
        const MAX_THUMBS: usize = 160;
        while self.thumbs.len() > MAX_THUMBS {
            let Some(oldest) = self
                .thumbs
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.thumbs.remove(&oldest);
        }
    }

    fn poll_thumbs(&mut self, ctx: &egui::Context) {
        // Convert a few textures per frame so a burst of finished thumbnails
        // cannot stall one frame with dozens of uploads.
        let mut budget = 6;
        while budget > 0 {
            let Ok(result) = self.thumb_rx.try_recv() else {
                break;
            };
            budget -= 1;
            self.thumb_requests.remove(&result.key);
            let Some(raw) = result.image else {
                // Remember the failure so the card does not re-queue a
                // doomed decode/mpv extraction on every frame.
                self.thumb_failed.insert(result.key);
                continue;
            };
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [raw.width.max(1), raw.height.max(1)],
                &raw.rgba,
            );
            let texture =
                ctx.load_texture(result.key.clone(), image, egui::TextureOptions::LINEAR);
            let aspect = raw.width as f32 / raw.height.max(1) as f32;
            self.thumb_tick = self.thumb_tick.wrapping_add(1);
            self.thumbs.insert(
                result.key,
                ThumbEntry {
                    texture,
                    aspect,
                    last_used: self.thumb_tick,
                },
            );
        }
        self.trim_thumbs();
    }

    // -----------------------------------------------------------------------
    // Online catalogs
    // -----------------------------------------------------------------------

    /// Catalog search. Cached results are reused when available.
    pub fn search_online(&mut self, reset: bool) {
        self.search_online_opts(reset, false);
    }

    /// Explicit refresh: clears the current page and bypasses the cache.
    pub fn refresh_online(&mut self) {
        self.search_online_opts(true, true);
    }

    /// Manual retry after a failure. Keeps the current page but bypasses the
    /// cache; nothing is retried automatically.
    pub fn retry_online(&mut self) {
        self.search_online_opts(false, true);
    }

    fn search_online_opts(&mut self, reset: bool, force: bool) {
        // A new request is always allowed to supersede an in-flight one.
        // Previously switching providers while a search was loading left
        // `remote_loading` stuck forever and the new grid empty.
        self.remote_seq = self.remote_seq.wrapping_add(1);
        let seq = self.remote_seq;
        if reset {
            self.remote_page = 1;
            self.remote = Arc::new(Vec::new());
        }
        self.remote_loading = true;
        self.remote_error = None;
        self.explore_loaded = true;

        let provider = self.remote_provider;
        let category = self.motionbgs_category;
        let query = self.remote_query.clone();
        let page = self.remote_page;
        let key = if provider == Provider::Pexels {
            self.cfg.pexels_api_key.clone()
        } else {
            self.cfg.wallhaven_api_key.clone()
        };
        let tx = self.remote_tx.clone();

        std::thread::Builder::new()
            .name("aura-online".into())
            .spawn(move || {
                let result = online::search(
                    provider, &query, page, &key, category, force,
                );
                let _ = tx.send(RemoteSearchResult { page, seq, result });
            })
            .ok();
    }

    pub fn download_remote(&mut self, item: RemoteItem, apply: bool) {
        self.download_remote_to(item, apply, None);
    }

    /// Downloads an online wallpaper and, when `apply` is true, applies it to
    /// `target` (`None` = every monitor, `Some(key)` = one screen).
    pub fn download_remote_to(
        &mut self,
        item: RemoteItem,
        apply: bool,
        target: Option<String>,
    ) {
        if !self.downloading.insert(item.id.clone()) {
            return;
        }
        let tx = self.download_tx.clone();
        let dest = util::online_dir();
        let id = item.id.clone();
        let title = item.title.clone();
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.download_cancel.insert(id.clone(), cancel.clone());
        self.download_progress.insert(id.clone(), (0, 0));
        std::thread::Builder::new()
            .name("aura-download".into())
            .spawn(move || {
                let progress_tx = tx.clone();
                let progress_id = id.clone();
                let progress = move |downloaded: u64, total: u64| {
                    let _ = progress_tx.send(DownloadEvent::Progress {
                        id: progress_id.clone(),
                        downloaded,
                        total,
                    });
                };
                match online::download_cancellable(
                    &item,
                    &dest,
                    Some(&progress),
                    Some(&cancel),
                ) {
                    Ok(path) => {
                        let _ = tx.send(DownloadEvent::Done {
                            id,
                            path: Ok(path),
                            apply,
                            target,
                            title,
                        });
                    }
                    Err(err) => {
                        let message = format!("{err:#}");
                        if message.contains("cancelled") {
                            let _ = tx.send(DownloadEvent::Cancelled { id });
                        } else {
                            let _ = tx.send(DownloadEvent::Done {
                                id,
                                path: Err(message),
                                apply,
                                target,
                                title,
                            });
                        }
                    }
                }
            })
            .ok();
    }

    pub fn cancel_download(&mut self, id: &str) {
        if let Some(flag) = self.download_cancel.get(id) {
            flag.store(true, Ordering::Relaxed);
        }
    }

    // -----------------------------------------------------------------------
    // Engine / wallpaper application
    // -----------------------------------------------------------------------

    pub fn apply_media(&mut self, path: &Path, target: Option<String>) {
        if !crate::config::is_supported_media(path) {
            self.error(format!(
                "{}: {}",
                self.strings.error_unsupported_media,
                path.display()
            ));
            return;
        }
        if !path.exists() {
            self.error(format!(
                "{}: {}",
                self.strings.error_file_not_found,
                path.display()
            ));
            return;
        }
        let kind = MediaKind::from_path(path);
        let item = scanner::item_for(path);
        let keys: Vec<String> = match target.as_deref() {
            Some(key) if key != "*" && !key.is_empty() => vec![key.to_string()],
            _ => self.monitors.iter().map(|m| m.key.clone()).collect(),
        };
        if keys.is_empty() {
            self.error(self.strings.no_displays);
            return;
        }

        let mut failures = Vec::new();
        let mut applied_any = false;
        for key in &keys {
            let Some(index) = self
                .monitors
                .iter()
                .position(|m| &m.key == key)
            else {
                continue;
            };
            let monitor = self.monitors[index].clone();
            let scaling = self
                .cfg
                .assignment_for(key)
                .map(|a| a.scaling)
                .or_else(|| self.monitor_scaling.get(key).copied())
                .unwrap_or(Scaling::Fill);

            // Remember the static wallpaper that was active before Aura,
            // including its fit/fill mode so stopping Aura restores it as it was.
            if !self.cfg.originals.contains_key(key) {
                if let Ok(wall) = static_wallpaper::get_wallpaper_for(&monitor, Some(index)) {
                    if !wall.is_empty() && Path::new(&wall) != path {
                        self.cfg.originals.insert(key.clone(), wall);
                        if let Some(original_scaling) = static_wallpaper::get_scaling() {
                            self.cfg
                                .original_scalings
                                .insert(key.clone(), original_scaling);
                        }
                    }
                }
            }

            let success = match kind {
                MediaKind::Video => {
                    let playback = self.playback_path_for(&monitor, path);
                    match self.engine.start_video(
                        key,
                        path,
                        &playback,
                        scaling,
                        self.cfg.volume,
                        self.cfg.muted,
                        self.cfg.fps_limit,
                        self.cfg.video_quality,
                    ) {
                        Ok(()) => {
                            self.retry_counts.remove(key);
                            true
                        }
                        Err(err) => {
                            let message = format!("{err:#}");
                            log::error!("start video on {key}: {message}");
                            if message.contains("MPV_MISSING") {
                                failures.push(self.strings.mpv_not_found.to_string());
                            } else {
                                failures.push(message);
                            }
                            false
                        }
                    }
                }
                MediaKind::Image => {
                    self.engine.stop_monitor(key);
                    match static_wallpaper::set_wallpaper_for(&monitor, Some(index), path, scaling) {
                        Ok(()) => {
                            self.retry_counts.remove(key);
                            true
                        }
                        Err(err) => {
                            log::error!("set static wallpaper on {key}: {err:#}");
                            failures.push(format!("{err:#}"));
                            false
                        }
                    }
                }
            };

            if success {
                let mut assignment = Assignment::new(path.to_path_buf(), scaling);
                assignment.monitor_id = monitor.id.clone();
                if let Some(item) = &item {
                    assignment.thumb_key = item.thumb_key.clone();
                }
                self.cfg.set_assignment(key, assignment);
                applied_any = true;
            } else {
                // Never leave a broken assignment behind.
                self.cfg.clear_assignment(key);
            }
        }

        if applied_any {
            self.cfg.last_applied = Some(path.to_path_buf());
        }
        self.mark_dirty();

        if let Some(err) = failures.first() {
            self.error(err.clone());
        } else {
            self.info(self.strings.toast_applied);
        }

        // A remote/home video becomes part of the library immediately.
        if let Some(item) = item {
            if !self.items.iter().any(|i| i.path == item.path) {
                self.items.insert(0, item);
                self.invalidate_filter();
            }
        }

        if applied_any {
            self.update_accent_from(path);
        }
    }

    pub fn apply_to_monitor(&mut self, path: &Path, key: String) {
        self.apply_media(path, Some(key));
    }

    /// "Pantalla 1" / "Display 1", numbered contiguously over the screens that
    /// are connected right now.
    pub fn monitor_title(&self, monitor: &win::MonitorInfo) -> String {
        if monitor.ordinal == 0 {
            monitor.label()
        } else {
            format!("{} {}", self.strings.display, monitor.ordinal)
        }
    }

    /// Numbered title plus the friendly adapter name and resolution.
    pub fn monitor_menu_label(&self, monitor: &win::MonitorInfo) -> String {
        let title = self.monitor_title(monitor);
        let name = monitor.label();
        if name == title {
            format!("{title} ({})", monitor.resolution())
        } else {
            format!("{title} - {name} ({})", monitor.resolution())
        }
    }

    pub fn stop_all(&mut self) {
        self.engine.stop_all();
        self.restore_originals();
        self.cfg.originals.clear();
        self.cfg.original_scalings.clear();
        self.cfg.assignments.clear();
        self.mark_dirty();
        self.info(self.strings.toast_stopped);
    }

    /// Permanently deletes a local wallpaper file from disk and cleans every
    /// reference to it (favorites, selection, library and assignments). If it
    /// was currently playing on a screen, that screen is stopped and its
    /// captured original wallpaper is restored.
    pub fn delete_media(&mut self, path: &Path) {
        if !path.is_file() {
            self.error(self.strings.error_file_not_found);
            return;
        }
        if let Err(err) = std::fs::remove_file(path) {
            log::error!("delete {}: {err:#}", path.display());
            self.error(format!("{}: {err}", self.strings.toast_delete_failed));
            return;
        }

        self.favorites.remove(path);
        self.cfg.favorites.retain(|favorite| favorite != path);
        self.selection.remove(path);
        self.items.retain(|item| item.path != path);
        self.proxies.remove(path);

        let monitors = self.monitors.clone();
        for monitor in &monitors {
            let assigned = monitor_assignment(&self.cfg.assignments, monitor)
                .is_some_and(|assignment| assignment.path == path);
            if assigned {
                self.engine.stop_monitor(&monitor.key);
                self.restore_original_for(&monitor.key, monitor);
                if let Some(key) = self.cfg.assignment_key_for(monitor) {
                    self.cfg.clear_assignment(&key);
                }
            }
        }
        self.cfg.assignments.retain(|_, assignment| assignment.path != path);
        if self.cfg.last_applied.as_deref() == Some(path) {
            self.cfg.last_applied = None;
        }
        self.invalidate_filter();
        self.mark_dirty();
        self.info(self.strings.toast_deleted);
    }

    /// Restores the static wallpaper captured for `key` (used by "stop here").
    pub fn restore_original_for(&mut self, key: &str, monitor: &win::MonitorInfo) {
        let Some(path) = self.cfg.originals.remove(key) else {
            return;
        };
        let scaling = self
            .cfg
            .original_scalings
            .remove(key)
            .unwrap_or(Scaling::Fill);
        if Path::new(&path).exists() {
            let index = self.monitors.iter().position(|m| m.key == key);
            let _ = static_wallpaper::set_wallpaper_for(
                monitor,
                index,
                Path::new(&path),
                scaling,
            );
        }
    }

    pub fn restore_originals(&mut self) {
        for (key, path) in self.cfg.originals.clone() {
            if let Some(index) = self.monitors.iter().position(|m| m.key == key) {
                if Path::new(&path).exists() {
                    let monitor = self.monitors[index].clone();
                    let scaling = self
                        .cfg
                        .original_scalings
                        .get(&key)
                        .copied()
                        .unwrap_or(Scaling::Fill);
                    let _ = static_wallpaper::set_wallpaper_for(
                        &monitor,
                        Some(index),
                        Path::new(&path),
                        scaling,
                    );
                }
            }
        }
    }

    fn restore_assignments(&mut self) {
        // Assignments whose file is temporarily unavailable (unplugged USB
        // drive, offline network share, external disk not mounted yet) are
        // kept in the config instead of being deleted forever; they simply do
        // not start a black host and are retried when the monitor/wallpaper
        // changes or on the next launch.
        let monitors = self.monitors.clone();
        for monitor in &monitors {
            if let Some(assignment) = monitor_assignment(&self.cfg.assignments, monitor).cloned() {
                if assignment.path.exists() {
                    self.apply_media(&assignment.path, Some(monitor.key.clone()));
                } else {
                    log::warn!(
                        "assigned wallpaper is currently unavailable: {}",
                        assignment.path.display()
                    );
                }
            }
        }
    }

    fn reapply_changed(&mut self, keys: &[String]) {
        if keys.is_empty() {
            return;
        }
        for key in keys {
            let Some(assignment) = self.cfg.assignment_for(key).cloned() else {
                continue;
            };
            // Static images belong to Explorer: re-applying them would make
            // Explorer rebuild WorkerW and start an endless loop.
            if assignment.kind != MediaKind::Video {
                continue;
            }
            if !assignment.path.exists() {
                continue;
            }
            if self.engine.running().iter().any(|(k, _, _)| k == key) {
                continue;
            }
            let attempts = self.retry_counts.entry(key.clone()).or_insert(0);
            if *attempts >= 3 {
                continue;
            }
            *attempts += 1;
            self.apply_media(&assignment.path, Some(key.clone()));
        }
    }

    pub fn toggle_pause(&mut self) {
        let paused = self.engine.toggle_user_paused();
        if paused {
            self.info(self.strings.toast_paused);
        } else {
            self.info(self.strings.toast_resumed);
        }
    }

    /// Localized description of why auto-pause is active.
    pub fn pause_reason(&self) -> String {
        let env = self.engine.env();
        let mut parts = Vec::new();
        if env.fullscreen {
            parts.push(self.strings.pause_fullscreen_reason);
        }
        if env.occluded {
            parts.push(self.strings.pause_occluded_reason);
        }
        if env.battery {
            parts.push(self.strings.pause_battery_reason);
        }
        if parts.is_empty() {
            self.strings.pause_none_reason.to_string()
        } else {
            parts.join(", ")
        }
    }

    pub fn next_wallpaper(&mut self, delta: isize) {
        self.next_wallpaper_for(delta, None);
    }

    /// Steps through the library. When a screen key is given, the current
    /// wallpaper of that screen drives the step and only that screen receives
    /// the new wallpaper; `None` keeps the global behaviour.
    pub fn next_wallpaper_for(&mut self, delta: isize, target: Option<String>) {
        if self.items.is_empty() {
            self.error(self.strings.empty_library);
            return;
        }
        if let Some(key) = target {
            let Some(monitor) = self
                .monitors
                .iter()
                .find(|monitor| monitor.key == key)
                .cloned()
            else {
                return;
            };
            let current = self
                .assignment_for_monitor(&monitor)
                .map(|assignment| assignment.path.clone())
                .and_then(|path| self.items.iter().position(|item| item.path == path));
            let index = step_index(current, delta, self.items.len());
            let path = self.items[index].path.clone();
            self.apply_media(&path, Some(key));
        } else {
            let current = self
                .cfg
                .last_applied
                .as_ref()
                .and_then(|current| self.items.iter().position(|i| &i.path == current));
            let index = step_index(current, delta, self.items.len());
            let path = self.items[index].path.clone();
            self.apply_media(&path, None);
        }
    }

    /// Stops playback for one screen (or all screens when `target` is `None`),
    /// restoring that screen's captured original wallpaper.
    pub fn stop_for_target(&mut self, target: Option<String>) {
        let Some(key) = target else {
            self.stop_all();
            return;
        };
        let Some(monitor) = self
            .monitors
            .iter()
            .find(|monitor| monitor.key == key)
            .cloned()
        else {
            return;
        };
        self.engine.stop_monitor(&monitor.key);
        self.restore_original_for(&monitor.key, &monitor);
        if let Some(assignment_key) = self.cfg.assignment_key_for(&monitor) {
            self.cfg.clear_assignment(&assignment_key);
        }
        self.mark_dirty();
        self.info(self.strings.toast_stopped);
    }

    /// Toggles pause for the selected playback target and reports the state.
    pub fn toggle_pause_for_target(&mut self, target: Option<String>) {
        let paused = self.engine.toggle_pause_for(target.as_deref());
        if paused {
            self.info(self.strings.toast_paused);
        } else {
            self.info(self.strings.toast_resumed);
        }
    }

    pub fn update_accent_from(&mut self, path: &Path) {
        if !self.cfg.accent_from_wallpaper {
            return;
        }
        // Decoding a 4K image (or probing a video) took long enough to stall
        // the click that applied the wallpaper, so do it on a worker thread.
        self.accent_seq = self.accent_seq.wrapping_add(1);
        let seq = self.accent_seq;
        let path = path.to_path_buf();
        let thumb = self
            .items
            .iter()
            .find(|item| item.path == path)
            .map(|item| {
                util::thumbs_dir().join(format!("{}.jpg", Self::thumb_key_for(item)))
            });
        let tx = self.accent_tx.clone();
        std::thread::Builder::new()
            .name("aura-accent".into())
            .spawn(move || {
                let accent = theme::accent_from_path(&path)
                    .map(|(color, _)| color)
                    .or_else(|| {
                        let thumb = thumb?;
                        theme::accent_from_path(&thumb).map(|(color, _)| color)
                    });
                let _ = tx.send((seq, accent));
            })
            .ok();
    }

    fn poll_accent(&mut self) {
        while let Ok((seq, accent)) = self.accent_rx.try_recv() {
            if seq == self.accent_seq {
                if let Some(accent) = accent {
                    self.set_accent(accent);
                }
            }
        }
    }

    pub fn update_accent_from_last(&mut self) {
        if let Some(path) = self.cfg.last_applied.clone() {
            self.update_accent_from(&path);
        }
    }

    pub fn set_accent(&mut self, accent: Color32) {
        self.accent = accent;
        if !self.cfg.accent_from_wallpaper {
            let rgb = [accent.r(), accent.g(), accent.b()];
            if self.cfg.accent_color != Some(rgb) {
                self.cfg.accent_color = Some(rgb);
                self.mark_dirty();
            }
        }
        if self.cfg.apply_windows_accent {
            let [r, g, b, _] = accent.to_array();
            if let Err(err) = win::apply_windows_accent(r, g, b) {
                log::warn!("accent: {err:#}");
            }
        }
    }

    /// Re-applies all three opacity values and refreshes the egui visuals.
    pub fn apply_opacities(&mut self, ctx: &egui::Context) {
        theme::set_opacities(
            self.cfg.window_opacity,
            self.cfg.nav_opacity,
            self.cfg.title_opacity,
        );
        theme::apply(ctx, self.accent);
    }

    // -----------------------------------------------------------------------
    // Updates
    // -----------------------------------------------------------------------

    fn init_updates(&mut self, ctx: &egui::Context) {
        if let Some(cache) = update::UpdateCache::load() {
            self.update_checked = true;
            if let Some(info) = cache.info() {
                if update::is_newer(&info.version, env!("CARGO_PKG_VERSION")) {
                    self.update_available = Some(info);
                    // Shown shortly after the first wallpaper restore,
                    // otherwise the "wallpaper applied" toast replaces it.
                    self.update_toast_at =
                        Some(Instant::now() + Duration::from_millis(1500));
                }
            }
            if cache.is_fresh() {
                return;
            }
        }
        self.start_update_check(ctx.clone(), false);
    }

    fn notify_update(&mut self) {
        if self.update_notified {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        self.update_notified = true;
        self.update_toast_at = None;
        self.toast_for(
            format!("{}: v{}", self.strings.update_available, info.version),
            ToastKind::Info,
            Duration::from_secs(6),
        );
        // Do not reopen the window here: if the user closed Aura to the tray, an
        // update notice must not bring it back. The toast is shown the next time
        // the window is opened.
    }

    pub fn start_update_check(&mut self, ctx: egui::Context, manual: bool) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_manual = manual;
        self.update_error = None;
        let (tx, rx) = crossbeam_channel::unbounded();
        self.update_rx = Some(rx);
        let spawned = std::thread::Builder::new()
            .name("aura-update".into())
            .spawn(move || {
                let checked = update::check_latest();
                let _ = tx.send(UpdateEvent::Checked(checked));
                ctx.request_repaint();
            });
        if let Err(err) = spawned {
            self.update_checking = false;
            self.update_error = Some(format!("{err}"));
            if manual {
                self.error(format!("{}: {err}", self.strings.update_failed));
            }
        }
    }

    pub fn start_update_download(&mut self, ctx: egui::Context) {
        if self.update_downloading || self.update_ready.is_some() {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        self.update_downloading = true;
        self.update_progress = (0, 0);
        self.update_error = None;
        let (tx, rx) = crossbeam_channel::unbounded();
        self.update_rx = Some(rx);
        let progress_tx = tx.clone();
        let spawned = std::thread::Builder::new()
            .name("aura-update-download".into())
            .spawn(move || {
                let downloaded = update::download_and_verify(&info, &progress_tx);
                let _ = tx.send(UpdateEvent::Downloaded(downloaded));
                ctx.request_repaint();
            });
        if let Err(err) = spawned {
            self.update_downloading = false;
            self.update_error = Some(format!("{err}"));
            self.error(format!("{}: {err}", self.strings.update_failed));
        }
    }

    pub fn install_update(&mut self) {
        let Some(path) = self.update_ready.clone() else {
            return;
        };
        if !path.is_file() {
            self.update_ready = None;
            self.error(self.strings.update_failed);
            return;
        }
        match std::process::Command::new(&path).spawn() {
            Ok(_) => {
                log::info!("launching installer: {}", path.display());
                self.info(self.strings.update_install);
                // The installer asks the running instance to quit before it
                // replaces the executable; start winding down now.
                self.request_quit();
            }
            Err(err) => {
                self.error(format!("{}: {err}", self.strings.update_failed));
            }
        }
    }

    fn poll_updates(&mut self, ctx: &egui::Context) {
        let events: Vec<UpdateEvent> = {
            let Some(rx) = self.update_rx.as_ref() else {
                return;
            };
            let mut events = Vec::new();
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
            events
        };

        let finished = events
            .iter()
            .any(|event| matches!(event, UpdateEvent::Checked(_) | UpdateEvent::Downloaded(_)));
        if finished {
            self.update_rx = None;
        }

        for event in events {
            match event {
                UpdateEvent::Checked(Ok(Some(info))) => {
                    self.update_checking = false;
                    self.update_checked = true;
                    self.update_available = Some(info.clone());
                    self.update_ready = None;
                    self.update_downloading = false;
                    update::UpdateCache::record(Some(&info)).save();
                    if !self.update_notified {
                        // Let the wallpaper restore/applied toast finish first.
                        self.update_toast_at =
                            Some(Instant::now() + Duration::from_millis(1200));
                    }
                    self.update_manual = false;
                }
                UpdateEvent::Checked(Ok(None)) => {
                    self.update_checking = false;
                    self.update_checked = true;
                    self.update_available = None;
                    self.update_ready = None;
                    update::UpdateCache::record(None).save();
                    if self.update_manual {
                        self.update_manual = false;
                        self.info(self.strings.update_up_to_date);
                    }
                }
                UpdateEvent::Checked(Err(err)) => {
                    self.update_checking = false;
                    self.update_error = Some(err.clone());
                    log::warn!("update check failed: {err}");
                    if self.update_manual {
                        self.update_manual = false;
                        self.error(format!("{}: {err}", self.strings.update_failed));
                    }
                }
                UpdateEvent::Progress { downloaded, total } => {
                    self.update_progress = (downloaded, total);
                }
                UpdateEvent::Downloaded(Ok(path)) => {
                    self.update_downloading = false;
                    self.update_ready = Some(path);
                    self.info(self.strings.update_ready);
                }
                UpdateEvent::Downloaded(Err(err)) => {
                    self.update_downloading = false;
                    self.update_error = Some(err.clone());
                    self.error(format!("{}: {err}", self.strings.update_failed));
                }
            }
        }

        if self.update_checking || self.update_downloading {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub fn start_mpv_install(&mut self) {
        if self.installing {
            return;
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        self.install_rx = Some(rx);
        self.installing = true;
        self.install_stage = self.strings.downloading_mpv.to_string();
        self.install_progress = (0, 0);
        std::thread::Builder::new()
            .name("aura-mpv-install".into())
            .spawn(move || installer::install_mpv(tx))
            .ok();
    }

    fn poll_install(&mut self) {
        let events: Vec<InstallEvent> = match &self.install_rx {
            Some(rx) => {
                let mut events = Vec::new();
                while let Ok(event) = rx.try_recv() {
                    events.push(event);
                }
                events
            }
            None => return,
        };
        let mut done = false;
        for event in events {
            match event {
                InstallEvent::Stage(stage) => {
                    self.install_stage = match stage {
                        installer::InstallStage::Contacting => {
                            self.strings.install_contacting.to_string()
                        }
                        installer::InstallStage::Downloading(asset) => format!(
                            "{} {asset}",
                            self.strings.install_downloading
                        ),
                        installer::InstallStage::Extracting => {
                            self.strings.install_extracting.to_string()
                        }
                    };
                }
                InstallEvent::Progress { downloaded, total } => {
                    self.install_progress = (downloaded, total)
                }
                InstallEvent::Done(path) => {
                    self.cfg.mpv_path = Some(path);
                    self.engine.refresh_mpv(self.cfg.mpv_path.clone());
                    // Video thumbnails that failed for lack of mpv can work now.
                    self.thumb_failed.clear();
                    self.mpv_version = self
                        .engine
                        .mpv_path()
                        .and_then(crate::engine::mpv::version);
                    self.installing = false;
                    self.install_rx = None;
                    self.mark_dirty();
                    self.info(self.strings.toast_mpv_installed);
                    done = true;
                }
                InstallEvent::Failed(error) => {
                    self.installing = false;
                    self.install_rx = None;
                    self.error(format!("{}: {error}", self.strings.download_failed));
                    done = true;
                }
            }
        }
        if done {
            self.install_rx = None;
        }
    }

    // -----------------------------------------------------------------------
    // 1080p proxies & ffmpeg
    // -----------------------------------------------------------------------

    /// Resolves ffmpeg and starts (re)detecting the best H.264 encoder off the
    /// UI thread. Safe to call whenever `cfg.ffmpeg_path` changes.
    pub fn refresh_ffmpeg(&mut self) {
        let path = proxy::resolve_ffmpeg(self.cfg.ffmpeg_path.as_deref());
        let changed = path != self.ffmpeg_path;
        self.ffmpeg_path = path;
        if !changed && (self.ffmpeg_rx.is_some() || self.ffmpeg_encoder.is_some()) {
            return;
        }
        self.ffmpeg_encoder = None;
        self.ffmpeg_rx = None;
        if let Some(ffmpeg) = self.ffmpeg_path.clone() {
            let (tx, rx) = crossbeam_channel::bounded(1);
            self.ffmpeg_rx = Some(rx);
            std::thread::Builder::new()
                .name("aura-ffmpeg-info".into())
                .spawn(move || {
                    let _ = tx.send(proxy::detect_encoder(&ffmpeg));
                })
                .ok();
        }
    }

    pub fn ffmpeg_detecting(&self) -> bool {
        self.ffmpeg_rx.is_some()
    }

    pub fn start_ffmpeg_install(&mut self) {
        if self.ffmpeg_installing {
            return;
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        self.ffmpeg_install_rx = Some(rx);
        self.ffmpeg_installing = true;
        self.ffmpeg_install_stage = self.strings.install_contacting.to_string();
        self.ffmpeg_install_progress = (0, 0);
        std::thread::Builder::new()
            .name("aura-ffmpeg-install".into())
            .spawn(move || installer::install_ffmpeg(tx))
            .ok();
    }

    fn poll_ffmpeg(&mut self) {
        if let Some(rx) = &self.ffmpeg_rx {
            if let Ok(encoder) = rx.try_recv() {
                log::info!("ffmpeg encoder detected: {:?}", encoder);
                self.ffmpeg_encoder = encoder;
                self.ffmpeg_rx = None;
            }
        }
        let events: Vec<InstallEvent> = match &self.ffmpeg_install_rx {
            Some(rx) => {
                let mut events = Vec::new();
                while let Ok(event) = rx.try_recv() {
                    events.push(event);
                }
                events
            }
            None => return,
        };
        for event in events {
            match event {
                InstallEvent::Stage(stage) => {
                    self.ffmpeg_install_stage = match stage {
                        installer::InstallStage::Contacting => {
                            self.strings.install_contacting.to_string()
                        }
                        installer::InstallStage::Downloading(asset) => {
                            format!("{} {asset}", self.strings.install_downloading)
                        }
                        installer::InstallStage::Extracting => {
                            self.strings.install_extracting.to_string()
                        }
                    };
                }
                InstallEvent::Progress { downloaded, total } => {
                    self.ffmpeg_install_progress = (downloaded, total);
                }
                InstallEvent::Done(path) => {
                    self.cfg.ffmpeg_path = Some(path);
                    self.refresh_ffmpeg();
                    self.ffmpeg_installing = false;
                    self.ffmpeg_install_rx = None;
                    self.mark_dirty();
                    self.info(self.strings.toast_ffmpeg_installed);
                }
                InstallEvent::Failed(error) => {
                    self.ffmpeg_installing = false;
                    self.ffmpeg_install_rx = None;
                    self.error(format!("{}: {error}", self.strings.download_failed));
                }
            }
        }
    }

    /// Playback file for `source` on `monitor`: its 1080p proxy when enabled
    /// and the screen is 1080p or smaller, otherwise the original.
    fn playback_path_for(&self, monitor: &win::MonitorInfo, source: &Path) -> PathBuf {
        if self.cfg.proxy_enabled
            && proxy::monitor_fits_proxy(monitor.rect.width(), monitor.rect.height())
        {
            if let Some(proxy_path) = self.proxies.proxy_path(source) {
                return proxy_path;
            }
        }
        source.to_path_buf()
    }

    /// Hot-swaps running mpv instances whose desired playback file changed
    /// (proxy created/deleted, toggle changed, screen changed).
    pub fn sync_proxy_playback(&mut self, source: Option<&Path>) {
        let running = self.engine.running();
        for (key, logical, _paused) in running {
            if let Some(source) = source {
                if logical != source {
                    continue;
                }
            }
            let Some(monitor) = self.monitors.iter().find(|m| m.key == key).cloned() else {
                continue;
            };
            let desired = self.playback_path_for(&monitor, &logical);
            if self.engine.playback_path(&key).as_deref() != Some(desired.as_path()) {
                self.engine.swap_playback(&key, &desired);
            }
        }
    }

    pub fn proxy_state(&self, source: &Path) -> ProxyUiState {
        if self.proxies.contains(source) {
            return ProxyUiState::Ready;
        }
        if self.proxies.is_native(source) {
            return ProxyUiState::Native;
        }
        if let Some((active, fraction)) = &self.proxy_active {
            if active == source {
                return ProxyUiState::Building(*fraction);
            }
        }
        if self.proxy_queue.iter().any(|queued| queued == source) {
            return ProxyUiState::Queued;
        }
        ProxyUiState::Available
    }

    pub fn proxy_busy(&self) -> bool {
        self.proxy_active.is_some() || !self.proxy_queue.is_empty() || self.proxy_batch.is_some()
    }

    fn proxy_pending(&self, source: &Path) -> bool {
        self.proxy_active
            .as_ref()
            .is_some_and(|(active, _)| active == source)
            || self.proxy_queue.iter().any(|queued| queued == source)
    }

    fn ensure_ffmpeg(&mut self) -> bool {
        if self.ffmpeg_path.is_some() {
            return true;
        }
        self.error(self.strings.toast_proxy_ffmpeg_missing);
        false
    }

    /// Queues one video for 1080p proxy generation.
    pub fn start_proxy_for(&mut self, source: PathBuf) {
        if !source.is_file() {
            self.error(self.strings.error_file_not_found);
            return;
        }
        if self.proxies.contains(&source) || self.proxy_pending(&source) {
            return;
        }
        if self.proxies.is_native(&source) {
            self.info(self.strings.toast_proxy_skipped);
            return;
        }
        if !self.ensure_ffmpeg() {
            return;
        }
        self.proxy_queue.push_back(source);
        if let Some(batch) = &mut self.proxy_batch {
            batch.total += 1;
        }
        self.pump_proxy_queue();
    }

    /// Queues every library video without a proxy. The worker probes each file
    /// and skips those already 1920x1080 or smaller.
    pub fn start_proxy_batch(&mut self) {
        if self.proxy_batch.is_some() {
            return;
        }
        if !self.ensure_ffmpeg() {
            return;
        }
        for item in &self.items {
            if item.kind != MediaKind::Video || !item.path.is_file() {
                continue;
            }
            if self.proxies.contains(&item.path)
                || self.proxies.is_native(&item.path)
                || self.proxy_pending(&item.path)
            {
                continue;
            }
            self.proxy_queue.push_back(item.path.clone());
        }
        let pending = self.proxy_queue.len() + usize::from(self.proxy_active.is_some());
        if pending == 0 {
            self.info(self.strings.proxy_nothing_to_do);
            return;
        }
        self.proxy_batch = Some(ProxyBatch {
            total: pending,
            processed: 0,
            created: 0,
            skipped: 0,
            failed: 0,
        });
        self.pump_proxy_queue();
    }

    pub fn cancel_proxies(&mut self) {
        let had_work = self.proxy_active.is_some() || !self.proxy_queue.is_empty();
        self.proxy_queue.clear();
        if let Some(cancel) = &self.proxy_cancel {
            cancel.store(true, Ordering::Relaxed);
        } else if had_work {
            self.proxy_batch = None;
            self.info(self.strings.toast_proxy_cancelled);
        }
    }

    /// Deletes the proxy of `source` (swapping running mpv back to the source
    /// first so Windows never sees the proxy file in use).
    pub fn remove_proxy(&mut self, source: &Path) {
        if let Some(proxy_path) = self.proxies.proxy_path(source) {
            let running = self.engine.running();
            for (key, logical, _) in running {
                if logical == source
                    && self.engine.playback_path(&key).as_deref() == Some(proxy_path.as_path())
                {
                    self.engine.swap_playback(&key, source);
                }
            }
        }
        if self.proxies.remove(source) {
            self.info(self.strings.toast_proxy_removed);
        }
    }

    /// Deletes every generated proxy.
    pub fn clear_proxies(&mut self) {
        if self.proxy_busy() {
            return;
        }
        let running = self.engine.running();
        for (key, logical, _) in running {
            if self.engine.playback_path(&key).as_deref() != Some(logical.as_path()) {
                self.engine.swap_playback(&key, &logical);
            }
        }
        let removed = self.proxies.clear();
        self.confirm_clear_proxies = false;
        if removed > 0 {
            self.info(self.strings.toast_proxies_cleared);
        }
    }

    fn pump_proxy_queue(&mut self) {
        if self.proxy_active.is_some() {
            return;
        }
        let Some(source) = self.proxy_queue.pop_front() else {
            return;
        };
        let Some(ffmpeg) = self.ffmpeg_path.clone() else {
            self.error(self.strings.toast_proxy_ffmpeg_missing);
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.proxy_cancel = Some(cancel.clone());
        self.proxy_active = Some((source.clone(), 0.0));
        let job = ProxyJob {
            source,
            ffmpeg,
            encoder: self.ffmpeg_encoder.clone().unwrap_or_default(),
            cancel,
        };
        if self.proxy_job_tx.send(job).is_err() {
            self.proxy_active = None;
            self.proxy_cancel = None;
            self.proxy_batch = None;
            self.error(self.strings.toast_proxy_failed);
        }
    }

    /// Records a terminal proxy event in the active batch. Returns true when
    /// every queued job has been processed.
    fn record_proxy_terminal(&mut self, created: bool, skipped: bool, failed: bool) -> bool {
        let Some(batch) = &mut self.proxy_batch else {
            return false;
        };
        batch.processed += 1;
        if created {
            batch.created += 1;
        }
        if skipped {
            batch.skipped += 1;
        }
        if failed {
            batch.failed += 1;
        }
        batch.processed >= batch.total
    }

    fn finish_proxy_batch(&mut self) {
        let Some(batch) = self.proxy_batch.take() else {
            return;
        };
        let msg = format!(
            "{}: {} {} · {} {} · {} {}",
            self.strings.proxy_batch_title,
            batch.created,
            self.strings.proxy_word_created,
            batch.skipped,
            self.strings.proxy_word_skipped,
            batch.failed,
            self.strings.proxy_word_failed
        );
        if batch.failed > 0 {
            self.error(msg);
        } else {
            self.info(msg);
        }
    }

    fn poll_proxies(&mut self) {
        let mut events = Vec::new();
        while let Ok(event) = self.proxy_ev_rx.try_recv() {
            events.push(event);
        }
        for event in events {
            match event {
                ProxyEvent::Progress { source, fraction } => {
                    if let Some((active, current)) = &mut self.proxy_active {
                        if active == &source {
                            *current = fraction;
                        }
                    }
                }
                ProxyEvent::Done { source, entry } => {
                    log::info!("proxy ready for {}", source.display());
                    let name = source
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if let Err(err) = self.proxies.insert(entry) {
                        log::warn!("save proxy index: {err:#}");
                    }
                    self.sync_proxy_playback(Some(&source));
                    let in_batch = self.proxy_batch.is_some();
                    if !in_batch {
                        self.info(format!("{} {name}", self.strings.toast_proxy_done));
                    }
                    let finished = self.record_proxy_terminal(true, false, false);
                    self.proxy_active = None;
                    self.proxy_cancel = None;
                    self.pump_proxy_queue();
                    if finished {
                        self.finish_proxy_batch();
                    }
                }
                ProxyEvent::Skipped {
                    source,
                    width,
                    height,
                } => {
                    log::info!(
                        "proxy skipped, source is {width}x{height} (already 1080p or smaller): {}",
                        source.display()
                    );
                    self.proxies.mark_native(&source, width, height);
                    let in_batch = self.proxy_batch.is_some();
                    if !in_batch {
                        self.info(self.strings.toast_proxy_skipped);
                    }
                    let finished = self.record_proxy_terminal(false, true, false);
                    self.proxy_active = None;
                    self.proxy_cancel = None;
                    self.pump_proxy_queue();
                    if finished {
                        self.finish_proxy_batch();
                    }
                }
                ProxyEvent::Failed { source, error } => {
                    log::warn!("proxy failed for {}: {error}", source.display());
                    let in_batch = self.proxy_batch.is_some();
                    if !in_batch {
                        let name = source
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        self.error(format!(
                            "{}: {name} ({error})",
                            self.strings.toast_proxy_failed
                        ));
                    }
                    let finished = self.record_proxy_terminal(false, false, true);
                    self.proxy_active = None;
                    self.proxy_cancel = None;
                    self.pump_proxy_queue();
                    if finished {
                        self.finish_proxy_batch();
                    }
                }
                ProxyEvent::Cancelled { source } => {
                    log::info!("proxy cancelled for {}", source.display());
                    self.proxy_active = None;
                    self.proxy_cancel = None;
                    self.proxy_batch = None;
                    self.proxy_queue.clear();
                    self.info(self.strings.toast_proxy_cancelled);
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Commands (IPC / tray / hotkeys)
    // -----------------------------------------------------------------------

    pub fn handle_command(&mut self, command: &str) {
        let command = command.trim();
        if let Some(category) = command.strip_prefix("motionbgs|") {
            self.remote_provider = Provider::MotionBgs;
            self.motionbgs_category =
                MotionBgsCategory::from_id(category).unwrap_or(MotionBgsCategory::All);
            self.remote_query.clear();
            self.nav = Nav::Explore;
            self.show_window();
            self.search_online(true);
            return;
        }

        if let Some(rest) = command.strip_prefix("apply|") {
            let mut parts = rest.splitn(2, '|');
            let path = parts.next().unwrap_or_default();
            let target = parts.next().unwrap_or("*");
            if !path.is_empty() {
                self.apply_media(Path::new(path), Some(target.to_string()));
            }
            return;
        }

        if let Some(path) = command.strip_prefix("proxy|") {
            if !path.is_empty() {
                self.start_proxy_for(PathBuf::from(path));
            }
            return;
        }

        match command {
            "next" => self.next_wallpaper(1),
            "prev" => self.next_wallpaper(-1),
            "pause" => {
                self.engine.set_user_paused(true);
                self.info(self.strings.toast_paused);
            }
            "resume" => {
                self.engine.set_user_paused(false);
                self.info(self.strings.toast_resumed);
            }
            "toggle-pause" => self.toggle_pause(),
            "stop" => self.stop_all(),
            "rescan" => {
                self.rescan();
                self.info(self.strings.scanning);
            }
            "proxy-all" => self.start_proxy_batch(),
            "proxies-clear" => {
                self.confirm_clear_proxies = false;
                self.clear_proxies();
            }
            "switcher" => self.open_switcher(),
            "show" => self.show_window(),
            "settings" => {
                self.nav = Nav::Settings;
                self.show_window();
            }
            "library" => {
                self.nav = Nav::Library;
                self.show_window();
            }
            "explore" => {
                self.nav = Nav::Explore;
                self.show_window();
            }
            "monitors" => {
                self.nav = Nav::Monitors;
                self.show_window();
            }
            "about" => {
                self.nav = Nav::About;
                self.show_window();
            }
            "quit" => self.request_quit(),
            other => log::warn!("unknown command: {other}"),
        }
    }

    pub fn show_window(&mut self) {
        self.hidden = false;
    }

    /// Hides the window in the notification area while keeping the process
    /// (engine, hotkeys, tray) alive. `apply_window_state` parks the native
    /// window off-screen and removes it from the taskbar on the next frame.
    pub fn hide_to_tray(&mut self) {
        if self.hidden {
            return;
        }
        log::info!("hiding window to the notification area");
        self.hidden = true;
    }

    pub fn open_switcher(&mut self) {
        if self.hud_open {
            self.hud_open = false;
            self.hud_apply_open = false;
            return;
        }
        self.hud_apply_open = false;
        self.hud_apply_index = 0;
        self.hud_focus_attempts = 45;
        let items = self.filtered_items();
        self.hud_filtered = !self.query.trim().is_empty()
            || self.filter != Filter::All
            || self.folder_filter.is_some();
        log::info!("quick switcher: opening with {} items", items.len());
        if items.is_empty() {
            self.error(self.strings.hud_empty);
            return;
        }
        self.hud_index = self
            .cfg
            .last_applied
            .as_ref()
            .and_then(|last| items.iter().position(|i| &i.path == last))
            .unwrap_or(0);
        self.hud_page_anim = (self.hud_index / HUD_PAGE_SIZE) as f32;
        self.hud_carousel = self.hud_index as f32;
        self.hud_items = items;
        self.hud_open = true;
    }

    pub fn request_quit(&mut self) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        log::info!("quit requested; watchdog will force exit in 3s if shutdown hangs");
        // Persist pending edits now: the watchdog can force-exit the process
        // before the debounced save in `update` gets a chance to run.
        self.save_now();
        let restore = self.cfg.restore_on_exit.then(|| {
            let originals: Vec<(String, String, Scaling)> = self
                .cfg
                .originals
                .iter()
                .map(|(key, path)| {
                    (
                        key.clone(),
                        path.clone(),
                        self.cfg
                            .original_scalings
                            .get(key)
                            .copied()
                            .unwrap_or(Scaling::Fill),
                    )
                })
                .collect();
            (originals, self.monitors.clone())
        });
        // The engine shutdown / wallpaper restore can block on a stuck mpv
        // process. Guarantee a real process exit, especially from the tray.
        let _ = std::thread::Builder::new()
            .name("aura-quit-watchdog".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                log::warn!("graceful quit timed out; forcing process exit");
                if let Some((originals, monitors)) = restore {
                    static_wallpaper::restore_snapshot(&originals, &monitors);
                }
                std::process::exit(0);
            });
    }

    /// Snapshot of the playback/library state the tray menu reflects.
    fn tray_state(&self) -> tray::TrayState {
        tray::TrayState {
            running: self.engine.running_count() > 0,
            paused: self.engine.is_paused(),
            library: !self.items.is_empty(),
        }
    }

    /// Keeps the tray menu in sync with the engine (Pause <-> Resume label and
    /// which actions make sense right now).
    fn sync_tray(&mut self) {
        let state = self.tray_state();
        if let Some(tray) = self.tray.as_mut() {
            tray.sync(state, self.strings);
        }
    }

    fn poll_tray(&mut self) {
        for action in tray::poll() {
            match action {
                TrayAction::Show => self.show_window(),
                TrayAction::Next => self.next_wallpaper(1),
                TrayAction::Prev => self.next_wallpaper(-1),
                TrayAction::TogglePause => self.toggle_pause(),
                TrayAction::Switcher => self.open_switcher(),
                TrayAction::Stop => self.stop_all(),
                TrayAction::Quit => self.request_quit(),
            }
        }
        self.sync_tray();
    }

    fn poll_hotkeys(&mut self) {
        let Some(hotkeys) = &self.hotkeys else {
            return;
        };
        let actions = hotkeys::poll(hotkeys);
        for action in actions {
            match action {
                HotkeyAction::Switcher => self.open_switcher(),
                HotkeyAction::Next => self.next_wallpaper(1),
                HotkeyAction::Prev => self.next_wallpaper(-1),
                HotkeyAction::TogglePause => self.toggle_pause(),
                HotkeyAction::Stop => self.stop_all(),
            }
        }
    }

    fn poll_ipc(&mut self) {
        for command in ipc::poll() {
            self.handle_command(&command);
        }
    }

    // -----------------------------------------------------------------------
    // Periodics
    // -----------------------------------------------------------------------

    fn tick_engine(&mut self) {
        if self.last_tick.elapsed() < Duration::from_millis(1200) {
            return;
        }
        self.last_tick = Instant::now();

        // Low-frequency refresh of the cached proxy index: the per-frame UI
        // path never touches the filesystem. If a proxy became invalid (source
        // changed/deleted or proxy file removed), swap playback back to the
        // original for the affected screens.
        if self.last_proxy_revalidate.elapsed() > Duration::from_secs(2) {
            self.last_proxy_revalidate = Instant::now();
            if self.proxies.revalidate() {
                self.sync_proxy_playback(None);
            }
        }

        // Engine::tick already enumerated the desktop; reuse that snapshot
        // instead of calling EnumDisplayMonitors a second time in this tick.
        let mut changed = self.engine.tick(&self.cfg);

        let fresh = self.engine.monitors().to_vec();
        if fresh.len() != self.monitors.len()
            || fresh.iter().zip(self.monitors.iter()).any(|(a, b)| {
                a.key != b.key || a.id != b.id || a.rect != b.rect || a.dpi != b.dpi
            })
        {
            self.monitors = fresh;
            // Keep per-monitor scaling selections in sync with reality.
            for monitor in &self.monitors {
                self.monitor_scaling
                    .entry(monitor.key.clone())
                    .or_insert_with(|| {
                        self.cfg
                            .assignment_for(&monitor.key)
                            .map(|a| a.scaling)
                            .unwrap_or(Scaling::Fill)
                    });
            }
            // A GPU driver update (or a port/dock change) renumbers the
            // display devices while Aura is running. Re-link the assignments
            // to the panels that are present now so the wallpaper follows the
            // screen instead of becoming an orphan entry.
            if self.cfg.reconcile_monitors(&self.monitors) {
                self.mark_dirty();
                // The tick above used the old keys, so the engine may not have
                // created the host for the re-linked monitor yet. Sync again
                // and restart that wallpaper within this same tick.
                changed.extend(self.engine.tick(&self.cfg));
                changed.sort();
                changed.dedup();
            }
        }

        if !changed.is_empty() {
            self.reapply_changed(&changed);
        }
    }

    fn poll_pause(&mut self) {
        self.pause_flags
            .store(pause_flags(&self.cfg), Ordering::Relaxed);
        self.watcher_busy
            .store(self.engine.running_count() > 0, Ordering::Relaxed);

        // The watcher thread does the expensive window enumeration; only the
        // newest snapshot matters, so drain without applying stale states.
        let mut latest = None;
        while let Ok(env) = self.pause_rx.try_recv() {
            latest = Some(env);
        }
        if let Some(mut env) = latest {
            // While a fullscreen app (usually a game) is in the foreground,
            // unregister the global shortcuts so they reach the game instead
            // of being swallowed by Windows. They are restored when the app
            // closes or loses fullscreen.
            if let Some(hotkeys) = self.hotkeys.as_mut() {
                hotkeys.set_enabled(hotkeys_enabled(env.fullscreen, self.hud_open));
            }
            if self.hud_open {
                env.fullscreen = false;
                env.fullscreen_monitors.clear();
            }
            self.engine.set_env(env, &self.cfg);
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        // When the drop lands on a screen of the Displays map, apply only to
        // that monitor; anywhere else keeps the "all monitors" behaviour.
        let target = if self.nav == Nav::Monitors {
            ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()))
                .and_then(|pos| {
                    self.monitor_map_rects
                        .iter()
                        .find(|(_, rect)| rect.contains(pos))
                        .map(|(key, _)| key.clone())
                })
        } else {
            None
        };
        let mut added_folder = false;
        for file in dropped {
            let Some(path) = file.path else {
                continue;
            };
            if path.is_dir() {
                self.cfg.add_library_dir(path);
                added_folder = true;
            } else if crate::config::is_supported_media(&path) {
                self.apply_media(&path, target.clone());
            }
        }
        if added_folder {
            self.mark_dirty();
            self.rescan();
            self.info(self.strings.toast_folder_added);
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) {
            // The X button (and "Close window" from the taskbar) hides Aura in
            // the notification area instead of exiting. A real exit only comes
            // from the tray's "Quit", or from Windows shutting the session
            // down (WM_QUERYENDSESSION / WM_ENDSESSION).
            if self.cfg.close_to_tray && !self.quitting && !win::system_shutdown_requested() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hide_to_tray();
            } else {
                self.request_quit();
            }
        }
    }

    fn apply_window_state(&mut self, frame: &eframe::Frame) {
        if self.main_hwnd.is_none() {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = frame.window_handle() {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    let raw = win32.hwnd.get();
                    self.main_hwnd = Some(raw);
                    win::prepare_window(windows::Win32::Foundation::HWND(raw as *mut _));
                }
            }
        }
        let want_parked = self.hidden;
        if self.parked != Some(want_parked) {
            if let Some(hwnd) = self.main_hwnd {
                win::park_window(
                    windows::Win32::Foundation::HWND(hwnd as *mut _),
                    want_parked,
                );
                self.parked = Some(want_parked);
            }
        }
    }
}

impl eframe::App for AuraApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // A transparent surface lets the desktop show through the configured
        // opacity. Every buffer rendered before the window is revealed must be
        // opaque instead: if DWM composites a stale one while showing the
        // window, it would otherwise flash the white default surface.
        if self.startup_frames < OPAQUE_CLEAR_FRAMES {
            let [r, g, b, _] = theme::palette().bg.to_array();
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 0.0]
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.startup_done {
            self.startup_done = true;
            if self.cfg.start_hidden {
                self.hidden = true;
            }
        }

        if !self.restore_done {
            self.restore_done = true;
            self.restore_assignments();
            self.update_accent_from_last();
        }

        if let Some(at) = self.update_toast_at {
            if Instant::now() >= at {
                self.notify_update();
            }
        }

        // Defer match-based commands until the library has been scanned.
        if let Some(action) = self.initial_action.clone() {
            let needs_library = action == "next" || action == "prev";
            if !needs_library || !self.scanning {
                self.initial_action = None;
                self.handle_command(&action);
            }
        }

        // Pick up an ffmpeg installed/removed after startup without restarting:
        // re-check when the window regains focus or while Settings is open.
        let focused = ctx
            .input(|input| input.viewport().focused.unwrap_or(false));
        let focus_gained = focused && !self.window_was_focused;
        self.window_was_focused = focused;
        if (focus_gained || self.nav == Nav::Settings)
            && self.last_ffmpeg_refresh.elapsed() > Duration::from_millis(1500)
        {
            self.refresh_ffmpeg();
            self.last_ffmpeg_refresh = Instant::now();
        }

        self.poll_ipc();
        self.poll_tray();
        self.poll_hotkeys();
        self.poll_thumbs(ctx);
        self.poll_install();
        self.poll_ffmpeg();
        if let Ok(version) = self.mpv_version_rx.try_recv() {
            self.mpv_version = version;
        }
        self.handle_dropped_files(ctx);
        self.handle_close_request(ctx);

        while let Ok(event) = self.scan_rx.try_recv() {
            match event {
                ScanEvent::Progress { seq } if seq == self.scan_seq => {}
                ScanEvent::Done { seq, items } if seq == self.scan_seq => {
                    self.items = items;
                    self.scanning = false;
                    self.scan_cancel = None;
                    self.invalidate_filter();
                }
                ScanEvent::Failed { seq, error } if seq == self.scan_seq => {
                    self.scanning = false;
                    self.scan_cancel = None;
                    self.error(error);
                }
                // Stale event from a scan superseded by `rescan`.
                _ => {}
            }
        }

        while let Ok(result) = self.remote_rx.try_recv() {
            // Ignore results from a search the user already replaced.
            if result.seq != self.remote_seq {
                continue;
            }
            self.remote_loading = false;
            match result.result {
                Ok(mut items) => {
                    if result.page <= 1 {
                        self.remote = Arc::new(Vec::new());
                    }
                    Arc::make_mut(&mut self.remote).append(&mut items);
                    self.remote_page = result.page;
                }
                Err(error) => {
                    log::warn!("catalog search failed: {error}");
                    self.remote_error = Some(error);
                }
            }
        }

        while let Ok(event) = self.download_rx.try_recv() {
            match event {
                DownloadEvent::Progress {
                    id,
                    downloaded,
                    total,
                } => {
                    self.download_progress.insert(id, (downloaded, total));
                }
                DownloadEvent::Cancelled { id } => {
                    log::info!("download cancelled: {id}");
                    self.downloading.remove(&id);
                    self.download_progress.remove(&id);
                    self.download_cancel.remove(&id);
                    self.info(self.strings.toast_download_cancelled);
                }
                DownloadEvent::Done {
                    id,
                    path,
                    apply,
                    target,
                    title,
                } => {
                    match path {
                        Ok(path) => {
                            self.info(format!(
                                "{}: {}",
                                self.strings.toast_download_done, title
                            ));
                            if let Some(item) = scanner::item_for(&path) {
                                if !self.items.iter().any(|i| i.path == item.path) {
                                    self.items.insert(0, item);
                                    self.invalidate_filter();
                                }
                            }
                            if apply {
                                self.apply_media(&path, target);
                            }
                        }
                        Err(error) => {
                            self.error(format!("{}: {error}", self.strings.download_failed));
                        }
                    }
                    self.downloading.remove(&id);
                    self.download_progress.remove(&id);
                    self.download_cancel.remove(&id);
                }
            }
        }

        if self.nav == Nav::Explore && !self.explore_loaded {
            self.search_online(true);
        }

        self.poll_proxies();
        self.tick_engine();
        self.poll_pause();
        self.sync_tray();
        self.poll_accent();
        self.poll_updates(ctx);

        // Re-apply the palette on the first frame: `AuraApp::new` runs before
        // egui knows the system theme. `theme::apply` is idempotent and also
        // sends the native window theme, which is only applied once the
        // viewport exists.
        if !self.theme_synced || self.accent != self.applied_accent {
            theme::apply(ctx, self.accent);
            self.applied_accent = self.accent;
            self.theme_synced = true;
        }

        if self.hud_open {
            self.hud_viewport(ctx);
        }

        super::ui::main_ui(self, ctx);
        self.apply_window_state(_frame);

        if let Some(hwnd) = self.main_hwnd {
            let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
            win::apply_rounded_corners(
                windows::Win32::Foundation::HWND(hwnd as *mut _),
                maximized,
            );
        }

        if self.dirty && self.last_edit.elapsed() > Duration::from_millis(800) {
            self.save_now();
        }

        if self.quitting {
            log::info!("quit: stopping engine");
            self.engine.shutdown();
            log::info!("quit: engine stopped");
            if self.cfg.restore_on_exit {
                self.restore_originals();
            }
            self.save_now();
            log::info!("quit: exiting");
            std::process::exit(0);
        }

        while self
            .toasts
            .front()
            .is_some_and(|toast| Instant::now() > toast.until)
        {
            self.toasts.pop_front();
            if let Some(next) = self.toasts.front_mut() {
                next.until = Instant::now() + next.duration;
            }
        }

        // Reveal the window only after several fully themed frames have been
        // presented. Viewport commands are applied before the current frame is
        // painted, so the window shows an already painted buffer; the extra
        // frame (vs. the old two) covers slow first swaps (shader compilation).
        if !self.revealed {
            if self.startup_frames >= REVEAL_AFTER_FRAMES {
                self.revealed = true;
                if !self.hidden {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                }
            } else {
                ctx.request_repaint();
            }
        }

        // Frames already presented. `clear_color` runs before `update`, so it
        // sees the number of frames that are on screen, not the current one.
        if self.startup_frames <= OPAQUE_CLEAR_FRAMES {
            self.startup_frames = self.startup_frames.saturating_add(1);
        }

        // Animate only when something is actually moving. egui repaints on
        // input by itself, so a static page can idle at 5 Hz instead of 60.
        let busy = self.scanning
            || self.remote_loading
            || self.installing
            || self.update_checking
            || self.update_downloading
            || self.proxy_busy()
            || self.ffmpeg_installing
            || !self.toasts.is_empty();
        let interval = if self.hud_open {
            if self.hud_animating || self.hud_focus_attempts > 0 {
                16
            } else {
                100
            }
        } else if self.hidden {
            700
        } else if busy {
            50
        } else {
            200
        };
        ctx.request_repaint_after(Duration::from_millis(interval));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.engine.shutdown();
        if self.cfg.restore_on_exit {
            self.restore_originals();
        }
        self.save_now();
    }
}

impl Drop for AuraApp {
    fn drop(&mut self) {
        self.engine.shutdown();
        let _ = self.cfg.save();
    }
}

pub fn run(hidden: bool, action: Option<String>) -> anyhow::Result<()> {
    // `start_hidden` affects how the viewport is created, so read it before
    // building the window. Avoids briefly flashing a normal window on screen
    // when the user asked Aura to start minimized.
    let hidden = hidden || crate::config::Config::load().start_hidden;
    let icon = egui::IconData {
        rgba: tray::icon_rgba(),
        width: 32,
        height: 32,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Aura Engine")
        .with_inner_size([1240.0, 800.0])
        .with_min_inner_size([900.0, 560.0])
        .with_icon(Arc::new(icon))
        .with_decorations(false)
        .with_transparent(true)
        // A normal launch stays hidden until the first themed frame has been
        // rendered; `--hidden` keeps the window visible but parked off-screen
        // so eframe keeps pumping its event loop for the tray and engine.
        .with_visible(hidden);
    if hidden {
        viewport = viewport.with_position([-32000.0, -32000.0]);
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: !hidden,
        ..Default::default()
    };

    eframe::run_native(
        "Aura Engine",
        options,
        Box::new(move |cc| Ok(Box::new(AuraApp::new(cc, hidden, action)))),
    )
    .map_err(|err| anyhow::anyhow!("{err}"))
}


#[cfg(test)]
mod tests {
    use super::{
        assigned_display_numbers, pause_flags, step_index, PAUSE_BATTERY, PAUSE_FULLSCREEN,
        PAUSE_OCCLUSION,
    };
    use crate::config::{Assignment, Config, Scaling};
    use crate::platform::win::{MonitorInfo, RectI};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn monitor(key: &str, ordinal: u32) -> MonitorInfo {
        MonitorInfo {
            key: key.to_string(),
            id: String::new(),
            ordinal,
            name: String::new(),
            rect: RectI {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work: RectI {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            primary: false,
            dpi: 96,
        }
    }

    const LG: &str = r"\\?\DISPLAY#GSM5C8A#5&D89A054&1&UID4353";

    #[test]
    fn display_badges_follow_each_monitor_assignment() {
        let mut assignments = BTreeMap::new();
        assignments.insert(
            r"\\.\DISPLAY1".to_string(),
            Assignment::new(PathBuf::from("C:/a.jpg"), Scaling::Fill),
        );
        assignments.insert(
            r"\\.\DISPLAY2".to_string(),
            Assignment::new(PathBuf::from("C:/b.jpg"), Scaling::Fill),
        );
        let monitors = vec![monitor(r"\\.\DISPLAY1", 1), monitor(r"\\.\DISPLAY2", 2)];
        assert_eq!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/a.jpg")),
            vec![1]
        );
        assert_eq!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/b.jpg")),
            vec![2]
        );
    }

    #[test]
    fn display_badges_expand_wildcards_and_ignore_disconnected_keys() {
        let mut assignments = BTreeMap::new();
        assignments.insert(
            "*".to_string(),
            Assignment::new(PathBuf::from("C:/both.jpg"), Scaling::Fill),
        );
        assignments.insert(
            r"\\.\DISPLAY7".to_string(),
            Assignment::new(PathBuf::from("C:/away.jpg"), Scaling::Fill),
        );
        let monitors = vec![monitor(r"\\.\DISPLAY1", 1), monitor(r"\\.\DISPLAY2", 2)];
        assert_eq!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/both.jpg")),
            vec![1, 2]
        );
        // A disconnected device name is not a valid screen any more: after a
        // driver update its number may belong to another panel.
        assert!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/away.jpg")).is_empty()
        );
        assert!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/none.jpg")).is_empty()
        );
    }

    #[test]
    fn display_badges_match_a_renumbered_panel_by_identity() {
        let mut assignments = BTreeMap::new();
        let mut assignment = Assignment::new(PathBuf::from("C:/a.jpg"), Scaling::Fill);
        assignment.monitor_id = LG.to_string();
        // Saved before the GPU driver update renamed DISPLAY1 -> DISPLAY6.
        assignments.insert(r"\\.\DISPLAY1".to_string(), assignment);

        let mut renumbered = monitor(r"\\.\DISPLAY6", 1);
        renumbered.id = LG.to_string();
        let monitors = vec![renumbered, monitor(r"\\.\DISPLAY7", 2)];
        assert_eq!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/a.jpg")),
            vec![1]
        );
        // Only the screen that actually has the wallpaper is marked.
        assert!(
            assigned_display_numbers(&assignments, &monitors, Path::new("C:/b.jpg")).is_empty()
        );
    }

    #[test]
    fn stepping_without_current_uses_last_for_previous() {
        assert_eq!(step_index(None, 1, 5), 0);
        assert_eq!(step_index(None, -1, 5), 4);
        assert_eq!(step_index(Some(0), -1, 5), 4);
        assert_eq!(step_index(Some(4), 1, 5), 0);
        assert_eq!(step_index(Some(2), 2, 5), 4);
        assert_eq!(step_index(None, 1, 0), 0);
    }

    #[test]
    fn pause_flags_only_include_enabled_checks() {
        let mut cfg = Config::default();
        cfg.pause_on_fullscreen = true;
        cfg.pause_on_occlusion = false;
        cfg.pause_on_battery = true;
        assert_eq!(pause_flags(&cfg), PAUSE_FULLSCREEN | PAUSE_BATTERY);
        cfg.pause_on_fullscreen = false;
        cfg.pause_on_battery = false;
        assert_eq!(pause_flags(&cfg), 0);
        cfg.pause_on_occlusion = true;
        assert_eq!(pause_flags(&cfg), PAUSE_OCCLUSION);
    }
}

#[cfg(test)]
mod hotkey_tests {
    use super::hotkeys_enabled;

    #[test]
    fn shortcuts_are_suspended_for_fullscreen_apps() {
        assert!(!hotkeys_enabled(true, false));
        assert!(hotkeys_enabled(false, false));
        // The quick switcher is our own fullscreen viewport.
        assert!(hotkeys_enabled(true, true));
    }
}
