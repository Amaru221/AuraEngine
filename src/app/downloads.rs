//! Online download orchestration for `AuraApp`.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::online::{self, RemoteItem};
use crate::scanner;
use crate::util;

use super::AuraApp;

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

impl AuraApp {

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

    /// Drains finished/progress download events and updates the UI state.
    pub(super) fn poll_downloads(&mut self) {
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
    }
}
