<div align="center">
  <img src="docs/readme/banner.png" alt="Aura Engine — Live wallpapers, behind your desktop icons" width="100%" />

  <h3>Live wallpapers, behind your desktop icons.</h3>

  <p>
    <img alt="Windows 10/11 x64" src="https://img.shields.io/badge/Windows-10%2F11%20x64-0078D6?style=for-the-badge&logo=windows11&logoColor=white">
    <img alt="Rust stable" src="https://img.shields.io/badge/Rust-stable-000000?style=for-the-badge&logo=rust&logoColor=white">
    <img alt="egui + mpv" src="https://img.shields.io/badge/egui%20%2B%20mpv-FF6B6B?style=for-the-badge">
  </p>
  <p>
    <img alt="74 tests passing" src="https://img.shields.io/badge/tests-74%20passing-2EA043?style=flat-square">
    <img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square">
    <img alt="Release v1.5.1" src="https://img.shields.io/github/v/release/Amaru221/AuraEngine?style=flat-square&color=7C5CFF">
  </p>
</div>

<p align="center">
  <b>English</b> · <a href="README.es.md">Español</a> · <a href="README.fr.md">Français</a>
</p>

**Aura Engine** turns Windows into a live desktop: videos and static wallpapers render **behind your desktop icons**, with true multi-monitor support, smart per-screen auto-pause, online catalogs and a modern interface localized in **Spanish, English and French**. It is an unofficial Windows port of [Aura](https://github.com/antwny/aura) (COSMIC Desktop), built with **Rust + egui + mpv**.

```text
UI (egui) ──► WorkerW / Progman host window ──► mpv --wid ──► video
    │                        ▲
    └── IPC (named pipe) ────┘  JSON config + in-memory state
```

---

## 📥 Download · Release 1.5.1

| File | What it is |
|---|---|
| **[`aura-v1.5.1-windows-x64-setup.exe`](https://github.com/Amaru221/AuraEngine/releases)** | **Recommended installer**: Start menu group, optional desktop shortcut, optional launch with Windows, entry in **Installed apps** and uninstaller. |
| `aura-v1.5.1-windows-x64.exe` | Portable executable. |
| `aura-v1.5.1-windows-x64.zip` | Portable package with documentation, `install.ps1` / `uninstall.ps1` and the public certificate. |

Every artifact ships with its own `.sha256` file. Downloads:
<https://github.com/Amaru221/AuraEngine/releases>

```powershell
# Silent install
.\aura-v1.5.1-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

> **Note:** official packages **do not include mpv or ffmpeg**. Aura downloads mpv on first use and downloads ffmpeg only if you decide to create 1080p proxies.

**Highlights of 1.5.1:** a folder button on Library cards that reveals the wallpaper in Explorer with the file selected, a redesigned Explore pagination footer with an always-visible **Load more** button and loading state, native file pickers owned by Aura's main window (never hidden behind it) and the corrected folder icon glyph. In-app updates check the latest [GitHub Release](https://github.com/Amaru221/AuraEngine/releases) and verify its SHA-256.

---

## ✨ What makes Aura Engine special

- **Wallpaper behind your icons.** Each screen gets a borderless, click-through child window reparented into the desktop `WorkerW`/`Progman` layer; mpv renders into it with `--wid`. No window floats above your desktop.
- **True multi-monitor.** One mpv instance per screen with independent resolution, DPI and position. Hosts reconnect automatically when displays are connected/disconnected or Explorer restarts.
- **Persistent per-panel assignments.** Wallpapers are bound to each monitor's PnP identity instead of `\\.\DISPLAYn`, so they survive GPU driver updates, port changes and display renumbering.
- **Smart per-screen auto-pause.** Pauses only the affected screen when a fullscreen game or D3D app is running (`SHQueryUserNotificationState`) or when real window occlusion covers that desktop; battery state pauses globally. Shortcuts and the switcher are disabled while a fullscreen app is in the foreground.
- **1080p proxies on demand.** Downscaled H.264 copies (max 1920×1080) of 4K videos, created once with the best available encoder — NVENC, QSV, AMF or libx264 — cached and applied automatically on screens of 1920×1080 or smaller, without touching the original.
- **Native static wallpapers.** Applied through `IDesktopWallpaper`, including restoring the original wallpaper when Aura exits.
- **Fast, non-blocking UI.** mpv starts/stops off the UI thread, occlusion checks run separately, library filters and proxy lookups are cached in memory, thumbnails load in parallel and repaints are adaptive.
- **Complete CLI and single instance.** A named pipe enforces a single instance and exposes every action, including `doctor`, proxy batches and MotionBGS search/download.

---

## 📸 Screenshots

### Library

<p align="center">
  <img src="docs/readme/library.png" width="860" alt="Aura Engine Library with thumbnail cards, proxy chips, favorite hearts and the reveal-folder button" />
</p>

<p align="center"><sub>Local library with mpv-extracted thumbnails, search, type filters, sorting, favorites, multi-select, per-screen badges and 1080p proxy chips — plus the folder button that reveals the file in Explorer.</sub></p>

### Explore

<p align="center">
  <img src="docs/readme/explore.png" width="860" alt="Aura Engine Explore with MotionBGS catalog, categories and the Load more footer" />
</p>

<p align="center"><sub>Online catalogs (Wallhaven, Bing Daily, MotionBGS, Pexels) with categories, global search and the redesigned pagination bar: provider and result count on the left, always-visible <b>Load more</b> on the right.</sub></p>

### Settings, 1080p proxies and displays

| Settings | 1080p proxy | Displays |
|:---:|:---:|:---:|
| <img src="docs/readme/settings.png" width="280" alt="Aura Engine Settings: General and Appearance sections" /> | <img src="docs/readme/proxy.png" width="280" alt="Aura Engine Settings: 1080p proxy section with ffmpeg status and encoder" /> | <img src="docs/readme/displays.png" width="280" alt="Aura Engine Displays: per-monitor preview and wallpaper picker" /> |

<p align="center"><sub>Live language switch (ES/EN/FR), themes and opacity in Settings; on-demand 1080p proxy management with ffmpeg/encoder detection; per-screen wallpaper assignment with panel previews and scaling modes.</sub></p>

---

## 🧩 Features

| Area | What it includes |
|---|---|
| **Desktop & playback** | Animated video behind desktop icons via `WorkerW`/`Progman`; native static wallpapers via `IDesktopWallpaper`; audio volume and mute over mpv IPC; bottom playback bar with controls and a screen selector. |
| **Multi-monitor** | Independent mpv instance, resolution, DPI and position per screen; automatic reconnect on display hot-plug, topology changes and Explorer restarts; assignments stored by monitor PnP identity and renumbered as `1..=N` (primary first). |
| **Auto-pause** | Per-screen pause for fullscreen games/D3D apps and real window occlusion; global pause on battery; shortcuts pause while fullscreen apps are focused. |
| **Performance** | Live FPS limit (`0/24/30/60`) and scaling quality (High, Balanced, Savings); on-demand 1080p proxy generation with NVENC/QSV/AMF/libx264, batch progress, cancellation and cache cleanup; proxy cache in memory with low-frequency revalidation. |
| **Library** | Thumbnail cards extracted with mpv, search, type filters, sorting, favorites, multi-select, apply-to-all-screens or per-screen, per-screen badges, proxy chips (`+ Proxy 1080p`, progress, `PROXY 1080p`, `1080p native`) and reveal-in-Explorer folder button. |
| **Explore** | Wallhaven, Bing Daily, MotionBGS (Anime, Games, 4K, Superhero, Nature) and Pexels (optional free key); text search; redesigned pagination footer with provider, count, loading state and **Load more**. |
| **Quick switcher (HUD)** | Grid, cinematic and dock styles; keyboard, wheel and mouse navigation; respects the active Library filter/search and shows it in its header. |
| **Themes & UI** | Aura Dark, Midnight, Light and Custom themes with accent color and independent container/sidebar/title opacity; dynamic accent extracted from the wallpaper (optional Windows accent tint); borderless translucent window with drag bar and rounded corners; tray icon with full menu and clean exit. |
| **Online & updates** | Auto-download of portable mpv and optional ffmpeg from GitHub; automatic updates from GitHub Releases with SHA-256 verification; bounded logs (`aura.log` rotates at 2 MB, old mpv logs pruned). |
| **CLI & system** | Single instance via named pipe; full CLI; global shortcuts; per-page shortcuts; interface localized in Spanish, English and French with instant switching. |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    UI["egui UI<br/>Library · Explore · Displays · Settings · About"] -->|named-pipe IPC| APP["App state<br/>config + engine + windows"]
    APP --> HOST["Host windows<br/>WorkerW / Progman"]
    HOST --> MPV["mpv --wid<br/>one instance per screen"]
    MPV --> DESK["Videos behind desktop icons"]
    APP --> STATIC["IDesktopWallpaper<br/>static wallpapers"]
    APP --> ONLINE["Online catalogs<br/>Wallhaven · Bing · MotionBGS · Pexels"]
    APP --> PROXY["1080p proxy cache<br/>ffmpeg · NVENC/QSV/AMF"]
    APP --> TRAY["Tray icon · shortcuts<br/>quick switcher HUD"]
```

- **Host layer** (`src/platform/host.rs`): creates borderless click-through child windows, sends `0x052C` to `Progman` so Explorer creates `WorkerW`, and reparents each host into the desktop layer (on Windows 11 24H2+ it is usually a `WorkerW` child of `Progman`).
- **Engine** (`src/engine/`): launches `mpv.exe --wid=<HWND> --loop-file=inf --no-config --input-ipc-server=\\.\pipe\aura-…` per screen, talks JSON over the named pipe on separate threads and extracts thumbnails.
- **App** (`src/app/`): single owner of state, config, engine, downloads, proxy batch orchestration, windows, tray and shortcuts; exposes commands to the IPC server and CLI.
- **Platform** (`src/platform/`): monitor enumeration, DPI and power state, fullscreen/occlusion detection, `IDesktopWallpaper`, and the named-pipe server/client.
- **Why not `mpvpaper`?** It depends on `wlr-layer-shell` (Wayland) and Unix sockets. The Windows equivalent is `mpv --wid` over `WorkerW`, which is what this port implements.

---

## 🚀 Build and run

**Requirements:** Windows 10/11 x64 with Direct3D 11. Optional: Rust stable (MSVC) with Visual Studio Build Tools and the Windows SDK; [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`winget install --id JRSoftware.InnoSetup -e`) to package the installer.

```powershell
git clone https://github.com/Amaru221/AuraEngine.git AuraEngine
cd AuraEngine
cargo build --release
.\target\release\aura.exe

# Quality gates used by CI and Release
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets

# Portable ZIP (dist\aura-v1.5.1-windows-x64.zip)
.\scripts\build.ps1 -Sign

# Inno Setup installer (dist\aura-v1.5.1-windows-x64-setup.exe)
.\scripts\build-installer.ps1 -Sign
```

### Other install options

- **Portable:** run `aura.exe` from the ZIP folder; if `mpv.exe` sits next to it, it is detected automatically. Config lives in `%APPDATA%\Aura`.
- **PowerShell script:** `powershell -ExecutionPolicy Bypass -File .\install.ps1 -TrustCertificate` installs to `%LOCALAPPDATA%\Aura\bin` and creates a Start menu shortcut (options: `-NoStart`, `-NoShortcut`, `-DownloadMpv`).

### Code signing

The bundled executable is signed with a **self-signed** certificate (`CN=Aura Engine (Self-Signed)`, DigiCert timestamp). A self-signed signature does **not** remove SmartScreen on other machines; it is only valid where the `.cer` is imported. To trust it for testing:

```powershell
.\install.ps1 -TrustCertificate
# or manually
certutil -addstore -f -user Root .\certs\aura-selfsigned.cer
certutil -addstore -f -user TrustedPublisher .\certs\aura-selfsigned.cer
```

For public distribution use a CA-issued certificate (Azure Trusted Signing, SignPath.io for OSS, Certum/Sectigo/DigiCert); see `scripts/sign.ps1`. Since 2023 CAs require the private key to live in a token/HSM or cloud service.

---

## 📊 Performance, quality and GPU

| Metric | Result | Where |
|---|---|---|
| Unit tests | **74 passing** | `cargo test --all-targets` |
| Lints / format | `clippy -D warnings` and `rustfmt` clean | CI + Release workflows |
| Video Decode · RTX 3060 · 2× 1080p · 4K H.264 30 fps | **~31.6 %** total (15.6 % + 16.1 %) | original 3840×2160 streams |
| Video Decode · same setup with proxies | **~7.7 %** total (3.6 % + 4.1 %) | 1080p proxies (1920×1080) |

In 4K wallpapers most GPU usage is **video decoding** (*Video Decode* engine). Aura reduces it without touching the originals:

1. Open **Settings → 1080p proxy**.
2. If there is no ffmpeg, click **Download ffmpeg** (portable build, ~35 MB) or choose an existing one.
3. Click **Generate library proxies**, or create/remove individual proxies from each video's chip in the Library (`+ Proxy 1080p` → progress → `PROXY 1080p`).

Proxy details: downscaled copy (max 1920×1080, H.264) created **once** with the best encoder available (NVENC, QSV, AMF, libx264 fallback); stored in `%LOCALAPPDATA%\Aura\cache\proxies` and applied automatically on 1920×1080 or smaller screens while larger screens keep 4K; videos already 1080p or smaller are marked `1080p native` and never processed again; original files are never modified; batch or single-job cancellation is immediate.

The **FPS limit** and **scaling quality** in Settings → Performance apply live. Note that the FPS limit caps presented frames, not decoding — the proxy is the main lever for 4K wallpapers.

---

## 📁 Repository structure

```text
AuraEngine/
├── src/
│   ├── main.rs                 # startup, CLI vs GUI, single instance
│   ├── app/
│   │   ├── mod.rs              # app state, engine, windows, updates
│   │   ├── commands.rs         # IPC commands, tray and shortcuts
│   │   ├── downloads.rs        # online downloads and events
│   │   └── proxy_ops.rs        # 1080p proxy and ffmpeg orchestration
│   ├── cli.rs                  # command-line interface
│   ├── config.rs               # serde config, normalization and paths
│   ├── proxy.rs                # proxy store, ffmpeg probe, worker, cache
│   ├── engine/
│   │   ├── mpv.rs              # mpv process, named-pipe IPC, frame extraction
│   │   ├── installer.rs        # mpv/ffmpeg download, checksum, extraction
│   │   └── mod.rs              # multi-monitor engine
│   ├── platform/
│   │   ├── host.rs             # WorkerW windows, reparenting, diagnostics
│   │   ├── ipc.rs              # named-pipe server/client
│   │   ├── static_wallpaper.rs # IDesktopWallpaper
│   │   └── win.rs              # monitors, DPI, power, fullscreen/occlusion
│   ├── scanner/                # library scan and thumbnails
│   ├── online/
│   │   ├── mod.rs              # Wallhaven, Bing, Pexels
│   │   └── motionbgs.rs        # MotionBGS catalog scraping and cache
│   ├── theme.rs                # palette, Segoe UI/MDL2 fonts, egui styles
│   ├── ui/
│   │   ├── mod.rs              # shell, navigation, overlays
│   │   ├── card.rs             # media card renderer and drawing helpers
│   │   ├── playback.rs         # playback bar and controls
│   │   └── library.rs / explore.rs / monitors.rs / settings.rs / about.rs / switcher.rs
│   └── util.rs                 # paths, rotating logs, hashes, cache cleanup
├── assets/                     # app icon and screenshots
├── docs/readme/                # curated assets for this README
├── certs/                      # public self-signed certificate
├── installer/                  # Inno Setup script
├── scripts/                    # build, sign, source info, installer
├── .github/workflows/          # CI and Release
├── CHANGELOG.md
└── README.md · README.es.md · README.fr.md
```

---

## ⌨️ CLI and shortcuts

### CLI

```text
aura [command]
aura <file> [--monitor \\.\DISPLAY1]

next                 Next wallpaper in the library
prev                 Previous wallpaper
apply <file>         Apply a video or image
pause | resume       Pause / resume
toggle-pause         Toggle pause
stop                 Stop and restore the original wallpaper
proxy <file>         Create a 1080p proxy for a 4K video
proxy-all            Create 1080p proxies for the library
proxies-clear        Delete all generated 1080p proxies
switcher             Open/close the quick switcher
show                 Show the window
settings             Open Settings
library | explore | monitors | about   Open that section
rescan               Rescan the library
status               Current status
doctor               Diagnostics (displays, mpv, ffmpeg, proxies, WorkerW)
install-mpv          Download portable mpv
install-ffmpeg       Download portable ffmpeg for 1080p proxies
set-wallpaper <img> [index]   Static wallpaper (test/diagnostics)
motionbgs <category>          Open Explore in a MotionBGS category
search-motionbgs <text> [--category id]    Search MotionBGS
download-motionbgs <text> [--category id]  Download the first result
                              ids: all, anime, games, 4k, superhero, nature
quit                 Quit Aura
```

If Aura is not running, commands that need it start a hidden instance in the tray.

### Global shortcuts

| Action | Shortcut |
|---|---|
| Quick switcher | `Ctrl + Alt + W` (open/close) |
| Next wallpaper | `Ctrl + Alt + →` |
| Previous wallpaper | `Ctrl + Alt + ←` |
| Pause / resume | `Ctrl + Alt + Space` |
| Stop wallpaper | `Ctrl + Alt + S` |

### Quick switcher (HUD) & main window

- HUD: arrows/WASD to move, `PgUp`/`PgDn` to page, `Enter` to apply, `Space` to pause, `F` for favorite, `Esc` to close. `Ctrl+Alt+W` toggles it.
- Main window: `Ctrl + 1..5` switch pages (Library, Explore, Displays, Settings, About); `Ctrl + Tab` cycles pages; `Ctrl + F` focuses Library search.
- Portable builds show the update notice with a link to the release instead of auto-installing the setup.

---

## ⚙️ Configuration and paths

| Path | Contents |
|---|---|
| `%APPDATA%\Aura\config.json` | Settings and per-monitor assignments |
| `%LOCALAPPDATA%\Aura\bin\mpv.exe` | Downloaded portable mpv |
| `%LOCALAPPDATA%\Aura\bin\ffmpeg.exe` | Optional portable ffmpeg for 1080p proxies |
| `%LOCALAPPDATA%\Aura\cache\proxies` | 1080p proxies (`index.json`, `native.json`, `.mp4`) |
| `%LOCALAPPDATA%\Aura\cache\thumbs` | Thumbnails |
| `%LOCALAPPDATA%\Aura\cache\online` | Cached MotionBGS results (20 min) |
| `%LOCALAPPDATA%\Aura\wallpapers\online` | Catalog downloads |
| `%LOCALAPPDATA%\Aura\logs` | `aura.log` (rotates at 2 MB) and mpv logs |

Configuration is saved atomically and recovered automatically if corrupted. The tray context menu offers Open Aura, Next/Previous wallpaper, Pause/Resume, Quick switcher, Stop wallpaper and Quit. Closing the window keeps Aura in the tray (configurable in Settings).

---

## 🧯 Troubleshooting

**Wallpaper appears above the icons** — Settings → Performance → *Composition mode* → **Progman**, then reapply the wallpaper.

**Videos do not play** — Settings → Engine: check that mpv is detected; use *Download mpv* or point to an `mpv.exe`. See `%LOCALAPPDATA%\Aura\logs\mpv-*.log`.

**Wallpaper keeps pausing** — disable *Pause occluded screens* or *Pause on fullscreen games* in Settings → Performance. Pause is per screen: only the covered screen stops while the rest keep playing.

**Animated wallpaper uses too much GPU** — most 4K usage is video decoding. Create a **1080p proxy** (Settings → 1080p proxy, or the `+ Proxy 1080p` chip on the Library card); it is generated once and used automatically on 1080p or smaller screens. Alternatively lower *FPS limit* (caps presented frames, not decoding) or *Scaling quality*. If usage stays high with the screen covered, check *Pause occluded screens*.

**MotionBGS blocks search** — MotionBGS sits behind Cloudflare and can block a whole IP. If the site also fails in a browser, Aura shows a specific warning: you need a VPN or a proxy with another IP. It does not retry automatically to avoid worsening the block. Loaded results are cached for 20 minutes; **Refresh** and **Retry** do query the site again.

**Slow UI** — Aura avoids per-frame heavy work: mpv version is queried once, thumbnails use cached keys and a memory cap, the library filter recalculates only when the query changes and Explore fetches catalogs the first time you open it. If it persists, check CPU usage:

```powershell
$p = Get-Process aura | Select-Object -First 1
$c = $p.CPU
Start-Sleep 6
$p.Refresh()
"CPU in 6 s: $([math]::Round($p.CPU - $c, 2))"
```

**Windows Defender / SmartScreen** — the executable is signed with a self-signed certificate. Use `install.ps1 -TrustCertificate` or build from source.

**Extra display numbers or missing wallpapers after a GPU driver update** — Windows renumbers devices (`\\.\DISPLAY1` → `\\.\DISPLAY6`) on driver updates. Aura stores the panel identity and rebinds assignments to the correct display on startup and on topology changes; entries for missing displays are ignored in Library and Displays. If config predates this behavior, reapply the wallpaper once. `aura doctor` shows each display's identity and how many paths `IDesktopWallpaper` sees.

---

## 📚 Documentation

- [`README.es.md`](README.es.md) · [`README.fr.md`](README.fr.md) — this README in Spanish and French.
- [`CHANGELOG.md`](CHANGELOG.md) — detailed release history.
- [`LICENSE`](LICENSE) · [`NOTICE`](NOTICE) · [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md) · [`THIRD_PARTY_LICENSES.txt`](THIRD_PARTY_LICENSES.txt).
- [`SOURCE.txt`](SOURCE.txt) — source and build information for the release.

### Differences from Aura (Linux)

| Aura (Linux) | Aura Engine (Windows) |
|---|---|
| `libcosmic` (Wayland) | `egui`/`eframe` |
| `mpvpaper` + `wlr-layer-shell` | `WorkerW` + `mpv --wid` |
| Unix sockets | Named pipes |
| `cosmic-randr` / `wlr-randr` | `EnumDisplayMonitors` |
| D-Bus GameMode / UPower | `SHQueryUserNotificationState` / `GetSystemPowerStatus` |
| `ksni` (StatusNotifier) | `tray-icon` |
| GSettings / COSMIC theme | `IDesktopWallpaper` + Windows accent (opt-in) |
| `.tar.gz` updater | ZIP + Inno Setup installer |

### Credits

- UI: **egui/eframe**; video playback: **mpv**; proxies: **ffmpeg** (NVENC/QSV/AMF/libx264).
- Original Aura: [antwny/aura](https://github.com/antwny/aura) (GPL-3.0-or-later).
- Aura Engine is an **unofficial port**, not affiliated with or endorsed by the original project; distributed **without warranty**.

---

## ⚖️ License and attribution

**GPL-3.0-or-later**. See [LICENSE](LICENSE), [NOTICE](NOTICE) and the full texts in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Source code for a release: `https://github.com/Amaru221/AuraEngine/tree/vX` (replace `vX` with the version tag).

mpv and ffmpeg are **not bundled** with official assets; Aura downloads them on request. mpv is under GPL-2.0-or-later (some parts LGPL-2.1-or-later); source at [mpv-player/mpv](https://github.com/mpv-player/mpv) and builds at [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake). ffmpeg is downloaded from [GyanD/codexffmpeg](https://github.com/GyanD/codexffmpeg) under its own license.

<p align="center"><sub>Made with Rust, egui and mpv — wallpapers behind your icons, where they belong.</sub></p>
