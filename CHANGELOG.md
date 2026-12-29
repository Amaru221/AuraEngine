# Changelog

All notable changes to Aura Engine are documented here.

## [Unreleased]

### Changed

- README rewritten in the visual style of Luma with a generated banner,
  extracted app icon and fresh English screenshots of Library, Explore,
  Settings, 1080p proxy and Displays; added Spanish (`README.es.md`) and
  French (`README.fr.md`) versions with language links. `assets/screenshots`
  refreshed, and the portable ZIP / installer now ship the localized READMEs
  and the `docs/readme` assets.

## [1.5.1] - 2026-12-27

### Fixed

- Native folder/file pickers are now owned by Aura's main window (`rfd` parent
  HWND), so dialogs such as "Añadir carpeta" always open above Aura as a modal
  window instead of getting hidden behind it.
- Corrected the folder icon glyph (`ICON_FOLDER`) so folder actions render a
  real folder instead of a document.

### Added

- Library cards now include a folder button next to Delete/Apply that reveals
  the wallpaper file in Explorer with the item selected (`Mostrar en el
  Explorador`).

### Changed

- Explore pagination footer redesigned: a full-width results bar shows the
  provider and result count on the left and a prominent accent **Load more**
  button with chevron, hover/press feedback and keyboard activation on the
  right, always visible below the scroll area. It includes a dedicated loading
  state (`Cargando...` + spinner), adapts to narrow windows and keeps a subtle
  right-aligned count for providers without pagination.
- README rewritten with a clearer structure, table of contents, feature
  grouping, performance/proxy guidance, complete CLI reference, updated
  project layout and licensing notes for mpv/ffmpeg.

## [1.5.0] - 2026-12-26

### Changed

- Proxy chip on media cards is clamped before the favorite button and
  truncated with an ellipsis for long or translated labels, so it never
  overlaps the kind badge or the heart.
- Proxy cancellation polish: Settings shows a progress bar for individual jobs
  too, switches the button/bar to "Cancelling..." immediately, and the
  cancellation toast summarizes any completed batch work (created, skipped,
  errors). Card tooltips mention how to cancel and reflect the cancelling
  state.
- The 1080p proxy settings block uses fixed-height buttons, dedicated progress
  rows and a separate confirmation row, keeping alignment across languages and
  at the minimum window size.
- Test suite expanded to 74 tests: proxy-cache orphan/partial cleanup, ffmpeg
  progress-line parsing, proxy batch accounting/completion and cancelled proxy
  jobs, plus a release-metadata coherence test (SOURCE.txt, installer script,
  CHANGELOG and README must match `Cargo.toml`).
- CI and release workflows now enforce `cargo fmt --check` and
  `cargo clippy --all-targets -- -D warnings`, and the release workflow checks
  that every expected artifact exists and every SHA-256 checksum matches before
  publishing. The codebase was formatted with rustfmt and is clippy-clean.
- Logging is bounded: `aura.log` rotates at 2 MB keeping 3 backups, and old
  `mpv-*.log` files are pruned at startup (keeps the 24 newest, drops files
  older than 14 days).
- Removed dead code (`display_number`, `MonitorInfo::number`) so `cargo check`
  and release builds are warning-free.
- Large modules were split without behavior changes: `app.rs` into
  `app/{commands,downloads,proxy_ops}.rs`, `ui/library.rs` card renderer into
  `ui/card.rs`, `ui/mod.rs` playback bar into `ui/playback.rs`; shared
  download/checksum/extraction helpers now back both mpv and ffmpeg installers.

## [1.4.1] - 2026-12-26

### Changed

- Proxy cache lookups are now pure in-memory operations: valid proxy paths,
  native-1080p marks and total cache size are cached instead of stat-ing files
  for every visible card on every repaint. A low-frequency revalidation (every
  2 s) drops entries whose source changed or whose proxy file disappeared,
  deletes stale proxies and swaps playback back to the original when needed;
  index loads prune invalid entries and writes stay atomic.

### Fixed

- Switching the wallpaper FPS limit back to "Unlimited" now removes the mpv
  `fps` filter live: the filter is labeled (`@aura-fps`) so `vf remove` actually
  clears it, instead of the previous silent no-op.
- Corrected mixed-language strings in English and Spanish (French labels in
  Settings) plus missing accents and typos across Spanish and French, and
  pointed the ffmpeg-missing toast to the 1080p proxy section.
- Videos that are already 1080p or smaller are remembered in the proxy cache
  (`native.json`) and shown as "1080p nativo" on their card instead of offering
  `+ Proxy 1080p` again; the library batch skips them as well.
- ffmpeg availability and encoder are re-checked when Settings opens or the
  window regains focus, so an ffmpeg installed after startup is detected
  without restarting Aura.

## [1.4.0] - 2026-12-22

### Added

- **1080p proxies for 4K videos** (Settings > 1080p proxy): on-demand downscaled
  copies stored in `%LOCALAPPDATA%\Aura\cache\proxies` and used automatically on
  screens of 1920×1080 or smaller, cutting 4K decoding GPU usage roughly 4× on
  1080p displays (the original 4K file is never modified). Each video card in the
  Library shows a `+ Proxy 1080p` chip (progress while building, filled
  `PROXY 1080p` when ready; click again to delete it), multi-selection can queue
  selected videos, and Settings > 1080p proxy offers library-wide generation,
  progress/cancel, cache stats and cleanup. ffmpeg is optional: Aura detects it
  or downloads a portable build (~35 MB) on request, picks NVENC/QSV/AMF when
  available (libx264 fallback), and hot-swaps running wallpapers to the proxy
  via mpv IPC. New CLI commands: `proxy <file>`, `proxy-all`, `proxies-clear`.

## [1.3.0] - 2026-12-22

### Added

- Settings > Performance: configurable **frame rate limit** for animated
  wallpapers (`fps_limit`: 0 = source rate, 24, 30 or 60 fps) and **video
  scaling quality** (`video_quality`: high / balanced / low). High keeps the
  previous mpv defaults (Lanczos); Balanced switches to bicubic; Low uses
  bilinear and drops frames when the GPU falls behind. Changes apply live to
  running wallpapers through mpv IPC and to new ones on start; existing
  `config.json` files keep working with the previous defaults (unlimited FPS,
  high quality).

## [1.2.0] - 2026-12-22

### Fixed

- Starting hidden (`--hidden` / `--autostart`) no longer saves the off-screen
  parking position as the window placement, which could reopen the window
  invisible from the tray.
- "Start minimized to tray" is now respected when Windows launches Aura at
  logon (`--autostart` no longer forces hidden).
- Changing the scaling mode of a static (image) wallpaper now re-applies it
  immediately and persists even when the assignment is resolved by monitor
  identity or the wildcard fallback.
- "Stop here" restores the captured original static wallpaper of that screen
  and removes its pending assignment consistently.
- Missing wallpaper files (unplugged drive, offline network share) keep their
  assignment instead of being deleted permanently at startup.
- Failed thumbnails are cached as failed instead of being retried every frame;
  large local images and remote thumbnails have size/pixel limits, EXIF
  orientation is applied, and stale caches/partial downloads are cleaned up at
  startup.
- Rescans cancel the previous scan and ignore stale results; Ctrl+click card
  selection, folder filter, sorting and a clickable favorite button were added
  to the Library.
- Double-clicking a Library card no longer restarts the wallpaper twice.
- The About page version/update row no longer expands vertically and pushes
  the rest of the page down.
- Explore now uses the same shared rounded media card as the Library (rounded
  thumbnails, placeholders, fade and badges). Card right-click menus were
  replaced by visible on-card actions: Apply (with a styled monitor/screen
  dropdown), favorite heart and trash with a confirmation popover.
- Remote cards can be favorited before downloading and apply/download directly
  to the selected screen from the Apply dropdown.
- Quick switcher (Ctrl+Alt+W): cinematic/dock carousel wrap-around now slides
  forward seamlessly across the last -> first item (and backward when going
  back) without rewinding through the whole list or extra repaints. Pressing
  Enter or clicking a card opens a styled screen chooser modal (screen 1
  selected by default, arrow/WASD select, Enter or click applies, Esc cancels
  back to the HUD) instead of applying immediately to every screen.
- Typography hierarchy refreshed: body uses Segoe UI Semibold (no longer thin),
  page and section titles use real Segoe UI Bold, and the theme's `.strong()`
  text color was fixed so bold labels stay readable on dark themes.
- Window layout: title bar/content share one seamless translucent background
  without straight panel divisions or outer borders; the sidebar is now a
  floating rounded card with an inner rounded border, matching the rounded
  playback bar.
- Settings > Appearance: optional independent colors for the playback bar
  (bar background + button surface) with "use app accent/colors" as the default
  mode, plus automatic WCAG contrast for text/icons.
- New full-width rounded bottom playback bar with an inverted, opaque scheme
  (accent-colored bar surface, app primary colors for controls, WCAG-based
  contrast text): current wallpaper name and live state, centered
  previous/play-pause/next/stop buttons, a custom high-contrast volume slider
  + mute, and a screen target selector dropdown ("All screens" or one monitor). Previous/next, pause/resume and stop act on the selected screen
  (including per-screen manual pause and battery/fullscreen overrides); the old
  playback/status controls were removed from the sidebar.
- Quick switcher HUD now explicitly claims foreground/keyboard focus when
  opened from the global hotkey (winit focus command plus a Win32
  foreground/thread-attach fallback), so arrows/Enter/click work immediately
  without first clicking the overlay.
- Displays page redesigned: instead of stacked per-screen cards, a segmented
  selector switches the open screen menu (screen 1 selected by default, and the
  desktop map is clickable too). The selected screen panel keeps its actions
  and scaling plus a new horizontally scrolling strip of library wallpapers;
  clicking one applies it to that screen immediately.
- Resetting the configuration stops playback and restores originals before
  clearing assignments; the quit watchdog saves config and restores originals
  before forcing exit.
- The mpv download verifies the upstream SHA-256 asset when published; the
  updater rejects non-official asset URLs and no longer offers the installer
  flow to portable builds; IPC applies reject unsupported file extensions;
  online downloads show progress, can be cancelled and clean up `.part` files.
- French strings now include proper accents and the installer/error strings
  are localized.

### Changed

- UI: minimum window size reduced to 900x560 for 1366x768 @125%; all window
  edges/corners resize; title-bar buttons have tooltips and focus rings;
  keyboard shortcuts Ctrl+1..5 (pages), Ctrl+Tab (cycle), Ctrl+F (search);
  custom cards/nav/HUD expose accessibility labels and keyboard activation.
- UI: localized text sizes are at least 11 px for body hints; card names and
  folders are truncated by measured glyph width; light/custom themes no longer
  mix hard-coded dark placeholders; disabled widgets keep their muted style;
  content surfaces follow the window opacity; toasts are queued, errors last
  longer and any toast can be clicked to dismiss.
- UI: Settings has a section search, saved indicator, show/hide + test buttons
  for API keys, full-row clickable checkboxes and an explanation for the desktop
  parent mode; sidebar shows active instances, current wallpaper and quick
  volume/mute; Online cards show applied badges and cancel in-flight downloads;
  HUD page dots use a sliding window and only repaint while animating.

## [1.1.5] - 2026-11-17

### Changed

- Closing the window with the X button or with "Close window" from the taskbar
  now always hides Aura in the notification area instead of quitting when the
  window is not in the foreground. The process, engine, global hotkeys and quick
  switcher keep running, and the taskbar entry is removed explicitly through
  `ITaskbarList::DeleteTab` (toggling `WS_EX_TOOLWINDOW` alone left the button on
  screen on some Windows builds).
- The taskbar click that closes the window also activates it; a short grace
  period after hiding ignores that activation so the window never reopens by
  itself (Task Manager's "Switch to" still restores it).
- Reopening from the tray restores the window where it was: size, position and
  maximized state survive the round trip.
- The tray context menu now mirrors playback: the pause entry becomes "Resume"
  while paused (and back), the tooltip reports the state, and entries that do
  not apply (stop/pause without a wallpaper, next/previous/switcher without a
  library) are disabled. A left click (single or double) on the icon opens Aura;
  right click opens the menu.
- Tray events are collected by a background forwarder thread that wakes the UI
  loop with a real window message. Menu selections such as Open, Pause or Quit
  now run even if the parked window is idle and Windows stopped delivering
  paint messages to it.
- A closed window no longer reopens by itself: the foreground-based restore
  heuristic and the update-notice auto-show were removed. Use the tray icon to
  bring Aura back.
- A system shutdown or log-off still exits Aura; "Quit" in the tray menu ends
  the process completely.

## [1.1.4] - 2026-11-03

### Fixed

- The window could not be moved by dragging Aura's own title bar since 1.1.1.
  The window procedure subclass that suppresses the default non-client frame
  (`WM_NCACTIVATE`) also hid the activation message from winit, so winit never
  marked the window as active and `egui-winit` skipped `StartDrag` whenever
  `Window::has_focus()` was false. A synthetic activation message is now sent
  once while the window is still hidden (so the frame paint is invisible) and
  winit records the active state; later activations are still answered by the
  subclass and never repaint the OS frame. This also restores
  `InputState::focused`, so text fields paint their cursor again.

## [1.1.3] - 2026-10-30

### Changed

- Auto-pause is now per monitor. A fullscreen game or video only pauses the
  animated wallpaper on the screen it covers; the other screens keep playing.
  Two fullscreen apps pause both screens, and closing them resumes the affected
  wallpaper. The "desktop covered" (occlusion) pause works the same way: a
  maximized window on one screen no longer freezes the wallpaper on another.
  Occlusion and fullscreen are classified from a single window enumeration, and
  windows sitting behind a fullscreen app do not count as occlusion. Battery
  remains global. Exclusive fullscreen apps whose window cannot be enumerated
  fall back to pausing every screen, as before.
- The playback status in the sidebar only reports "paused" when every running
  wallpaper is paused, so a game on one screen no longer makes the other
  (still animated) screen look paused.
- Resuming playback while an auto-pause condition is active is remembered per
  monitor (and globally for battery) until that condition disappears.

## [1.1.2] - 2026-10-29

### Fixed

- Display state was lost after updating the GPU driver while Aura was running.
  Windows renumbers the display devices (`\\.\DISPLAY1` → `\\.\DISPLAY6`) and the
  saved per-monitor assignments kept pointing at names that no longer existed,
  so the wallpapers were not restored and the Library showed several display
  numbers on the same card (a stale `1` next to the real `6`). Assignments now
  store the stable PnP identity of the panel (`Assignment.monitor_id`) and are
  re-linked to the current device name at startup and whenever the topology
  changes. Library badges and the "applied" state only consider connected
  screens, so disconnected entries can no longer add phantom numbers.
- Static wallpapers could be applied to the wrong monitor because
  `IDesktopWallpaper` was indexed with the `EnumDisplayMonitors` position.
  Both lists have different orders and the COM one can keep a phantom monitor
  from the previous driver. The panel is now resolved by identity, ignoring
  phantom entries.
- `EnumDisplayMonitors` results are deduplicated and sorted (primary first),
  preventing duplicated entries for one panel after a driver update from
  drawing two numbers on the same screen.
- `aura doctor` prints each monitor's stable identity and the number of monitors
  exposed by `IDesktopWallpaper`, which makes ghost displays easy to spot.

### Changed

- Screens are now numbered contiguously in the UI (`Pantalla 1`, `Pantalla 2`,
  Library badges `1`, `2`…) over the monitors that are connected, primary
  first. The raw Windows device suffix (`\\.\DISPLAY6`) is still used
  internally for assignments but is no longer shown as the display number, so
  a driver update can no longer leave the app numbering two screens `6` and
  `7`.

## [1.1.1] - 2026-10-28

### Fixed

- White "other theme" frame flash when opening the window. The palette was
  applied before egui knew the system theme, and `set_visuals`/`set_style` only
  write the style slot of the *currently resolved* theme. On a light Windows
  theme the first frames could therefore render with egui's default light
  style (white surfaces and a white native frame). The theme is now pinned with
  `ThemePreference`, the palette is written to both style slots, the native DWM
  theme follows the app palette, and DWM's 1 px system border is removed with
  `DWMWA_BORDER_COLOR`. The window is revealed after three painted frames while
  the clear color stays opaque, so a stale buffer can never show white.
- White system frame on every window activation (Alt+Tab, restore from
  minimized, unhide from the tray). winit keeps `WS_CAPTION`/`WS_THICKFRAME` on
  undecorated windows, and `DefWindowProc` paints the default non-client frame
  and caption buttons over the borderless UI when it receives `WM_NCACTIVATE`.
  The main window procedure is now subclassed to answer `WM_NCACTIVATE` /
  `WM_NCPAINT` itself, so the OS frame is never drawn. Verified with a
  frame-by-frame capture: the white 7 px ring plus caption buttons that appeared
  on activation are gone, while focus, resize, minimize and maximize keep
  working.

## [1.1.0] - 2026-10-26

### Changed

- Per-display applied badges are now shown **only in Library**. Explore cards
  return to their discovery-focused layout: they no longer probe local
  assignments or draw applied-state overlays and accent borders.
- The downloader keeps using the deterministic local filename helper, so
  catalog downloads continue to be stored and reused predictably.

## [1.0.19] - 2026-10-26

### Added

- Per-display applied badges in the **Library** and **Explore** cards. Each
  card now shows the Windows display number (`1`, `2`, …) where that image or
  video is currently assigned, including the same wallpaper on several
  displays. Detection uses the real per-monitor assignments instead of the
  single global `last_applied` value.
- Explore locates already-downloaded catalog items with the same deterministic
  filename used by the downloader, so their badges survive navigation.

### Fixed

- White flash while opening the app. A timer forced the window visible after
  300 ms even when the first OpenGL frame had not been presented yet. The
  window is now revealed only after two painted frames, the first frame is
  cleared with the opaque theme background, the default white window-class
  brush is removed and DWM dark rendering is requested.

### Changed

- Repository `.gitignore` now excludes local agent/editor tooling, build and
  packaging artifacts, logs, temporary files, secrets and OS noise, keeping
  version control focused on the application source and release metadata.

## [1.0.18] - 2026-10-26

### Fixed

- Pause/resume/stop could stop reaching mpv after a failed IPC write. The
  persistent connection kept a cloned reader handle alive, so mpv never
  accepted a reconnection and the video stayed paused (including the Windows
  media controls) until the app was restarted. Commands now use a short-lived
  connection and wait for mpv's acknowledgement.
- The play/pause button now toggles the real playback state instead of only
  the manual pause flag, so a video paused by fullscreen/occlusion can be
  resumed with one click.
- Pause state is reasserted for a few ticks after a change and then stops,
  avoiding both lost commands and fighting the Windows media controls.
- Application shutdown now waits briefly for mpv and kills it if necessary,
  preventing orphan mpv processes when the quit command cannot be delivered.

## [1.0.17] - 2026-10-25

### Added

- Visible language picker in **Settings -> General** for Spanish, English and
  French. The window, tray menu, status text and errors update immediately.
- README screenshots for the library, Explore and Settings.

### Performance

- Library search and filters are cached and only rebuilt when the query,
  filter, item list or favorites change. Item names/folders are pre-lowercased
  during the scan, so a 25k-item collection is not re-scanned every frame.
- Favorites use a `HashSet`, making favorite filters and card badges O(1).
- Thumbnails are generated/downloaded by four parallel workers with a shared
  HTTP client, and uploaded to the GPU in small per-frame batches.
- Thumbnail textures are capped and evicted with an LRU policy (bounded GPU
  memory when browsing several catalogs).
- Explore loads on first visit instead of during startup, reuses one HTTP
  client, borrows remote items instead of cloning them every frame, and caches
  remote thumbnail keys.
- The pause watcher skips disabled battery checks and enumerates all windows
  once for every monitor instead of once per monitor.
- Adaptive repaint pacing: 60 fps only for HUD animations, 20 fps while
  loading, 5 Hz when idle and 2 Hz while parked in the tray.
- Window creation is now hidden until the first themed frame is ready, which
  removes the startup white/transparent flash.
- Startup no longer waits three seconds for another instance: the
  single-instance mutex makes the first launch skip the pipe probe, the mpv
  version probe runs in the background and monitor enumeration happens once.
- Applying a wallpaper no longer decodes the image for its accent color on the
  UI thread.

### Fixed

- Switching providers while Explore was loading could leave the catalog stuck
  on a spinner forever. Requests now carry a generation and stale results are
  discarded.
- Pause/resume is re-asserted every engine tick and explicit button presses
  force an IPC write, so a command lost while mpv was starting no longer
  desynchronizes the button.
- mpv IPC keeps a persistent connection with a drain thread instead of
  reconnecting for every command, cutting pause/resume latency.
- A UTF-8 BOM in `config.json` (for example after editing it with Notepad)
  no longer discards the configuration.
- The legacy per-monitor thumbnail key is filled once at startup instead of
  calling `metadata`/SHA-256 from the Displays page every frame.
- MotionBGS failures are now classified: IP/Cloudflare block, rate limit,
  network outage or empty search. A block shows a clear message recommending
  a VPN/proxy, a button to open the site in the browser and a manual retry
  only. Nothing is retried automatically.
- Successful MotionBGS pages are cached in memory and on disk for 20 minutes.
  Switching back to a category or repeating a search no longer hits the site;
  **Refresh** and **Retry** bypass the cache explicitly.

## [1.0.16] - 2026-10-25

### Fixed

- Removed the full-window resize overlay introduced in 1.0.14 that could
  block clicks and leave the UI unmanageable. Resizing is now done from a
  small bottom-right grip, and the rest of the window is interactive again.
- The main window now has rounded corners (10 px) through a window region;
  maximized windows stay square.
- Tray **Quit** now guarantees a complete process exit: a watchdog forces
  `exit(0)` after 3 seconds if the graceful engine shutdown hangs.

## [1.0.15] - 2026-10-25

### Changed

- The official installer and ZIP no longer bundle mpv; Aura downloads it on
  first use. The distributed binaries now contain only Aura's own GPL code
  (plus documentation and the public certificate), removing the
  mpv/FFmpeg redistribution obligation.
- Add `THIRD_PARTY_LICENSES.txt` with the full license texts of the Rust
  crates, the embedded egui fonts and the component-specific licenses.
- Add `SOURCE.txt` with the exact source-code tag and license information.
  Release assets now include `LICENSE`, `NOTICE`,
  `THIRD_PARTY_LICENSES.txt` and `SOURCE.txt`.
- Add an unofficial-port disclaimer, the mpv download notice and an About
  button that opens the third-party licenses.
- Update the release workflow to build the installer and ZIP without mpv and
  to link the exact source tag.

## [1.0.14] - 2026-10-25

### Added

- Custom, theme-aware title bar with the app logo, drag-to-move,
  double-click to maximize, and minimize/maximize/close buttons.
- Separate opacity controls for the main container, sidebar and title bar in
  **Settings -> Appearance**, plus a "same opacity for all three" link and a
  "match main" shortcut.
- Edge and corner resize handles for the borderless window.
- A subtle window border so the app keeps its shape on the desktop.

### Changed

- The title bar follows the selected theme and opacity instead of the native
  Windows chrome.
- Window decoration is client-side; the native title bar is gone.

## [1.0.13] - 2026-10-25

### Added

- Translucent main window with a configurable opacity in
  **Settings -> Appearance** (40-100%).
- The left navigation bar uses a darker, slightly more opaque surface than
  the content so it contrasts with the main container.

### Changed

- The window is created with a transparent surface and eframe clears with a
  transparent color; the content panel paints the configured alpha so the
  desktop shows through behind it.
- Cards, dialogs and text remain opaque for readability.

## [1.0.12] - 2026-10-24

### Added

- Automatic update checks against GitHub Releases (cached for 6 hours). A
  toast announces a new version at startup, and the About page shows an update
  badge, the release notes and a download button.
- In-app update: downloads the installer, verifies its SHA-256 against the
  published checksum and launches it. The installer closes Aura and
  relaunches the new version.
- Theme personalization in **Settings -> Appearance**: Aura Dark, Midnight,
  Light and Custom presets, a custom background color, a manual accent color
  with presets, and the existing wallpaper extraction toggle.
- Theme preset and accent color are persisted in the configuration.

### Changed

- Every custom-painted surface uses the active theme palette, so the light
  theme is readable (page titles, toasts, banners, filter chips, keycaps and
  badges).

### Fixed

- Startup "wallpaper applied" toasts no longer hide the update notification.

## [1.0.11] - 2026-10-24

### Added

- Global keyboard shortcuts are suspended while a fullscreen app (usually a
  game) is in the foreground, so game key combinations reach the game instead
  of being swallowed by Windows. They are registered again as soon as the app
  closes or leaves fullscreen. The tray menu keeps working.

### Changed

- The fullscreen/occlusion watcher now drives both auto-pause and shortcut
  suspension. The quick switcher viewport is excluded, so its own shortcuts
  keep working while it is open.

## [1.0.10] - 2026-10-24

### Fixed

- The quick switcher no longer closes (and flickers) when `Ctrl+Alt+W` is
  released. `global-hotkey` emits both Pressed and Released events and the app
  was acting on both; only Pressed is handled now, so all shortcuts fire once.
- `Ctrl+Alt+W` now toggles the HUD: press to open, press again to close.
- Opening the quick switcher no longer brings the parked main window back, and
  closing it no longer pops the main window on screen.
- Moving the mouse over the Cinematic/Dock carousel no longer changes the
  selection; only the keyboard and wheel navigate.

### Changed

- Cinematic and Dock are now smoothly animated, frame-rate independent
  carousels: arrows/WASD move one card and `PageUp`/`PageDown` move a page.
- Cinematic cards have more spacing and no overlapping labels; the Dock has
  wider gaps.
- The page counter and redundant labels are hidden in carousel modes.
- Updated the HUD hint text for the new toggle and paging behaviour.

## [1.0.9] - 2026-10-24

### Added

- Monitor numbers everywhere: "Pantalla 1", "Pantalla 2"... on the Displays
  map, the monitor cards and the library "apply to" menu, matching the numbers
  shown by **Windows Settings → Display → Identify**.
- Large number badges on the virtual desktop map.

### Fixed

- Clicking an entry in a library or Explore context menu (for example a
  monitor in "Todas las pantallas") no longer also clicks the card underneath
  the popup.

## [1.0.8] - 2026-10-24

### Added

- Proper Windows installer (Inno Setup) with welcome, license, tasks and
  language pages (Spanish/English).
- Start Menu group (`Aura Engine`), optional desktop shortcut and optional
  start-with-Windows task.
- Apps & Features entry with publisher, version, icon and uninstaller.
- `App Paths` registration so `aura` works from Win+R and the Start menu.
- Optional trust task for the public self-signed certificate.
- Uninstall prompt to remove settings, cache and downloaded wallpapers.
- Installer bundles mpv, so video wallpapers work offline after installing.
- Release workflow builds and publishes the installer next to the `.exe`
  and `.zip`; the CI ZIP now includes mpv as well.

### Fixed

- Task Manager "End task" now closes Aura instead of hiding it to the tray.
- Task Manager "Switch to" brings the parked window back on-screen.
- First run adopts the autostart state created by the installer.
- The installer closes a running instance before upgrading or uninstalling,
  including silent installs.
- The autostart value is rewritten to the installed location and removed on
  uninstall, replacing the legacy PowerShell value.
- A named mutex lets the installer detect a running instance.
- The parked window no longer pops up on a `--hidden` startup when Windows
  gives it the foreground.

## [1.0.7] - 2026-10-24

### Added

- MotionBGS category chips in **Explore**: All, Anime, Games, 4K, Superhero and Nature.
- `aura motionbgs <category>` to open Explore directly in a MotionBGS category.
- `--category` support for `search-motionbgs` and `download-motionbgs`.

### Fixed

- Missing wallpaper assignments (deleted downloads, temp files) no longer create black host windows; they are removed on startup.
- A failed video/image application no longer persists a broken assignment.

## [1.0.6] - 2026-10-24

### Added

- MotionBGS provider with search, pagination, thumbnails, 4K/1080p selection and one-click download/apply.
- MotionBGS CLI helpers (`search-motionbgs`, `download-motionbgs`).

## [1.0.5] - 2026-10-24

### Added

- Honeycomb quick switcher: 5 columns x 3 rows per page, separated hexagons, larger thumbnails, shadows and accent glow.
- Page navigation with side arrows, mouse wheel, arrows/WASD, PageUp/PageDown, Home/End and page dots.
- Hold-to-show mode for `Ctrl+Alt+W`; releasing the shortcut closes the HUD.
- Manual resume overrides the current auto-pause condition until it disappears.

### Fixed

- Pause/resume commands were delayed or lost because the persistent mpv IPC connection could stall; each command now uses a short-lived connection.
- Video-to-video switching no longer hides the host window.

## [1.0.4] - 2026-10-24

### Added

- MotionBGS online catalog (HTML card scraping, 4K/HD endpoints).

## [1.0.3] - 2026-10-24

### Fixed

- **About** page ran `mpv --version` on every frame, pinning a CPU core.
- Library, Displays, Explore and the HUD no longer clone the whole collection or hash thumbnails every frame.
- Cached config/data paths and thumbnail keys.

## [1.0.2] - 2026-10-24

### Fixed

- **Settings** page ran `mpv --version` on every frame; the version is now cached and refreshed only when the mpv path changes.

## [1.0.1] - 2026-10-24

### Fixed

- Infinite feedback loop between `IDesktopWallpaper` and `WorkerW`: applying a static wallpaper recreated the desktop layer and re-applied the image every few seconds (screen flicker and UI stalls).
- Static wallpapers no longer create or manage host windows.
- mpv start/stop moved off the UI thread; pause detection moved to a background thread.

## [1.0.0] - 2026-10-24

### Added

- Initial native Windows port of Aura (COSMIC Desktop live wallpaper engine).
- `WorkerW` host windows behind desktop icons and `mpv --wid` playback.
- Multi-monitor support with DPI awareness and hotplug/Explorer restart recovery.
- Native static wallpapers through `IDesktopWallpaper`.
- Auto-pause on fullscreen games, desktop occlusion and battery.
- egui interface: Library, Explore, Displays, Settings and About.
- Local library scanning, thumbnails (mpv frame extraction + Shell fallback), search, filters and favorites.
- Wallhaven, Bing Daily and Pexels catalogs.
- Tray icon, global hotkeys and single-instance named-pipe IPC.
- CLI (`next`, `prev`, `apply`, `pause`, `stop`, `switcher`, `status`, `doctor`, `install-mpv`, ...).
- Portable mpv auto-download and packaging scripts.
