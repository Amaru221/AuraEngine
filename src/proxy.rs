//! On-demand 1080p proxies for 4K videos.
//!
//! A proxy is a derived 1080p H.264 copy of a source video, stored in the
//! cache folder (`cache/proxies/<hash>.mp4`) and indexed by `index.json`. The
//! original file is never modified. Proxies are generated only when the user
//! asks for them (per item or for the whole library) with ffmpeg, using the
//! GPU encoder (NVENC/QSV/AMF) when available and libx264 otherwise.
//!
//! mpv decodes far fewer pixels from a 1080p file than from a 4K one, which is
//! where most of the live wallpaper GPU usage comes from on 1080p screens.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, anyhow};
use crossbeam_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};

use crate::util;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const PROXY_MAX_WIDTH: u32 = 1920;
const PROXY_MAX_HEIGHT: u32 = 1080;
const PROXY_VERSION: u32 = 1;

/// Result of probing a source video with ffmpeg.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaProbe {
    pub width: u32,
    pub height: u32,
    pub duration_s: f64,
}

/// One generated proxy, tied to the source file it was made from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProxyEntry {
    pub source: PathBuf,
    /// File name inside `cache/proxies`.
    pub file: String,
    pub source_size: u64,
    pub source_modified_ms: u128,
    pub width: u32,
    pub height: u32,
    pub encoder: String,
    pub created_at_ms: u128,
}

/// A source that was probed and is already 1920x1080 or smaller, so it never
/// needs a proxy. Remembered so the card does not keep offering the action.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeEntry {
    pub source_size: u64,
    pub source_modified_ms: u128,
    pub width: u32,
    pub height: u32,
}

/// Persistent index of generated proxies and known native-1080p sources.
///
/// Valid proxy paths, valid native marks and the total cache size are kept in
/// memory so the UI hot path (every visible card, every repaint) performs no
/// filesystem I/O. `revalidate()` refreshes those caches periodically and on
/// demand (after external changes).
#[derive(Clone, Debug)]
pub struct ProxyStore {
    root: PathBuf,
    entries: BTreeMap<PathBuf, ProxyEntry>,
    native: BTreeMap<PathBuf, NativeEntry>,
    /// Resolved absolute proxy path per valid source.
    proxy_paths: HashMap<PathBuf, PathBuf>,
    /// Valid native-1080p marks (source still matches its fingerprint).
    native_valid: HashSet<PathBuf>,
    /// Cached sum of proxy file sizes.
    total_bytes: u64,
}

impl Default for ProxyStore {
    fn default() -> Self {
        Self::empty(Self::dir())
    }
}

impl ProxyStore {
    pub fn dir() -> PathBuf {
        util::cache_root().join("proxies")
    }

    fn empty(root: PathBuf) -> Self {
        Self {
            root,
            entries: BTreeMap::new(),
            native: BTreeMap::new(),
            proxy_paths: HashMap::new(),
            native_valid: HashSet::new(),
            total_bytes: 0,
        }
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("index.json")
    }

    fn native_path(&self) -> PathBuf {
        self.root.join("native.json")
    }

    /// File name for a proxy; tied to the source identity so a changed or
    /// replaced source never reuses a stale proxy.
    pub fn proxy_file_name(source: &Path, size: u64, modified_ms: u128) -> String {
        let seed = format!(
            "{}|{}|{}|{}x{}|v{}",
            source.to_string_lossy(),
            size,
            modified_ms,
            PROXY_MAX_WIDTH,
            PROXY_MAX_HEIGHT,
            PROXY_VERSION
        );
        format!("{}.mp4", util::cache_key_for_text(&seed))
    }

    pub fn load() -> Self {
        Self::load_from(&Self::dir())
    }

    fn load_from(root: &Path) -> Self {
        let mut store = Self::empty(root.to_path_buf());
        let mut pruned = false;
        if let Ok(raw) = std::fs::read_to_string(store.index_path()) {
            match serde_json::from_str::<BTreeMap<PathBuf, ProxyEntry>>(&raw) {
                Ok(entries) => {
                    for (key, entry) in entries {
                        let size = (entry.source == key)
                            .then(|| Self::proxy_file_size(&store.root, &entry))
                            .flatten();
                        if let Some(size) = size {
                            store.total_bytes += size;
                            store
                                .proxy_paths
                                .insert(key.clone(), store.root.join(&entry.file));
                            store.entries.insert(key, entry);
                        } else {
                            pruned = true;
                        }
                    }
                }
                Err(err) => {
                    log::warn!("invalid proxy index ({err}); rebuilding");
                    pruned = true;
                }
            }
        }
        if let Ok(raw) = std::fs::read_to_string(store.native_path()) {
            match serde_json::from_str::<BTreeMap<PathBuf, NativeEntry>>(&raw) {
                Ok(native) => {
                    for (key, entry) in native {
                        if Self::native_matches(&key, &entry) {
                            store.native_valid.insert(key.clone());
                            store.native.insert(key, entry);
                        } else {
                            pruned = true;
                        }
                    }
                }
                Err(err) => {
                    log::warn!("invalid native-1080p index ({err}); rebuilding");
                    pruned = true;
                }
            }
        }
        store.cleanup_leftovers();
        if pruned {
            let _ = store.save();
        }
        store
    }

    pub fn save(&self) -> Result<()> {
        std::fs::create_dir_all(&self.root).context("create proxy cache dir")?;
        write_json(&self.index_path(), &self.entries)?;
        write_json(&self.native_path(), &self.native)?;
        Ok(())
    }

    /// Removes half-written files and orphaned proxies not in the index.
    fn cleanup_leftovers(&self) {
        let Ok(read) = std::fs::read_dir(&self.root) else {
            return;
        };
        let known: HashSet<&str> = self
            .entries
            .values()
            .map(|entry| entry.file.as_str())
            .collect();
        for entry in read.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".mp4") {
                continue;
            }
            if name.contains(".part.") || !known.contains(name.as_str()) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    /// Size of the proxy file when both the proxy and the source fingerprint
    /// are still valid.
    fn proxy_file_size(root: &Path, entry: &ProxyEntry) -> Option<u64> {
        let proxy_meta = std::fs::metadata(root.join(&entry.file)).ok()?;
        if proxy_meta.len() == 0 {
            return None;
        }
        let (size, modified_ms) = file_stamp(&entry.source)?;
        (size == entry.source_size && modified_ms == entry.source_modified_ms)
            .then_some(proxy_meta.len())
    }

    fn native_matches(source: &Path, entry: &NativeEntry) -> bool {
        file_stamp(source)
            .is_some_and(|(size, ms)| size == entry.source_size && ms == entry.source_modified_ms)
    }

    /// Absolute path of the proxy for `source`, when it exists and matches.
    /// Pure in-memory lookup; call `revalidate()` to refresh external changes.
    pub fn proxy_path(&self, source: &Path) -> Option<PathBuf> {
        self.proxy_paths.get(source).cloned()
    }

    pub fn contains(&self, source: &Path) -> bool {
        self.proxy_paths.contains_key(source)
    }

    /// True when `source` was probed and is already 1920x1080 or smaller.
    pub fn is_native(&self, source: &Path) -> bool {
        self.native_valid.contains(source)
    }

    /// Remembers that `source` does not need a proxy.
    pub fn mark_native(&mut self, source: &Path, width: u32, height: u32) {
        let Some((size, modified_ms)) = file_stamp(source) else {
            return;
        };
        let entry = NativeEntry {
            source_size: size,
            source_modified_ms: modified_ms,
            width,
            height,
        };
        self.native.insert(source.to_path_buf(), entry);
        self.native_valid.insert(source.to_path_buf());
        if let Err(err) = self.save() {
            log::warn!("save native-1080p index: {err:#}");
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Cached total size of all valid proxies; no filesystem access.
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Stores an entry, writes the index and returns the proxy path.
    pub fn insert(&mut self, entry: ProxyEntry) -> Result<PathBuf> {
        let path = self.root.join(&entry.file);
        let old_size = self
            .proxy_paths
            .get(&entry.source)
            .and_then(|old| std::fs::metadata(old).ok())
            .map(|meta| meta.len())
            .unwrap_or(0);
        let new_size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
        self.proxy_paths.insert(entry.source.clone(), path.clone());
        self.entries.insert(entry.source.clone(), entry);
        self.total_bytes = self.total_bytes.saturating_sub(old_size) + new_size;
        self.save()?;
        Ok(path)
    }

    /// Deletes the proxy file and its index entry.
    pub fn remove(&mut self, source: &Path) -> bool {
        let Some(entry) = self.entries.remove(source) else {
            return false;
        };
        if let Some(path) = self.proxy_paths.remove(source)
            && let Ok(meta) = std::fs::metadata(&path)
        {
            self.total_bytes = self.total_bytes.saturating_sub(meta.len());
        }
        remove_file_soon(self.root.join(&entry.file));
        let _ = self.save();
        true
    }

    /// Deletes every proxy. Returns how many entries were removed.
    pub fn clear(&mut self) -> usize {
        let count = self.entries.len();
        for entry in self.entries.values() {
            remove_file_soon(self.root.join(&entry.file));
        }
        self.entries.clear();
        self.proxy_paths.clear();
        self.total_bytes = 0;
        let _ = self.save();
        count
    }

    /// Re-checks every cached proxy/native mark against the filesystem. Drops
    /// entries whose source changed/disappeared or whose proxy file is missing,
    /// deletes stale proxy files and persists the pruned index. Returns true
    /// when anything was invalidated. Intended to run periodically (low
    /// frequency), never from the per-frame UI path.
    pub fn revalidate(&mut self) -> bool {
        let mut changed = false;
        let previous_entries = std::mem::take(&mut self.entries);
        self.proxy_paths.clear();
        self.total_bytes = 0;
        for (source, entry) in previous_entries {
            if let Some(size) = Self::proxy_file_size(&self.root, &entry) {
                self.total_bytes += size;
                self.proxy_paths
                    .insert(source.clone(), self.root.join(&entry.file));
                self.entries.insert(source, entry);
            } else {
                log::info!(
                    "proxy invalidated (source changed or proxy missing): {}",
                    source.display()
                );
                remove_file_soon(self.root.join(&entry.file));
                changed = true;
            }
        }
        let previous_native = std::mem::take(&mut self.native);
        self.native_valid.clear();
        for (source, entry) in previous_native {
            if Self::native_matches(&source, &entry) {
                self.native_valid.insert(source.clone());
                self.native.insert(source, entry);
            } else {
                log::info!("native-1080p mark invalidated: {}", source.display());
                changed = true;
            }
        }
        if changed {
            let _ = self.save();
        }
        changed
    }
}

/// Size and modification time (ms since epoch) of a file, in one metadata call.
fn file_stamp(path: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    let modified_ms = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some((meta.len(), modified_ms))
}

/// Writes a JSON index atomically (temp file + rename).
fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let json = serde_json::to_string_pretty(value).context("serialize proxy index")?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).context("write proxy index")?;
    std::fs::rename(&tmp, path).context("replace proxy index")?;
    Ok(())
}

/// Removes a cache file, retrying briefly in the background if mpv still has
/// it open (Windows refuses to delete files in use; the swap back to the
/// original is asynchronous over IPC).
fn remove_file_soon(path: PathBuf) {
    if std::fs::remove_file(&path).is_ok() {
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if std::fs::remove_file(&path).is_ok() || !path.exists() {
                return;
            }
        }
    });
}

/// True for monitors where a 1080p proxy is not an upscale (1080p or less).
pub fn monitor_fits_proxy(width: i32, height: i32) -> bool {
    width > 0 && height > 0 && width <= PROXY_MAX_WIDTH as i32 && height <= PROXY_MAX_HEIGHT as i32
}

/// Resolves ffmpeg: configured path, next to the executable, in Aura's bin
/// folder, or on PATH.
pub fn resolve_ffmpeg(configured: Option<&Path>) -> Option<PathBuf> {
    if let Some(path) = configured
        && path.is_file()
    {
        return Some(path.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("ffmpeg.exe");
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    for candidate in [
        util::bin_dir().join("ffmpeg.exe"),
        util::bin_dir().join("ffmpeg").join("ffmpeg.exe"),
    ] {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    crate::engine::mpv::which("ffmpeg.exe")
}

/// Detects the best H.264 encoder available in `ffmpeg`: hardware encoders
/// first, CPU libx264 as the universal fallback.
pub fn detect_encoder(ffmpeg: &Path) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let output = Command::new(ffmpeg)
        .arg("-hide_banner")
        .arg("-encoders")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for encoder in ["h264_nvenc", "h264_qsv", "h264_amf", "libx264"] {
        if text
            .lines()
            .any(|line| line.split_whitespace().any(|token| token == encoder))
        {
            return Some(encoder.to_string());
        }
    }
    None
}

/// Friendly encoder name for the UI.
pub fn encoder_label(encoder: &str) -> &'static str {
    match encoder {
        "h264_nvenc" => "NVIDIA NVENC (GPU)",
        "h264_qsv" => "Intel Quick Sync (GPU)",
        "h264_amf" => "AMD AMF (GPU)",
        _ => "CPU (libx264)",
    }
}

/// ffmpeg `-vf` scale expression: fit inside 1920x1080, never upscale, even
/// dimensions as required by H.264.
pub fn scale_filter(width: u32, height: u32) -> String {
    let factor = (PROXY_MAX_WIDTH as f64 / width as f64)
        .min(PROXY_MAX_HEIGHT as f64 / height as f64)
        .min(1.0);
    let target_w = (((width as f64 * factor).round() as u32).max(2)) & !1;
    let target_h = (((height as f64 * factor).round() as u32).max(2)) & !1;
    format!("scale={target_w}:{target_h}:flags=lanczos")
}

/// Reads resolution and duration from ffmpeg's `-i` output.
pub fn probe(ffmpeg: &Path, source: &Path) -> Result<MediaProbe> {
    use std::os::windows::process::CommandExt;
    let output = Command::new(ffmpeg)
        .arg("-hide_banner")
        .arg("-nostdin")
        .arg("-i")
        .arg(source)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .context("run ffmpeg probe")?;
    let text = String::from_utf8_lossy(&output.stderr);
    parse_probe(&text)
}

pub fn parse_probe(stderr: &str) -> Result<MediaProbe> {
    let duration_s = stderr
        .lines()
        .find_map(|line| {
            let idx = line.find("Duration:")?;
            let rest = line[idx + "Duration:".len()..].trim_start();
            let time = rest.split(',').next()?.trim();
            parse_hms(time)
        })
        .ok_or_else(|| anyhow!("video duration not found"))?;
    let mut width = 0u32;
    let mut height = 0u32;
    for line in stderr.lines().filter(|line| line.contains("Video:")) {
        for token in line
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '(' | ')' | ':'))
        {
            if let Some((w, h)) = parse_dims(token) {
                width = w;
                height = h;
                break;
            }
        }
        if width > 0 {
            break;
        }
    }
    if width == 0 || height == 0 {
        return Err(anyhow!("no video stream found"));
    }
    Ok(MediaProbe {
        width,
        height,
        duration_s,
    })
}

fn parse_hms(text: &str) -> Option<f64> {
    let mut parts = text.split(':');
    let hours: f64 = parts.next()?.trim().parse().ok()?;
    let minutes: f64 = parts.next()?.trim().parse().ok()?;
    let seconds: f64 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() || !(0.0..60.0).contains(&minutes) || !(0.0..60.0).contains(&seconds)
    {
        return None;
    }
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

fn parse_dims(token: &str) -> Option<(u32, u32)> {
    let (w, h) = token.split_once('x')?;
    if w.is_empty()
        || h.is_empty()
        || !w.chars().all(|c| c.is_ascii_digit())
        || !h.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let w: u32 = w.parse().ok()?;
    let h: u32 = h.parse().ok()?;
    (w >= 64 && h >= 64).then_some((w, h))
}

// ---------------------------------------------------------------------------
// Background generation worker
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProxyUiState {
    /// No proxy yet; the user can request one.
    Available,
    Queued,
    Building(f32),
    Ready,
    /// Video is already 1080p or smaller; no proxy is needed.
    Native,
}

pub enum ProxyEvent {
    Progress {
        source: PathBuf,
        fraction: f32,
    },
    Done {
        source: PathBuf,
        entry: ProxyEntry,
    },
    /// Source is already 1920x1080 or smaller.
    Skipped {
        source: PathBuf,
        width: u32,
        height: u32,
    },
    Cancelled {
        source: PathBuf,
    },
    Failed {
        source: PathBuf,
        error: String,
    },
}

pub struct ProxyJob {
    pub source: PathBuf,
    pub ffmpeg: PathBuf,
    /// Empty means "detect on the worker thread".
    pub encoder: String,
    pub cancel: Arc<AtomicBool>,
}

/// Spawns the single background proxy worker and returns the job sender and
/// the event receiver.
pub fn spawn_worker() -> (Sender<ProxyJob>, Receiver<ProxyEvent>) {
    let (job_tx, job_rx) = crossbeam_channel::unbounded::<ProxyJob>();
    let (event_tx, event_rx) = crossbeam_channel::unbounded::<ProxyEvent>();
    std::thread::Builder::new()
        .name("aura-proxy".into())
        .spawn(move || {
            while let Ok(job) = job_rx.recv() {
                run_job(&job, &event_tx);
            }
        })
        .ok();
    (job_tx, event_rx)
}

fn run_job(job: &ProxyJob, tx: &Sender<ProxyEvent>) {
    let source = job.source.clone();
    if job.cancel.load(Ordering::Relaxed) {
        let _ = tx.send(ProxyEvent::Cancelled { source });
        return;
    }
    let meta = match std::fs::metadata(&source) {
        Ok(meta) => meta,
        Err(err) => {
            let _ = tx.send(ProxyEvent::Failed {
                source,
                error: err.to_string(),
            });
            return;
        }
    };
    let size = meta.len();
    let modified_ms = util::modified_ms(&source);
    let probe = match probe(&job.ffmpeg, &source) {
        Ok(probe) => probe,
        Err(err) => {
            let _ = tx.send(ProxyEvent::Failed {
                source,
                error: format!("{err:#}"),
            });
            return;
        }
    };
    if probe.width <= PROXY_MAX_WIDTH && probe.height <= PROXY_MAX_HEIGHT {
        if job.cancel.load(Ordering::Relaxed) {
            let _ = tx.send(ProxyEvent::Cancelled { source });
        } else {
            let _ = tx.send(ProxyEvent::Skipped {
                source,
                width: probe.width,
                height: probe.height,
            });
        }
        return;
    }
    let file = ProxyStore::proxy_file_name(&source, size, modified_ms);
    let dir = ProxyStore::dir();
    if let Err(err) = std::fs::create_dir_all(&dir) {
        let _ = tx.send(ProxyEvent::Failed {
            source,
            error: err.to_string(),
        });
        return;
    }
    let final_path = dir.join(&file);
    let part_path = dir.join(format!("{file}.part.mp4"));
    let scale = scale_filter(probe.width, probe.height);

    let mut encoder = if job.encoder.is_empty() {
        detect_encoder(&job.ffmpeg).unwrap_or_else(|| "libx264".into())
    } else {
        job.encoder.clone()
    };
    let mut result = encode(
        job,
        &source,
        &part_path,
        &scale,
        &encoder,
        probe.duration_s,
        tx,
    );

    // Hardware encoders can fail on unusual drivers/inputs. Retry once with
    // the universal CPU encoder instead of failing the whole job.
    if result.is_err() && !job.cancel.load(Ordering::Relaxed) && encoder != "libx264" {
        log::warn!("proxy encode with {encoder} failed; retrying with libx264");
        let _ = std::fs::remove_file(&part_path);
        encoder = "libx264".into();
        result = encode(
            job,
            &source,
            &part_path,
            &scale,
            &encoder,
            probe.duration_s,
            tx,
        );
    }

    if job.cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&part_path);
        let _ = tx.send(ProxyEvent::Cancelled { source });
        return;
    }
    match result {
        Ok(()) => {
            let _ = std::fs::remove_file(&final_path);
            if let Err(err) = std::fs::rename(&part_path, &final_path) {
                let _ = std::fs::remove_file(&part_path);
                let _ = tx.send(ProxyEvent::Failed {
                    source,
                    error: err.to_string(),
                });
                return;
            }
            let entry = ProxyEntry {
                source: source.clone(),
                file,
                source_size: size,
                source_modified_ms: modified_ms,
                width: probe.width,
                height: probe.height,
                encoder,
                created_at_ms: util::now_ms(),
            };
            let _ = tx.send(ProxyEvent::Done { source, entry });
        }
        Err(err) => {
            let _ = std::fs::remove_file(&part_path);
            let _ = tx.send(ProxyEvent::Failed {
                source,
                error: format!("{err:#}"),
            });
        }
    }
}

/// Parses one line of `ffmpeg -progress pipe:1` output (`out_time_us=` or the
/// historical `out_time_ms=`, both in microseconds) into a 0..=1 fraction of
/// the video duration.
fn parse_progress_fraction(line: &str, duration_s: f64) -> Option<f32> {
    if !(duration_s.is_finite() && duration_s > 0.0) {
        return None;
    }
    let raw = line
        .strip_prefix("out_time_us=")
        .or_else(|| line.strip_prefix("out_time_ms="))?;
    let micros = raw.trim().parse::<f64>().ok()?;
    if !micros.is_finite() || micros < 0.0 {
        return None;
    }
    Some((micros / 1_000_000.0 / duration_s).clamp(0.0, 1.0) as f32)
}

fn encode(
    job: &ProxyJob,
    source: &Path,
    output: &Path,
    scale: &str,
    encoder: &str,
    duration_s: f64,
    tx: &Sender<ProxyEvent>,
) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new(&job.ffmpeg);
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-nostdin")
        .arg("-y")
        .arg("-progress")
        .arg("pipe:1")
        .arg("-i")
        .arg(source)
        .arg("-map")
        .arg("0:v:0")
        .arg("-map")
        .arg("0:a:0?")
        .arg("-sn")
        .arg("-dn")
        .arg("-vf")
        .arg(scale)
        .arg("-c:v")
        .arg(encoder);
    match encoder {
        "h264_nvenc" => {
            cmd.args([
                "-preset",
                "p5",
                "-tune",
                "hq",
                "-rc",
                "vbr",
                "-cq",
                "21",
                "-b:v",
                "0",
                "-profile:v",
                "high",
            ]);
        }
        "h264_qsv" => {
            cmd.args(["-preset", "medium", "-global_quality", "21"]);
        }
        "h264_amf" => {
            cmd.args([
                "-quality", "balanced", "-rc", "cqp", "-qp_i", "21", "-qp_p", "23",
            ]);
        }
        _ => {
            cmd.args(["-preset", "medium", "-crf", "20"]);
        }
    }
    cmd.args([
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        "-c:a",
        "aac",
        "-b:a",
        "128k",
    ])
    .arg(output)
    .creation_flags(CREATE_NO_WINDOW)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());

    let mut child = cmd.spawn().context("spawn ffmpeg")?;
    let stdout = child.stdout.take().context("ffmpeg stdout")?;
    let reader = BufReader::new(stdout);
    let mut last_emit = 0.0f32;
    for line in reader.lines() {
        if job.cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(anyhow!("cancelled"));
        }
        let Ok(line) = line else {
            break;
        };
        let Some(fraction) = parse_progress_fraction(&line, duration_s) else {
            continue;
        };
        if fraction - last_emit >= 0.01 || fraction >= 1.0 {
            last_emit = fraction;
            let _ = tx.send(ProxyEvent::Progress {
                source: job.source.clone(),
                fraction,
            });
        }
    }
    if job.cancel.load(Ordering::Relaxed) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(anyhow!("cancelled"));
    }
    let status = child.wait().context("wait ffmpeg")?;
    if !status.success() {
        return Err(anyhow!("ffmpeg exited with {status}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE_4K: &str = r#"
Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'clip.mp4':
  Duration: 00:01:30.50, start: 0.000000, bitrate: 12345 kb/s
  Stream #0:0[0x1](und): Video: h264 (High), yuv420p(tv, bt709), 3840x2160 [SAR 1:1 DAR 16:9], 30 fps, 30 tbr, 15360 tbn
  Stream #0:1[0x2](und): Audio: aac (LC), 48000 Hz, stereo, fltp, 192 kb/s
"#;

    #[test]
    fn parses_ffmpeg_probe_output() {
        let probe = parse_probe(PROBE_4K).expect("probe");
        assert_eq!(probe.width, 3840);
        assert_eq!(probe.height, 2160);
        assert!((probe.duration_s - 90.5).abs() < 0.01);
        assert!(parse_probe("Input #0, mp3:\n  Duration: 00:00:03.00").is_err());
    }

    #[test]
    fn scales_only_large_videos_inside_1080_box() {
        assert_eq!(scale_filter(3840, 2160), "scale=1920:1080:flags=lanczos");
        assert_eq!(scale_filter(2560, 1080), "scale=1920:810:flags=lanczos");
        assert_eq!(scale_filter(2560, 1440), "scale=1920:1080:flags=lanczos");
        assert_eq!(scale_filter(1920, 1080), "scale=1920:1080:flags=lanczos");
    }

    #[test]
    fn monitor_fit_matches_1080p_or_smaller() {
        assert!(monitor_fits_proxy(1920, 1080));
        assert!(monitor_fits_proxy(1366, 768));
        assert!(!monitor_fits_proxy(2560, 1440));
        assert!(!monitor_fits_proxy(3840, 2160));
        assert!(!monitor_fits_proxy(0, 0));
    }

    #[test]
    fn native_entries_roundtrip_json() {
        let entry = NativeEntry {
            source_size: 123,
            source_modified_ms: 456,
            width: 1920,
            height: 1080,
        };
        let raw = serde_json::to_string(&entry).unwrap();
        let back: NativeEntry = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.source_size, 123);
        assert_eq!(back.source_modified_ms, 456);
        assert_eq!((back.width, back.height), (1920, 1080));
    }

    #[test]
    fn parses_ffmpeg_progress_lines() {
        assert_eq!(
            parse_progress_fraction("out_time_us=5000000", 10.0),
            Some(0.5)
        );
        assert_eq!(
            parse_progress_fraction("out_time_ms=2500000", 10.0),
            Some(0.25)
        );
        // Values past the duration are clamped.
        assert_eq!(
            parse_progress_fraction("out_time_us=20000000", 10.0),
            Some(1.0)
        );
        // Unparseable / non-timestamp lines are ignored.
        assert_eq!(parse_progress_fraction("out_time_us=-5", 10.0), None);
        assert_eq!(parse_progress_fraction("out_time_us=N/A", 10.0), None);
        assert_eq!(parse_progress_fraction("progress=continue", 10.0), None);
        assert_eq!(parse_progress_fraction("out_time_us=5000000", 0.0), None);
        assert_eq!(
            parse_progress_fraction("out_time_us=5000000", f64::NAN),
            None
        );
    }

    #[test]
    fn cancelled_proxy_job_emits_cancelled_event() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let job = ProxyJob {
            source: PathBuf::from("missing-source.mp4"),
            ffmpeg: PathBuf::from("missing-ffmpeg.exe"),
            encoder: String::new(),
            cancel: Arc::new(AtomicBool::new(true)),
        };
        run_job(&job, &tx);
        match rx.try_recv() {
            Ok(ProxyEvent::Cancelled { source }) => {
                assert_eq!(source, PathBuf::from("missing-source.mp4"));
            }
            _ => panic!("expected a Cancelled event"),
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn load_removes_orphaned_and_partial_proxy_files() {
        let t = temp_store("orphans");
        let mut store = ProxyStore::empty(t.dir.clone());
        let (source, entry, proxy) = sample_entry(&t.dir, &t.sources, "valid");
        store.insert(entry).unwrap();

        // Orphan mp4, half-written partial and an unrelated file.
        let orphan = t.dir.join("orphan.mp4");
        let part = t.dir.join("half.mp4.part.mp4");
        let other = t.dir.join("notes.txt");
        std::fs::write(&orphan, b"x").unwrap();
        std::fs::write(&part, b"y").unwrap();
        std::fs::write(&other, b"z").unwrap();

        // Add a stale index entry whose proxy file no longer exists.
        let mut raw: BTreeMap<PathBuf, ProxyEntry> =
            serde_json::from_str(&std::fs::read_to_string(t.dir.join("index.json")).unwrap())
                .unwrap();
        let (stale_source, stale_entry, stale_proxy) = sample_entry(&t.dir, &t.sources, "stale");
        std::fs::remove_file(&stale_proxy).unwrap();
        raw.insert(stale_source.clone(), stale_entry);
        std::fs::write(
            t.dir.join("index.json"),
            serde_json::to_string_pretty(&raw).unwrap(),
        )
        .unwrap();

        let loaded = ProxyStore::load_from(&t.dir);
        assert!(loaded.contains(&source));
        assert_eq!(loaded.len(), 1);
        assert!(proxy.exists());
        assert!(!orphan.exists(), "orphan proxies must be removed");
        assert!(!part.exists(), "partial proxies must be removed");
        assert!(other.exists(), "unrelated cache files must be kept");

        // The pruned index was persisted without the stale entry.
        let saved: BTreeMap<PathBuf, ProxyEntry> =
            serde_json::from_str(&std::fs::read_to_string(t.dir.join("index.json")).unwrap())
                .unwrap();
        assert_eq!(saved.len(), 1);
        assert!(saved.contains_key(&source));
        assert!(!saved.contains_key(&stale_source));
    }

    #[test]
    fn proxy_names_are_stable_and_source_bound() {
        let a = ProxyStore::proxy_file_name(Path::new("C:/v/a.mp4"), 10, 100);
        let b = ProxyStore::proxy_file_name(Path::new("C:/v/a.mp4"), 10, 100);
        let c = ProxyStore::proxy_file_name(Path::new("C:/v/a.mp4"), 10, 101);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.ends_with(".mp4"));
    }

    struct TempStore {
        base: PathBuf,
        dir: PathBuf,
        sources: PathBuf,
        store: ProxyStore,
    }

    impl Drop for TempStore {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    fn temp_store(name: &str) -> TempStore {
        let base = std::env::temp_dir().join(format!(
            "aura-proxy-test-{name}-{}-{}",
            std::process::id(),
            util::now_ms()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("proxies");
        let sources = base.join("sources");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&sources).unwrap();
        let store = ProxyStore::empty(dir.clone());
        TempStore {
            base,
            dir,
            sources,
            store,
        }
    }

    fn sample_entry(root: &Path, sources: &Path, name: &str) -> (PathBuf, ProxyEntry, PathBuf) {
        let source = sources.join(format!("{name}.mp4"));
        let proxy_name = format!("{name}.mp4");
        let proxy = root.join(&proxy_name);
        std::fs::write(&source, b"source-video-bytes").unwrap();
        std::fs::write(&proxy, b"proxy-1080p-bytes").unwrap();
        let (size, modified_ms) = file_stamp(&source).unwrap();
        let entry = ProxyEntry {
            source: source.clone(),
            file: proxy_name,
            source_size: size,
            source_modified_ms: modified_ms,
            width: 3840,
            height: 2160,
            encoder: "test".into(),
            created_at_ms: 1,
        };
        (source, entry, proxy)
    }

    #[test]
    fn store_insert_caches_and_roundtrips() {
        let mut t = temp_store("roundtrip");
        let (source, entry, proxy) = sample_entry(&t.dir, &t.sources, "a");
        let proxy_size = std::fs::metadata(&proxy).unwrap().len();
        let path = t.store.insert(entry).unwrap();
        assert_eq!(path, proxy);
        assert!(t.store.contains(&source));
        assert_eq!(
            t.store.proxy_path(&source).as_deref(),
            Some(proxy.as_path())
        );
        assert_eq!(t.store.len(), 1);
        assert_eq!(t.store.total_bytes(), proxy_size);

        let reloaded = ProxyStore::load_from(&t.dir);
        assert!(reloaded.contains(&source));
        assert_eq!(reloaded.total_bytes(), proxy_size);
        assert_eq!(reloaded.len(), 1);

        assert!(t.store.remove(&source));
        assert!(!t.store.contains(&source));
        assert_eq!(t.store.total_bytes(), 0);
        assert_eq!(t.store.len(), 0);
        assert!(!proxy.exists());
        let reloaded = ProxyStore::load_from(&t.dir);
        assert!(!reloaded.contains(&source));
    }

    #[test]
    fn revalidate_drops_changed_sources_and_missing_proxies() {
        let mut t = temp_store("revalidate");
        let (source_a, entry_a, proxy_a) = sample_entry(&t.dir, &t.sources, "a");
        let (source_b, entry_b, proxy_b) = sample_entry(&t.dir, &t.sources, "b");
        t.store.insert(entry_a).unwrap();
        t.store.insert(entry_b).unwrap();
        assert_eq!(t.store.len(), 2);
        assert_eq!(
            t.store.total_bytes(),
            std::fs::metadata(&proxy_a).unwrap().len() + std::fs::metadata(&proxy_b).unwrap().len()
        );

        // Hot path is cached: changing the source is not noticed until
        // revalidate(), and no filesystem read happens on every lookup.
        std::fs::write(&source_a, b"source-video-bytes-mutated").unwrap();
        assert!(t.store.contains(&source_a));

        // External deletion of a proxy file is also caught by revalidate().
        std::fs::remove_file(&proxy_b).unwrap();

        assert!(t.store.revalidate());
        assert!(!t.store.contains(&source_a));
        assert!(!t.store.contains(&source_b));
        assert_eq!(t.store.len(), 0);
        assert_eq!(t.store.total_bytes(), 0);
        assert!(!proxy_a.exists(), "stale proxy file must be cleaned up");
        assert!(!t.store.revalidate(), "second pass has nothing to drop");
        let reloaded = ProxyStore::load_from(&t.dir);
        assert_eq!(reloaded.len(), 0);
    }

    #[test]
    fn native_marks_persist_and_invalidate() {
        let mut t = temp_store("native");
        let source = t.sources.join("small.mp4");
        std::fs::write(&source, b"small-video-bytes").unwrap();
        t.store.mark_native(&source, 1920, 1080);
        assert!(t.store.is_native(&source));

        let mut reloaded = ProxyStore::load_from(&t.dir);
        assert!(reloaded.is_native(&source));
        assert_eq!(reloaded.len(), 0);

        std::fs::write(&source, b"small-video-bytes-changed-size").unwrap();
        assert!(reloaded.is_native(&source), "cached until revalidated");
        assert!(reloaded.revalidate());
        assert!(!reloaded.is_native(&source));
        assert!(!ProxyStore::load_from(&t.dir).is_native(&source));
    }

    #[test]
    fn clear_deletes_proxies_but_keeps_native_marks() {
        let mut t = temp_store("clear");
        let (_, entry_a, proxy_a) = sample_entry(&t.dir, &t.sources, "a");
        let (_, entry_b, proxy_b) = sample_entry(&t.dir, &t.sources, "b");
        t.store.insert(entry_a).unwrap();
        t.store.insert(entry_b).unwrap();
        let small = t.sources.join("small.mp4");
        std::fs::write(&small, b"small").unwrap();
        t.store.mark_native(&small, 1920, 1080);

        assert_eq!(t.store.clear(), 2);
        assert_eq!(t.store.len(), 0);
        assert_eq!(t.store.total_bytes(), 0);
        assert!(t.store.is_native(&small));
        assert!(!proxy_a.exists());
        assert!(!proxy_b.exists());
        let reloaded = ProxyStore::load_from(&t.dir);
        assert_eq!(reloaded.len(), 0);
        assert!(reloaded.is_native(&small));
    }
}
