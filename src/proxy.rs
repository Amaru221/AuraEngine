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

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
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

/// Persistent index of generated proxies.
#[derive(Clone, Debug, Default)]
pub struct ProxyStore {
    entries: BTreeMap<PathBuf, ProxyEntry>,
}

impl ProxyStore {
    pub fn dir() -> PathBuf {
        util::cache_root().join("proxies")
    }

    fn index_path() -> PathBuf {
        Self::dir().join("index.json")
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
        let mut store = Self::default();
        if let Ok(raw) = std::fs::read_to_string(Self::index_path()) {
            match serde_json::from_str::<BTreeMap<PathBuf, ProxyEntry>>(&raw) {
                Ok(entries) => {
                    for (key, entry) in entries {
                        if entry.source == key && store.entry_valid(&entry) {
                            store.entries.insert(key, entry);
                        }
                    }
                }
                Err(err) => log::warn!("invalid proxy index ({err}); rebuilding"),
            }
        }
        store.cleanup_leftovers();
        store
    }

    pub fn save(&self) -> Result<()> {
        let dir = Self::dir();
        std::fs::create_dir_all(&dir).context("create proxy cache dir")?;
        let json = serde_json::to_string_pretty(&self.entries).context("serialize proxy index")?;
        let path = Self::index_path();
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).context("write proxy index")?;
        std::fs::rename(&tmp, &path).context("replace proxy index")?;
        Ok(())
    }

    /// Removes half-written files and orphaned proxies not in the index.
    fn cleanup_leftovers(&self) {
        let dir = Self::dir();
        let Ok(read) = std::fs::read_dir(&dir) else {
            return;
        };
        let known: std::collections::HashSet<&str> =
            self.entries.values().map(|entry| entry.file.as_str()).collect();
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

    fn entry_valid(&self, entry: &ProxyEntry) -> bool {
        let proxy = Self::dir().join(&entry.file);
        let Ok(meta) = std::fs::metadata(&proxy) else {
            return false;
        };
        if meta.len() == 0 {
            return false;
        }
        let Ok(source_meta) = std::fs::metadata(&entry.source) else {
            return false;
        };
        source_meta.len() == entry.source_size
            && util::modified_ms(&entry.source) == entry.source_modified_ms
    }

    pub fn entry_for(&self, source: &Path) -> Option<&ProxyEntry> {
        self.entries
            .get(source)
            .filter(|entry| self.entry_valid(entry))
    }

    /// Absolute path of the proxy for `source`, when it exists and matches.
    pub fn proxy_path(&self, source: &Path) -> Option<PathBuf> {
        self.entry_for(source).map(|entry| Self::dir().join(&entry.file))
    }

    pub fn contains(&self, source: &Path) -> bool {
        self.entry_for(source).is_some()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries
            .values()
            .filter_map(|entry| std::fs::metadata(Self::dir().join(&entry.file)).ok())
            .map(|meta| meta.len())
            .sum()
    }

    /// Stores an entry, writes the index and returns the proxy path.
    pub fn insert(&mut self, entry: ProxyEntry) -> Result<PathBuf> {
        let path = Self::dir().join(&entry.file);
        self.entries.insert(entry.source.clone(), entry);
        self.save()?;
        Ok(path)
    }

    /// Deletes the proxy file and its index entry.
    pub fn remove(&mut self, source: &Path) -> bool {
        let Some(entry) = self.entries.remove(source) else {
            return false;
        };
        remove_file_soon(Self::dir().join(&entry.file));
        let _ = self.save();
        true
    }

    /// Deletes every proxy. Returns how many entries were removed.
    pub fn clear(&mut self) -> usize {
        let count = self.entries.len();
        for entry in self.entries.values() {
            remove_file_soon(Self::dir().join(&entry.file));
        }
        self.entries.clear();
        let _ = self.save();
        count
    }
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
    if let Some(path) = configured {
        if path.is_file() {
            return Some(path.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("ffmpeg.exe");
            if sibling.is_file() {
                return Some(sibling);
            }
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
        for token in line.split(|c: char| {
            c.is_whitespace() || matches!(c, ',' | '[' | ']' | '(' | ')' | ':')
        }) {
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
    if parts.next().is_some() || !(0.0..60.0).contains(&minutes) || !(0.0..60.0).contains(&seconds) {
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
            let _ = tx.send(ProxyEvent::Skipped { source });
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
    let mut result = encode(job, &source, &part_path, &scale, &encoder, probe.duration_s, tx);

    // Hardware encoders can fail on unusual drivers/inputs. Retry once with
    // the universal CPU encoder instead of failing the whole job.
    if result.is_err() && !job.cancel.load(Ordering::Relaxed) && encoder != "libx264" {
        log::warn!("proxy encode with {encoder} failed; retrying with libx264");
        let _ = std::fs::remove_file(&part_path);
        encoder = "libx264".into();
        result = encode(job, &source, &part_path, &scale, &encoder, probe.duration_s, tx);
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
                "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", "21", "-b:v", "0",
                "-profile:v", "high",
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
        let value = line
            .strip_prefix("out_time_us=")
            .or_else(|| line.strip_prefix("out_time_ms="));
        if let Some(raw) = value {
            if let Ok(micros) = raw.trim().parse::<f64>() {
                if duration_s > 0.0 {
                    let fraction =
                        (micros / 1_000_000.0 / duration_s).clamp(0.0, 1.0) as f32;
                    if fraction - last_emit >= 0.01 || fraction >= 1.0 {
                        last_emit = fraction;
                        let _ = tx.send(ProxyEvent::Progress {
                            source: job.source.clone(),
                            fraction,
                        });
                    }
                }
            }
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
    fn proxy_names_are_stable_and_source_bound() {
        let a = ProxyStore::proxy_file_name(Path::new("C:/v/a.mp4"), 10, 100);
        let b = ProxyStore::proxy_file_name(Path::new("C:/v/a.mp4"), 10, 100);
        let c = ProxyStore::proxy_file_name(Path::new("C:/v/a.mp4"), 10, 101);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.ends_with(".mp4"));
    }
}
