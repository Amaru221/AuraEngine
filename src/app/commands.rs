//! IPC, tray and hotkey command handling for `AuraApp`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::config::Scaling;
use crate::hotkeys::{self, HotkeyAction};
use crate::online::{MotionBgsCategory, Provider};
use crate::platform::{ipc, static_wallpaper};
use crate::tray::{self, TrayAction};

use super::{AuraApp, Filter, Nav, HUD_PAGE_SIZE};

impl AuraApp {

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
    pub(super) fn tray_state(&self) -> tray::TrayState {
        tray::TrayState {
            running: self.engine.running_count() > 0,
            paused: self.engine.is_paused(),
            library: !self.items.is_empty(),
        }
    }

    /// Keeps the tray menu in sync with the engine (Pause <-> Resume label and
    /// which actions make sense right now).
    pub(super) fn sync_tray(&mut self) {
        let state = self.tray_state();
        if let Some(tray) = self.tray.as_mut() {
            tray.sync(state, self.strings);
        }
    }

    pub(super) fn poll_tray(&mut self) {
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

    pub(super) fn poll_hotkeys(&mut self) {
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

    pub(super) fn poll_ipc(&mut self) {
        for command in ipc::poll() {
            self.handle_command(&command);
        }
    }
}
