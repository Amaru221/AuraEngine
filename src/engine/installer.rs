//! Downloads and installs portable helper binaries (mpv and ffmpeg).
//!
//! Both installers share the same release lookup, progress-reporting download,
//! SHA-256 verification and 7z extraction helpers.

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

#[derive(Clone, Debug)]
struct ReleaseAsset {
    name: String,
    url: String,
    /// GitHub asset digest (`sha256:<hex>`), when the release provides one.
    digest: Option<String>,
}

impl ReleaseAsset {
    fn sha256_digest(&self) -> Option<String> {
        self.digest
            .as_deref()
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .map(|digest| digest.to_ascii_lowercase())
    }
}

pub fn install_mpv(tx: Sender<InstallEvent>) {
    if let Err(err) = install_mpv_inner(&tx) {
        let _ = tx.send(InstallEvent::Failed(format!("{err:#}")));
    }
}

fn install_mpv_inner(tx: &Sender<InstallEvent>) -> Result<PathBuf> {
    let _ = tx.send(InstallEvent::Stage(InstallStage::Contacting));
    let client = github_client(45)?;
    let assets = latest_release_assets(
        &client,
        "shinchiro/mpv-winbuild-cmake",
        "mpv",
    )?;

    let mut candidates: Vec<&ReleaseAsset> = assets
        .iter()
        .filter(|asset| {
            asset.name.starts_with("mpv-")
                && asset.name.ends_with(".7z")
                && asset.name.contains("x86_64")
                && !asset.name.contains("dev")
        })
        .collect();
    // Prefer the baseline build; the v3 build requires a newer CPU.
    candidates.sort_by_key(|asset| asset.name.contains("v3"));
    let asset = candidates
        .first()
        .copied()
        .context("no x86_64 mpv asset found in the latest release")?;

    // The upstream release may publish a sibling `.sha256` checksum. When it
    // does, verify the archive before extracting it.
    let checksum_asset = assets
        .iter()
        .find(|candidate| candidate.name == format!("{}.sha256", asset.name));

    let download_dir = download_dir();
    let archive = download_dir.join("mpv.7z");
    download_archive(&client, asset, &archive, tx, "mpv")?;

    if let Some(checksum_asset) = checksum_asset {
        let expected = client
            .get(&checksum_asset.url)
            .send()
            .context("download mpv checksum")?
            .error_for_status()
            .context("mpv checksum request")?
            .text()
            .context("read mpv checksum")?
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string();
        verify_sha256(&archive, &expected, "mpv")?;
    } else {
        log::warn!("upstream release has no mpv checksum asset; skipping verification");
    }

    let extract_dir = download_dir.join("mpv-extract");
    extract_archive(&archive, &extract_dir, tx)?;
    let bin_dir = crate::util::bin_dir();
    std::fs::create_dir_all(&bin_dir)?;
    let target = copy_binary(&extract_dir, "mpv.exe", &bin_dir, true)?
        .context("mpv.exe not found in archive")?;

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
    let client = github_client(60)?;
    let assets = latest_release_assets(&client, "GyanD/codexffmpeg", "ffmpeg")?;
    let asset = assets
        .iter()
        .find(|asset| asset.name.ends_with("-essentials_build.7z"))
        .context("no essentials ffmpeg asset found in the latest release")?;

    let download_dir = download_dir();
    let archive = download_dir.join("ffmpeg.7z");
    download_archive(&client, asset, &archive, tx, "ffmpeg")?;

    if let Some(expected) = asset.sha256_digest() {
        verify_sha256(&archive, &expected, "ffmpeg")?;
    } else {
        log::warn!("ffmpeg release has no sha256 digest; skipping verification");
    }

    let extract_dir = download_dir.join("ffmpeg-extract");
    extract_archive(&archive, &extract_dir, tx)?;
    let bin_dir = crate::util::bin_dir();
    std::fs::create_dir_all(&bin_dir)?;
    let target = copy_binary(&extract_dir, "ffmpeg.exe", &bin_dir, true)?
        .context("ffmpeg.exe not found in archive")?;
    let _ = copy_binary(&extract_dir, "ffprobe.exe", &bin_dir, false)?;

    let _ = std::fs::remove_dir_all(&extract_dir);
    let _ = std::fs::remove_file(&archive);

    let _ = tx.send(InstallEvent::Done(target.clone()));
    Ok(target)
}

fn github_client(timeout_secs: u64) -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .user_agent("AuraEngine/1.0 (Windows)")
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .context("build HTTP client")
}

fn download_dir() -> PathBuf {
    let dir = crate::util::data_root().join("downloads");
    std::fs::create_dir_all(&dir).ok();
    dir
}

fn latest_release_assets(
    client: &reqwest::blocking::Client,
    repo: &str,
    label: &str,
) -> Result<Vec<ReleaseAsset>> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let release: serde_json::Value = client
        .get(&url)
        .send()
        .with_context(|| format!("query {label} releases"))?
        .error_for_status()?
        .json()
        .with_context(|| format!("parse {label} release json"))?;
    let mut assets = Vec::new();
    if let Some(list) = release.get("assets").and_then(|assets| assets.as_array()) {
        for asset in list {
            let name = asset
                .get("name")
                .and_then(|name| name.as_str())
                .unwrap_or_default();
            let url = asset
                .get("browser_download_url")
                .and_then(|url| url.as_str())
                .unwrap_or_default();
            if name.is_empty() || url.is_empty() {
                continue;
            }
            let digest = asset
                .get("digest")
                .and_then(|digest| digest.as_str())
                .map(|digest| digest.to_string());
            assets.push(ReleaseAsset {
                name: name.to_string(),
                url: url.to_string(),
                digest,
            });
        }
    }
    Ok(assets)
}

fn download_archive(
    client: &reqwest::blocking::Client,
    asset: &ReleaseAsset,
    archive: &Path,
    tx: &Sender<InstallEvent>,
    label: &str,
) -> Result<()> {
    let _ = tx.send(InstallEvent::Stage(InstallStage::Downloading(
        asset.name.clone(),
    )));
    let mut response = client
        .get(&asset.url)
        .send()
        .with_context(|| format!("download {label}"))?
        .error_for_status()?;
    let total = response.content_length().unwrap_or(0);
    let mut file =
        std::fs::File::create(archive).with_context(|| format!("create {label} archive"))?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    loop {
        let read = response
            .read(&mut buffer)
            .with_context(|| format!("read {label} archive"))?;
        if read == 0 {
            break;
        }
        use std::io::Write;
        file.write_all(&buffer[..read])?;
        downloaded += read as u64;
        let _ = tx.send(InstallEvent::Progress { downloaded, total });
    }
    Ok(())
}

fn verify_sha256(archive: &Path, expected: &str, label: &str) -> Result<()> {
    let expected = expected.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        let _ = std::fs::remove_file(archive);
        return Err(anyhow!("invalid {label} SHA-256 checksum"));
    }
    let actual = sha256_file(archive)?;
    if actual != expected {
        let _ = std::fs::remove_file(archive);
        return Err(anyhow!(
            "{label} archive checksum mismatch (expected {expected}, got {actual})"
        ));
    }
    log::info!("{label} archive checksum verified");
    Ok(())
}

fn extract_archive(
    archive: &Path,
    extract_dir: &Path,
    tx: &Sender<InstallEvent>,
) -> Result<()> {
    let _ = tx.send(InstallEvent::Stage(InstallStage::Extracting));
    let _ = std::fs::remove_dir_all(extract_dir);
    std::fs::create_dir_all(extract_dir)?;
    sevenz_rust2::decompress_file(archive, extract_dir).context("extract 7z archive")?;
    Ok(())
}

/// Copies `name` from the extracted archive into `dest_dir`. Returns `None`
/// only when the file is optional and absent.
fn copy_binary(
    extract_dir: &Path,
    name: &str,
    dest_dir: &Path,
    required: bool,
) -> Result<Option<PathBuf>> {
    let Some(source) = find_file(extract_dir, name) else {
        if required {
            return Err(anyhow!("{name} not found in archive"));
        }
        return Ok(None);
    };
    let target = dest_dir.join(name);
    std::fs::copy(&source, &target).with_context(|| format!("install {name}"))?;
    Ok(Some(target))
}

fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).context("open archive for checksum")?;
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
        if entry.file_type().is_file()
            && entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(name)
        {
            return Some(entry.path().to_path_buf());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_api_sha256_digest() {
        let asset = ReleaseAsset {
            name: "x.7z".into(),
            url: "https://example.invalid/x.7z".into(),
            digest: Some("sha256:ABCDEF".into()),
        };
        assert_eq!(asset.sha256_digest().as_deref(), Some("abcdef"));
        let no_digest = ReleaseAsset {
            digest: None,
            ..asset
        };
        assert_eq!(no_digest.sha256_digest(), None);
    }
}
