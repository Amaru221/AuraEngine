//! 1080p proxy and ffmpeg orchestration for `AuraApp`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::MediaKind;
use crate::engine::installer::{self, InstallEvent};
use crate::platform::win;
use crate::proxy::{self, ProxyEvent, ProxyJob, ProxyUiState};

use super::{AuraApp, ProxyBatch, ProxyOutcome};

impl AuraApp {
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

    pub(super) fn poll_ffmpeg(&mut self) {
        if let Some(rx) = &self.ffmpeg_rx
            && let Ok(encoder) = rx.try_recv()
        {
            log::info!("ffmpeg encoder detected: {:?}", encoder);
            self.ffmpeg_encoder = encoder;
            self.ffmpeg_rx = None;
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
    pub(super) fn playback_path_for(&self, monitor: &win::MonitorInfo, source: &Path) -> PathBuf {
        if self.cfg.proxy_enabled
            && proxy::monitor_fits_proxy(monitor.rect.width(), monitor.rect.height())
            && let Some(proxy_path) = self.proxies.proxy_path(source)
        {
            return proxy_path;
        }
        source.to_path_buf()
    }

    /// Hot-swaps running mpv instances whose desired playback file changed
    /// (proxy created/deleted, toggle changed, screen changed).
    pub fn sync_proxy_playback(&mut self, source: Option<&Path>) {
        let running = self.engine.running();
        for (key, logical, _paused) in running {
            if let Some(source) = source
                && logical != source
            {
                continue;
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
        if let Some((active, fraction)) = &self.proxy_active
            && active == source
        {
            return ProxyUiState::Building(*fraction);
        }
        if self.proxy_queue.iter().any(|queued| queued == source) {
            return ProxyUiState::Queued;
        }
        ProxyUiState::Available
    }

    pub fn proxy_busy(&self) -> bool {
        self.proxy_active.is_some() || !self.proxy_queue.is_empty() || self.proxy_batch.is_some()
    }

    /// True while an active proxy job has been asked to stop but the worker has
    /// not acknowledged the cancellation yet.
    pub fn proxy_cancelling(&self) -> bool {
        self.proxy_cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::Relaxed))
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
            batch.enqueue();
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
        self.proxy_batch = Some(ProxyBatch::new(pending));
        self.pump_proxy_queue();
    }

    pub fn cancel_proxies(&mut self) {
        let had_work = self.proxy_active.is_some() || !self.proxy_queue.is_empty();
        self.proxy_queue.clear();
        if let Some(cancel) = &self.proxy_cancel {
            cancel.store(true, Ordering::Relaxed);
        } else if had_work {
            let batch = self.proxy_batch.take();
            self.notify_proxy_cancelled(batch);
        }
    }

    /// Toast after a cancellation: when a batch had already produced results,
    /// summarize created/skipped/failed counts instead of a bare message.
    fn notify_proxy_cancelled(&mut self, batch: Option<ProxyBatch>) {
        if let Some(batch) = batch
            && batch.created + batch.skipped + batch.failed > 0
        {
            self.info(format!(
                "{}: {} {} · {} {} · {} {}",
                self.strings.proxy_batch_cancelled_title,
                batch.created,
                self.strings.proxy_word_created,
                batch.skipped,
                self.strings.proxy_word_skipped,
                batch.failed,
                self.strings.proxy_word_failed
            ));
        } else {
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
    fn record_proxy_terminal(&mut self, outcome: ProxyOutcome) -> bool {
        let Some(batch) = &mut self.proxy_batch else {
            return false;
        };
        batch.record(outcome)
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

    pub(super) fn poll_proxies(&mut self) {
        let mut events = Vec::new();
        while let Ok(event) = self.proxy_ev_rx.try_recv() {
            events.push(event);
        }
        for event in events {
            match event {
                ProxyEvent::Progress { source, fraction } => {
                    if let Some((active, current)) = &mut self.proxy_active
                        && active == &source
                    {
                        *current = fraction;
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
                    let finished = self.record_proxy_terminal(ProxyOutcome::Created);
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
                    let finished = self.record_proxy_terminal(ProxyOutcome::Skipped);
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
                    let finished = self.record_proxy_terminal(ProxyOutcome::Failed);
                    self.proxy_active = None;
                    self.proxy_cancel = None;
                    self.pump_proxy_queue();
                    if finished {
                        self.finish_proxy_batch();
                    }
                }
                ProxyEvent::Cancelled { source } => {
                    log::info!("proxy cancelled for {}", source.display());
                    let batch = self.proxy_batch.take();
                    self.proxy_active = None;
                    self.proxy_cancel = None;
                    self.proxy_queue.clear();
                    self.notify_proxy_cancelled(batch);
                }
            }
        }
    }
}
