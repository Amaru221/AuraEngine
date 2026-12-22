//! Downloads and installs a portable mpv build on first use.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use crossbeam_channel::Sender;

#[derive(Clone, Debug)]
pub enum InstallStage {
    Contacting,
    Downloading(String),
    Extracting,
}

#[derive(Clone, Debug)]
pub enum InstallEvent {
    Stage(InstallStage),
    Progress { downloaded: u64, total: u64 },
    Done(PathBuf),
    Failed(String),
}

/// Plain-English label used by the CLI (the GUI localizes the same stages).
pub fn stage_text(stage: &InstallStage) -> String {
    match stage {
        InstallStage::Contacting => "Contacting GitHub".to_string(),
        InstallStage::Downloading(asset) => format!("Downloading {asset}"),
        InstallStage::Extracting => "Extracting".to_string(),
    }
}

pub fn install_mpv(tx: Sender<InstallEvent>) {
    if let Err(err) = install_mpv_inner(&tx) {
        let _ = tx.send(InstallEvent::Failed(format!("{err:#}")));
    }
}

fn install_mpv_inner(tx: &Sender<InstallEvent>) -> Result<PathBuf> {
    let _ = tx.send(InstallEvent::Stage(InstallStage::Contacting));
    let client = reqwest::blocking::Client::builder()
        .user_agent("AuraEngine/1.0 (Windows)")
        .timeout(Duration::from_secs(45))
        .build()?;

    let release: serde_json::Value = client
        .get("https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest")
        .send()
        .context("query mpv releases")?
        .error_for_status()?
        .json()
        .context("parse release json")?;

    let mut candidates: Vec<(String, String)> = Vec::new();
    if let Some(assets) = release.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or_default();
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or_default();
            if !name.starts_with("mpv-")
                || !name.ends_with(".7z")
                || !name.contains("x86_64")
                || name.contains("dev")
            {
                continue;
            }
            candidates.push((name.to_string(), url.to_string()));
        }
    }
    // Prefer the baseline build; the v3 build requires a newer CPU.
    candidates.sort_by_key(|(name, _)| name.contains("v3"));
    let (asset_name, asset_url) = candidates
        .first()
        .cloned()
        .context("no x86_64 mpv asset found in the latest release")?;

    // The upstream release may publish a sibling `.sha256` checksum. When it
    // does, verify the archive before extracting it.
    let sha_url = release
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|assets| {
            assets.iter().find_map(|asset| {
                let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or_default();
                let url = asset
                    .get("browser_download_url")
                    .and_then(|u| u.as_str())
                    .unwrap_or_default();
                (name == format!("{asset_name}.sha256") && !url.is_empty())
                    .then(|| url.to_string())
            })
        });

    let _ = tx.send(InstallEvent::Stage(InstallStage::Downloading(asset_name)));
    let download_dir = crate::util::data_root().join("downloads");
    std::fs::create_dir_all(&download_dir).ok();
    let archive = download_dir.join("mpv.7z");
    let mut response = client
        .get(&asset_url)
        .send()
        .context("download mpv")?
        .error_for_status()?;
    let total = response.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&archive).context("create archive")?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    loop {
        let read = response.read(&mut buffer).context("read mpv archive")?;
        if read == 0 {
            break;
        }
        use std::io::Write;
        file.write_all(&buffer[..read])?;
        downloaded += read as u64;
        let _ = tx.send(InstallEvent::Progress { downloaded, total });
    }
    drop(file);

    if let Some(sha_url) = sha_url {
        let expected = client
            .get(&sha_url)
            .send()
            .context("download mpv checksum")?
            .error_for_status()
            .context("mpv checksum request")?
            .text()
            .context("read mpv checksum")?
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
            let _ = std::fs::remove_file(&archive);
            return Err(anyhow!("invalid mpv SHA-256 checksum file"));
        }
        let actual = sha256_file(&archive)?;
        if actual != expected {
            let _ = std::fs::remove_file(&archive);
            return Err(anyhow!(
                "mpv archive checksum mismatch (expected {expected}, got {actual})"
            ));
        }
        log::info!("mpv archive checksum verified");
    } else {
        log::warn!("upstream release has no mpv checksum asset; skipping verification");
    }

    let _ = tx.send(InstallEvent::Stage(InstallStage::Extracting));
    let extract_dir = crate::util::data_root().join("downloads").join("mpv-extract");
    let _ = std::fs::remove_dir_all(&extract_dir);
    std::fs::create_dir_all(&extract_dir)?;
    sevenz_rust2::decompress_file(&archive, &extract_dir).context("extract 7z archive")?;

    let exe = find_file(&extract_dir, "mpv.exe").context("mpv.exe not found in archive")?;
    let target = crate::util::bin_dir().join("mpv.exe");
    std::fs::create_dir_all(crate::util::bin_dir())?;
    std::fs::copy(&exe, &target).context("install mpv.exe")?;

    let _ = std::fs::remove_dir_all(&extract_dir);
    let _ = std::fs::remove_file(&archive);

    let _ = tx.send(InstallEvent::Done(target.clone()));
    Ok(target)
}

/// Downloads a portable ffmpeg build (Gyan's essentials 7z, ~35 MB) and
/// installs `ffmpeg.exe` (and `ffprobe.exe` when present) into Aura's bin dir.
/// Only invoked when the user asks to create 1080p proxies and ffmpeg is
/// missing.
pub fn install_ffmpeg(tx: Sender<InstallEvent>) {
    if let Err(err) = install_ffmpeg_inner(&tx) {
        let _ = tx.send(InstallEvent::Failed(format!("{err:#}")));
    }
}

fn install_ffmpeg_inner(tx: &Sender<InstallEvent>) -> Result<PathBuf> {
    let _ = tx.send(InstallEvent::Stage(InstallStage::Contacting));
    let client = reqwest::blocking::Client::builder()
        .user_agent("AuraEngine/1.0 (Windows)")
        .timeout(Duration::from_secs(60))
        .build()?;

    let release: serde_json::Value = client
        .get("https://api.github.com/repos/GyanD/codexffmpeg/releases/latest")
        .send()
        .context("query ffmpeg releases")?
        .error_for_status()?
        .json()
        .context("parse release json")?;

    let mut chosen: Option<(String, String, Option<String>)> = None;
    if let Some(assets) = release.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or_default();
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or_default();
            if !name.ends_with("-essentials_build.7z") || url.is_empty() {
                continue;
            }
            let digest = asset
                .get("digest")
                .and_then(|d| d.as_str())
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(|d| d.to_ascii_lowercase());
            chosen = Some((name.to_string(), url.to_string(), digest));
            break;
        }
    }
    let (asset_name, asset_url, expected_sha) =
        chosen.context("no essentials ffmpeg asset found in the latest release")?;

    let _ = tx.send(InstallEvent::Stage(InstallStage::Downloading(asset_name)));
    let download_dir = crate::util::data_root().join("downloads");
    std::fs::create_dir_all(&download_dir).ok();
    let archive = download_dir.join("ffmpeg.7z");
    let mut response = client
        .get(&asset_url)
        .send()
        .context("download ffmpeg")?
        .error_for_status()?;
    let total = response.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&archive).context("create archive")?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    loop {
        let read = response.read(&mut buffer).context("read ffmpeg archive")?;
        if read == 0 {
            break;
        }
        use std::io::Write;
        file.write_all(&buffer[..read])?;
        downloaded += read as u64;
        let _ = tx.send(InstallEvent::Progress { downloaded, total });
    }
    drop(file);

    if let Some(expected) = expected_sha {
        if expected.len() == 64 && expected.chars().all(|c| c.is_ascii_hexdigit()) {
            let actual = sha256_file(&archive)?;
            if actual != expected {
                let _ = std::fs::remove_file(&archive);
                return Err(anyhow!(
                    "ffmpeg archive checksum mismatch (expected {expected}, got {actual})"
                ));
            }
            log::info!("ffmpeg archive checksum verified");
        }
    } else {
        log::warn!("ffmpeg release has no sha256 digest; skipping verification");
    }

    let _ = tx.send(InstallEvent::Stage(InstallStage::Extracting));
    let extract_dir = download_dir.join("ffmpeg-extract");
    let _ = std::fs::remove_dir_all(&extract_dir);
    std::fs::create_dir_all(&extract_dir)?;
    sevenz_rust2::decompress_file(&archive, &extract_dir).context("extract ffmpeg archive")?;

    let ffmpeg = find_file(&extract_dir, "ffmpeg.exe").context("ffmpeg.exe not found in archive")?;
    let bin_dir = crate::util::bin_dir();
    std::fs::create_dir_all(&bin_dir)?;
    let target = bin_dir.join("ffmpeg.exe");
    std::fs::copy(&ffmpeg, &target).context("install ffmpeg.exe")?;
    if let Some(ffprobe) = find_file(&extract_dir, "ffprobe.exe") {
        std::fs::copy(&ffprobe, bin_dir.join("ffprobe.exe")).ok();
    }

    let _ = std::fs::remove_dir_all(&extract_dir);
    let _ = std::fs::remove_file(&archive);

    let _ = tx.send(InstallEvent::Done(target.clone()));
    Ok(target)
}

fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).context("open mpv archive for checksum")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in walkdir::WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() && entry.file_name().to_string_lossy().eq_ignore_ascii_case(name)
        {
            return Some(entry.path().to_path_buf());
        }
    }
    None
}
