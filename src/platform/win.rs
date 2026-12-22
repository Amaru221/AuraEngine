//! Windows-specific helpers: monitors, power, fullscreen detection, registry.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use anyhow::{Context, Result};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_SUCCESS, HWND, LPARAM, LRESULT, POINT,
    RECT, TRUE, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CLOAKED,
    DWMWA_COLOR_NONE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, DISPLAY_DEVICEW,
    HDC, HMONITOR, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, MDT_EFFECTIVE_DPI,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::{
    ITaskbarList, SHQueryUserNotificationState, SetCurrentProcessExplicitAppUserModelID,
    TaskbarList, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, EnumWindows, GetClassLongPtrW, GetClassNameW, GetClientRect,
    GetCursorPos, GetSystemMetrics, GetWindowLongPtrW, GetWindowLongW,
    GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsZoomed,
    FlashWindowEx, IsWindowVisible, PostMessageW, SendMessageTimeoutW, SendMessageW, SetClassLongPtrW,
    SetWindowLongPtrW, SetWindowPlacement, SetWindowPos, ShowWindow, FLASHWINFO, FLASHW_ALL,
    WINDOWPLACEMENT,
    GCLP_HBRBACKGROUND, GCLP_WNDPROC, GWLP_WNDPROC, GWL_EXSTYLE, HWND_BROADCAST, HWND_TOP,
    SIZE_MAXIMIZED, SIZE_MINIMIZED, SIZE_RESTORED, SMTO_ABORTIFHUNG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SW_SHOWNORMAL, WM_NCACTIVATE, WM_NCPAINT, WM_QUERYENDSESSION, WM_ENDSESSION,
    WM_SETTINGCHANGE, WM_SIZE, WS_EX_TOOLWINDOW, EDD_GET_DEVICE_INTERFACE_NAME,
};

use crate::util;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct RectI {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RectI {
    pub fn from_rect(r: RECT) -> Self {
        Self {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }

    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn area(&self) -> i64 {
        self.width() as i64 * self.height() as i64
    }

    pub fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    pub fn intersects(&self, other: &RectI) -> i64 {
        let left = self.left.max(other.left);
        let top = self.top.max(other.top);
        let right = self.right.min(other.right);
        let bottom = self.bottom.min(other.bottom);
        let w = (right - left).max(0) as i64;
        let h = (bottom - top).max(0) as i64;
        w * h
    }
}

/// Parses the Windows display number from a monitor device name
/// (`\\.\DISPLAY2` -> `2`).
pub fn display_number(key: &str) -> Option<u32> {
    let upper = key.to_ascii_uppercase();
    let (_, digits) = upper.rsplit_once("DISPLAY")?;
    digits.parse().ok()
}

/// Normalizes a PnP monitor interface path so it can be compared across APIs.
///
/// `EnumDisplayDevicesW(..., EDD_GET_DEVICE_INTERFACE_NAME)` and
/// `IDesktopWallpaper` both report paths such as
/// `\\?\DISPLAY#GSM5C8A#5&d89a054&1&UID4353#{e6f07b5f-...}`. The trailing
/// interface GUID is the same for every monitor, so the part before it (in
/// upper case) identifies the physical panel.
pub fn normalize_monitor_identity(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let head = raw.split("#{").next().unwrap_or(raw).trim_end_matches('#');
    if head.is_empty() {
        None
    } else {
        Some(head.to_ascii_uppercase())
    }
}

/// Stable identity of the panel behind an adapter device name
/// (`\\.\DISPLAY6`). Empty when Windows cannot resolve the monitor device.
fn monitor_identity(device: &[u16]) -> String {
    let mut info = DISPLAY_DEVICEW::default();
    info.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
    let ok = unsafe {
        EnumDisplayDevicesW(
            PCWSTR(device.as_ptr()),
            0,
            &mut info,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    }
    .as_bool();
    if !ok {
        return String::new();
    }
    normalize_monitor_identity(&util::from_wide_buf(&info.DeviceID)).unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    /// Device name, e.g. `\\.\DISPLAY1`. Windows renumbers it after a driver
    /// update or a port change, so it must not be used as a stable identity.
    pub key: String,
    /// Stable PnP identity of the panel (see [`normalize_monitor_identity`]).
    /// Empty when it cannot be resolved.
    pub id: String,
    /// 1-based position in the deterministic [`monitors`] order. The UI shows
    /// this value (`Pantalla 1`, badges `1`, `2`…), so the numbering is always
    /// `1..=N` and never the volatile `\\.\DISPLAYn` suffix.
    pub ordinal: u32,
    /// Friendly adapter/monitor name when available.
    pub name: String,
    pub rect: RectI,
    pub work: RectI,
    pub primary: bool,
    pub dpi: u32,
}

impl MonitorInfo {
    pub fn resolution(&self) -> String {
        format!("{}x{}", self.rect.width(), self.rect.height())
    }

    /// Windows display number (1 for `\\.\DISPLAY1`), the raw device suffix.
    ///
    /// Kept for diagnostics and legacy configuration parsing. The UI numbers
    /// screens with [`MonitorInfo::ordinal`] instead, because the suffix can
    /// grow (or be reused by another panel) after a driver update.
    pub fn number(&self) -> Option<u32> {
        display_number(&self.key)
    }

    pub fn label(&self) -> String {
        if self.name.is_empty() {
            self.key.clone()
        } else {
            self.name.clone()
        }
    }
}

static PRIMARY_INSTANCE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// True when this process created the single-instance mutex. A second launch
/// can skip the pipe probe entirely and forward its command immediately.
pub fn is_primary_instance() -> bool {
    PRIMARY_INSTANCE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn init_process() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("Aura.Engine"));

        // Named mutex that lets the installer detect a running instance
        // before upgrading or uninstalling. The handle is intentionally kept
        // for the whole process lifetime.
        let created = windows::Win32::System::Threading::CreateMutexW(
            None,
            false,
            w!("AuraEngine.SingleInstance"),
        )
        .is_ok();
        let already_running = GetLastError() == ERROR_ALREADY_EXISTS;
        PRIMARY_INSTANCE.store(
            created && !already_running,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

pub fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("aura.exe"))
}

// ---------------------------------------------------------------------------
// Monitors
// ---------------------------------------------------------------------------

struct MonitorEnumCtx {
    monitors: Vec<MonitorInfo>,
}

unsafe extern "system" fn monitor_enum_proc(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let ctx = unsafe { &mut *(data.0 as *mut MonitorEnumCtx) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(monitor, &mut info as *mut _ as *mut _) }.as_bool() {
        let key = util::from_wide_buf(&info.szDevice);
        let mut device = DISPLAY_DEVICEW::default();
        device.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        let friendly = if unsafe {
            EnumDisplayDevicesW(
                PCWSTR(info.szDevice.as_ptr()),
                0,
                &mut device,
                Default::default(),
            )
        }
        .as_bool()
        {
            util::from_wide_buf(&device.DeviceString)
        } else {
            String::new()
        };

        let mut dpi_x = 96u32;
        let mut dpi_y = 96u32;
        let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };

        ctx.monitors.push(MonitorInfo {
            id: monitor_identity(&info.szDevice),
            ordinal: 0,
            key,
            name: friendly,
            rect: RectI::from_rect(info.monitorInfo.rcMonitor),
            work: RectI::from_rect(info.monitorInfo.rcWork),
            primary: info.monitorInfo.dwFlags & 1 != 0,
            dpi: dpi_x.max(96),
        });
    }
    TRUE
}

pub fn monitors() -> Vec<MonitorInfo> {
    let mut ctx = MonitorEnumCtx {
        monitors: Vec::new(),
    };
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }

    // A driver update can leave duplicated entries for the same panel for a
    // few enumerations. Keep the first one so the UI never draws two numbers
    // over the same screen or creates two hosts.
    let mut keys = HashSet::new();
    let mut panels = HashSet::new();
    ctx.monitors.retain(|monitor| {
        if !keys.insert(monitor.key.clone()) {
            return false;
        }
        monitor.id.is_empty() || panels.insert((monitor.id.clone(), monitor.rect))
    });

    // Deterministic order: primary first, then left to right, top to bottom.
    ctx.monitors
        .sort_by_key(|monitor| (!monitor.primary, monitor.rect.left, monitor.rect.top));
    // Contiguous UI numbering (1..=N). Internal keys/identities are unchanged.
    for (index, monitor) in ctx.monitors.iter_mut().enumerate() {
        monitor.ordinal = index as u32 + 1;
    }
    ctx.monitors
}

pub fn virtual_screen() -> RectI {
    unsafe {
        RectI {
            left: GetSystemMetrics(SM_XVIRTUALSCREEN),
            top: GetSystemMetrics(SM_YVIRTUALSCREEN),
            right: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

pub fn cursor_position() -> (i32, i32) {
    let mut point = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut point);
    }
    (point.x, point.y)
}

pub fn monitor_at_point(x: i32, y: i32) -> Option<MonitorInfo> {
    let _ = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let all = monitors();
    for m in all {
        if m.rect.left <= x && x <= m.rect.right && m.rect.top <= y && y <= m.rect.bottom {
            return Some(m);
        }
    }
    None
}

pub fn monitor_for_cursor() -> Option<MonitorInfo> {
    let (x, y) = cursor_position();
    monitor_at_point(x, y)
}

// ---------------------------------------------------------------------------
// Power / fullscreen / occlusion
// ---------------------------------------------------------------------------

pub fn on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut status) }.is_err() {
        return false;
    }
    let has_battery = status.BatteryFlag != 128;
    has_battery && status.ACLineStatus == 0
}

#[allow(dead_code)]
pub fn is_fullscreen_app() -> bool {
    let monitors = monitors();
    is_fullscreen_app_on(&monitors)
}

/// Same as [`is_fullscreen_app`], reusing an existing monitor snapshot.
pub fn is_fullscreen_app_on(monitors: &[MonitorInfo]) -> bool {
    !fullscreen_monitors(monitors).is_empty()
}

/// Fraction of a monitor that must be covered by a window for it to count as
/// fullscreen on that monitor. Borderless windows are often a few pixels larger
/// than the monitor and maximized windows exceed the work area by the frame
/// size, so an exact match is too strict; a normal window on a monitor with a
/// taskbar stays below this threshold.
const FULLSCREEN_COVERAGE: f64 = 0.995;

/// Fraction of a monitor that must be covered by a window to count as
/// "desktop covered" (the occlusion pause).
const OCCLUSION_COVERAGE: f64 = 0.90;

fn covers_monitor(window: &RectI, monitor: &RectI) -> bool {
    !monitor.is_empty()
        && window.intersects(monitor) as f64 >= (monitor.area() as f64) * FULLSCREEN_COVERAGE
}

fn covers_most_of_monitor(window: &RectI, monitor: &RectI) -> bool {
    !monitor.is_empty()
        && window.intersects(monitor) as f64 >= (monitor.area() as f64) * OCCLUSION_COVERAGE
}

/// Fullscreen and occlusion state of the desktop, computed from a single
/// `EnumWindows` pass (both checks enumerate the same windows).
#[derive(Clone, Debug, Default)]
pub struct DesktopWindowState {
    /// Monitors (`\\.\DISPLAYn` keys) covered by an application running in
    /// fullscreen.
    pub fullscreen_monitors: Vec<String>,
    /// Monitors covered by a large normal window. Pausing is scoped to those
    /// monitors: a window on one screen must not stop the wallpaper on another.
    pub occluded_monitors: Vec<String>,
}

/// Keys of the monitors covered by a fullscreen window, out of the window
/// rectangles captured by [`desktop_window_state`].
fn monitors_covered_by(windows: &[RectI], monitors: &[MonitorInfo]) -> Vec<String> {
    let mut found: Vec<String> = monitors
        .iter()
        .filter(|monitor| {
            windows
                .iter()
                .any(|window| covers_monitor(window, &monitor.rect))
        })
        .map(|monitor| monitor.key.clone())
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Keys of the monitors mostly covered by a normal window, excluding the
/// monitors already paused by a fullscreen app. Windows behind a fullscreen app
/// must not pause the other screens.
fn monitors_occluded_by(
    windows: &[RectI],
    monitors: &[MonitorInfo],
    fullscreen: &[String],
) -> Vec<String> {
    let mut found: Vec<String> = monitors
        .iter()
        .filter(|monitor| !fullscreen.iter().any(|key| key == &monitor.key))
        .filter(|monitor| {
            windows
                .iter()
                .any(|window| covers_most_of_monitor(window, &monitor.rect))
        })
        .map(|monitor| monitor.key.clone())
        .collect();
    found.sort();
    found.dedup();
    found
}

struct WindowEnumCtx {
    windows: Vec<RectI>,
    own_pid: u32,
}

unsafe extern "system" fn window_enum_proc(hwnd: HWND, data: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(data.0 as *mut WindowEnumCtx) };
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return TRUE;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == ctx.own_pid || is_shell_window(hwnd) {
            return TRUE;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return TRUE;
        }
        // Windows on another virtual desktop (or suspended UWP apps) are
        // cloaked: they are not on screen and must not pause anything.
        if is_cloaked(hwnd) {
            return TRUE;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return TRUE;
        }
        let rect = RectI::from_rect(rect);
        if !rect.is_empty() {
            ctx.windows.push(rect);
        }
    }
    TRUE
}

/// Fullscreen and occlusion state for the given monitors.
///
/// All top-level windows are checked in a single enumeration, so two games on
/// two screens pause both screens and a game on one screen leaves the other
/// animated wallpaper playing. `check_occlusion` skips the (more expensive)
/// occlusion classification when the setting is disabled.
pub fn desktop_window_state(monitors: &[MonitorInfo], check_occlusion: bool) -> DesktopWindowState {
    if monitors.is_empty() {
        return DesktopWindowState::default();
    }
    let mut ctx = WindowEnumCtx {
        windows: Vec::new(),
        own_pid: std::process::id(),
    };
    unsafe {
        let _ = EnumWindows(Some(window_enum_proc), LPARAM(&mut ctx as *mut _ as isize));
    }

    let mut state = DesktopWindowState {
        fullscreen_monitors: monitors_covered_by(&ctx.windows, monitors),
        occluded_monitors: Vec::new(),
    };

    // Exclusive fullscreen games can hide their top-level window while the
    // shell still reports a D3D fullscreen app. Without a window we cannot tell
    // which screen is busy, so fall back to pausing every screen (the previous
    // global behaviour) instead of losing the performance pause entirely.
    if state.fullscreen_monitors.is_empty() && shell_reports_fullscreen() {
        state.fullscreen_monitors = monitors.iter().map(|m| m.key.clone()).collect();
        state.fullscreen_monitors.sort();
        state.fullscreen_monitors.dedup();
    }

    if check_occlusion {
        state.occluded_monitors =
            monitors_occluded_by(&ctx.windows, monitors, &state.fullscreen_monitors);
    }
    state
}

/// Monitors covered by a fullscreen application.
pub fn fullscreen_monitors(monitors: &[MonitorInfo]) -> Vec<String> {
    desktop_window_state(monitors, false).fullscreen_monitors
}

fn shell_reports_fullscreen() -> bool {
    let state = unsafe { SHQueryUserNotificationState() }.unwrap_or(QUNS_NOT_PRESENT);
    state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_BUSY
}

fn is_shell_window(hwnd: HWND) -> bool {
    let class = window_class(hwnd);
    matches!(
        class.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "MultitaskingViewFrame"
            | "ForegroundStaging"
            | "XamlExplorerHostIslandWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "NotifyIconOverflowWindow"
    )
}

fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        String::new()
    } else {
        util::from_wide_buf(&buf[..len as usize])
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            std::mem::size_of::<u32>() as u32,
        );
    }
    cloaked != 0
}

// ---------------------------------------------------------------------------
// Personalization / registry
// ---------------------------------------------------------------------------

#[allow(dead_code)]
pub fn apps_use_light_theme() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .map(|v| v != 0)
        .unwrap_or(false)
}

/// Rewrites the legacy DWM accent registry values. Windows may partially ignore
/// these on recent builds, so this is opt-in and best-effort.
pub fn apply_windows_accent(r: u8, g: u8, b: u8) -> Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let abgr = 0xFF00_0000u32 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
    let colorization = 0xC400_0000u32 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (dwm, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\DWM")
        .context("open DWM key")?;
    let _ = dwm.set_value("AccentColor", &abgr);
    let _ = dwm.set_value("ColorizationColor", &colorization);
    let _ = dwm.set_value("ColorizationAfterglow", &colorization);

    if let Ok((explorer_accent, _)) =
        hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
    {
        let _ = explorer_accent.set_value("AccentColorMenu", &abgr);
    }

    unsafe {
        let param = util::to_wide("ImmersiveColorSet");
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            windows::Win32::Foundation::WPARAM(0),
            LPARAM(param.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
    Ok(())
}

const AUTOSTART_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_VALUE: &str = "AuraEngine";

pub fn set_autostart(enabled: bool) -> Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu.create_subkey(AUTOSTART_KEY)?;
    if enabled {
        let exe = exe_path();
        let value = format!("\"{}\" --autostart", exe.display());
        run.set_value(AUTOSTART_VALUE, &value)?;
    } else {
        let _ = run.delete_value(AUTOSTART_VALUE);
    }
    Ok(())
}

pub fn autostart_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(AUTOSTART_KEY)
        .and_then(|k| k.get_value::<String, _>(AUTOSTART_VALUE))
        .is_ok()
}

/// State of the window while it is parked in the notification area, so "Open"
/// from the tray brings it back exactly where the user left it instead of
/// resetting it to the default size.
static PARKED_WINDOW_PLACEMENT: std::sync::Mutex<Option<WINDOWPLACEMENT>> =
    std::sync::Mutex::new(None);

/// Whether the taskbar tab was explicitly removed, so it is only added back
/// when needed.
static TASKBAR_TAB_REMOVED: AtomicBool = AtomicBool::new(false);

/// Adds or removes the taskbar button through `ITaskbarList`.
///
/// Toggling `WS_EX_TOOLWINDOW` is not enough on every Windows build: the
/// taskbar keeps showing the button of a window that changed its extended style
/// at runtime. `DeleteTab`/`AddTab` is the documented way to refresh it.
fn set_taskbar_tab(hwnd: HWND, hide: bool) {
    if hide == TASKBAR_TAB_REMOVED.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        let taskbar: windows::core::Result<ITaskbarList> =
            CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER);
        let taskbar = match taskbar {
            Ok(taskbar) => taskbar,
            Err(err) => {
                log::warn!("ITaskbarList unavailable: {err}");
                return;
            }
        };
        if taskbar.HrInit().is_err() {
            return;
        }
        let result = if hide {
            taskbar.DeleteTab(hwnd)
        } else {
            taskbar.AddTab(hwnd)
        };
        match result {
            Ok(()) => {
                log::info!(
                    "taskbar tab {} for {hwnd:?}",
                    if hide { "removed" } else { "added" }
                );
                TASKBAR_TAB_REMOVED.store(hide, Ordering::SeqCst);
            }
            Err(err) => log::warn!("could not update the taskbar tab: {err}"),
        }
    }
}

/// Whether a saved normal rect is actually reachable on one of the connected
/// monitors. Rejects the off-screen parking position (`-32000`) so a window
/// started hidden does not save that spot and reopen invisible from the tray.
fn rect_has_visible_area(rect: RectI, monitors: &[RectI]) -> bool {
    rect.width() >= 200
        && rect.height() >= 150
        && rect.left > -30000
        && rect.top > -30000
        && monitors.iter().any(|monitor| rect.intersects(monitor) > 0)
}

/// Moves the main window off-screen while keeping it "visible" for winit.
///
/// Hiding it with `ShowWindow(SW_HIDE)` stops eframe from running its update
/// loop on Windows, which would freeze the engine and the quick switcher.
pub fn park_window(hwnd: HWND, hidden: bool) {
    log::info!("park_window hidden={hidden} hwnd={hwnd:?}");
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if hidden {
            // Remember the normal placement (position, size, maximized state)
            // so restoring from the tray does not lose the user's layout.
            let mut placement = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            let monitor_rects: Vec<RectI> = monitors().iter().map(|m| m.rect).collect();
            let valid = GetWindowPlacement(hwnd, &mut placement).is_ok()
                && rect_has_visible_area(
                    RectI::from_rect(placement.rcNormalPosition),
                    &monitor_rects,
                );
            if valid {
                if let Ok(mut slot) = PARKED_WINDOW_PLACEMENT.lock() {
                    *slot = Some(placement);
                }
            }

            let _ = SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ex_style | WS_EX_TOOLWINDOW.0 as isize,
            );
            set_taskbar_tab(hwnd, true);
            let _ = SetWindowPos(
                hwnd,
                None,
                -32000,
                -32000,
                900,
                640,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        } else {
            let _ = SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ex_style & !(WS_EX_TOOLWINDOW.0 as isize),
            );
            set_taskbar_tab(hwnd, false);
            let saved = PARKED_WINDOW_PLACEMENT
                .lock()
                .ok()
                .and_then(|mut slot| slot.take());
            if let Some(placement) = saved {
                // SetWindowPlacement restores the normal rect (even when the
                // window was minimized when it was parked) and the show state.
                let _ = SetWindowPlacement(hwnd, &placement);
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
            } else {
                let monitor = monitors()
                    .into_iter()
                    .find(|m| m.primary)
                    .map(|m| m.work)
                    .unwrap_or_else(virtual_screen);
                let width = 1240.min((monitor.width() - 60).max(900));
                let height = 800.min((monitor.height() - 60).max(560));
                let x = monitor.left + (monitor.width() - width) / 2;
                let y = monitor.top + (monitor.height() - height) / 2;
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    x,
                    y,
                    width,
                    height,
                    SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );
                let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
            }
            // Do not call SetForegroundWindow here: it can block the UI thread
            // when another application (e.g. an exclusive fullscreen game) is
            // not pumping messages. Flashing is non-blocking and enough.
            let flash = FLASHWINFO {
                cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                hwnd,
                dwFlags: FLASHW_ALL,
                uCount: 3,
                dwTimeout: 0,
            };
            let _ = FlashWindowEx(&flash);
        }
    }
}

pub fn open_logs_folder() {
    util::open_path(&util::logs_dir());
}

/// Set when Windows asks the session to end. A close request that arrives after
/// `WM_QUERYENDSESSION` must really exit instead of parking the window in the
/// notification area.
static SYSTEM_SHUTDOWN: AtomicBool = AtomicBool::new(false);

/// HWND of the main window, published so background threads (the tray event
/// forwarder) can wake the UI loop.
static MAIN_WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Posts a real `WM_SIZE` with the current client size.
///
/// A parked window is invisible to the user but still gets repaint requests;
/// historically those were enough, but Windows can stop delivering `WM_PAINT`
/// to a window parked far off-screen, which leaves tray/IPC actions queued
/// forever. `WM_SIZE` makes winit emit `Resized`, and eframe repaints
/// immediately, no matter where the window is.
/// Brings the window with `title` to the foreground and gives it keyboard
/// focus, attaching to the current foreground thread so Windows allows the
/// activation even when Aura was woken from a global hotkey.
pub fn force_foreground_by_title(title: &str) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, FindWindowW, GetForegroundWindow, SetForegroundWindow,
    };
    let wide = util::to_wide(title);
    unsafe {
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), util::pcwstr(&wide)) else {
            return;
        };
        if hwnd.0.is_null() {
            return;
        }
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = BringWindowToTop(hwnd);
        let foreground = GetForegroundWindow();
        let foreground_thread = GetWindowThreadProcessId(foreground, None);
        let current_thread = GetCurrentThreadId();
        let attached = foreground_thread != 0
            && foreground_thread != current_thread
            && AttachThreadInput(current_thread, foreground_thread, true).as_bool();
        let _ = SetForegroundWindow(hwnd);
        if attached {
            let _ = AttachThreadInput(current_thread, foreground_thread, false);
        }
    }
}

pub fn wake_main_window() {
    let raw = MAIN_WINDOW.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = HWND(raw as *mut _);
    unsafe {
        let mut rect = RECT::default();
        let (width, height) = if GetClientRect(hwnd, &mut rect).is_ok() {
            (
                (rect.right - rect.left).max(1) as u32,
                (rect.bottom - rect.top).max(1) as u32,
            )
        } else {
            (1240, 800)
        };
        // Keep winit's cached size state truthful: posting SIZE_RESTORED to a
        // maximized window would make it believe it is not maximized.
        let size_state = if IsIconic(hwnd).as_bool() {
            SIZE_MINIMIZED
        } else if IsZoomed(hwnd).as_bool() {
            SIZE_MAXIMIZED
        } else {
            SIZE_RESTORED
        };
        let (width, height) = if width <= 1 || height <= 1 {
            (1240, 800)
        } else {
            (width, height)
        };
        let lparam = (((height & 0xFFFF) << 16) | (width & 0xFFFF)) as isize;
        let _ = PostMessageW(
            Some(hwnd),
            WM_SIZE,
            WPARAM(size_state as usize),
            LPARAM(lparam),
        );
    }
}

/// Whether the OS is shutting down or logging the user off.
pub fn system_shutdown_requested() -> bool {
    SYSTEM_SHUTDOWN.load(Ordering::SeqCst)
}

/// Original winit window procedure, kept so every non-intercepted message can
/// still reach eframe/winit.
static ORIGINAL_WINDOW_PROC: AtomicIsize = AtomicIsize::new(0);

/// HWND whose window procedure has already been subclassed.
static SUBCLASSED_WINDOW: AtomicIsize = AtomicIsize::new(0);

/// First `WM_NCACTIVATE` after the subclass was installed. That one is injected
/// by [`install_borderless_proc`] (while the window is still hidden) and must
/// reach winit; every later one is answered here.
static NC_ACTIVATE_PRIMED: AtomicBool = AtomicBool::new(false);

type WndProcFn = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

/// Suppresses the standard non-client painting of the borderless main window.
///
/// winit keeps `WS_CAPTION`/`WS_THICKFRAME` on undecorated top-level windows
/// (needed for Aero Snap and `BeginResize`) and makes the non-client area zero
/// sized from `WM_NCCALCSIZE`, but it still forwards `WM_NCACTIVATE` and
/// `WM_NCPAINT` to `DefWindowProc`. On activation (Alt+Tab, restore from
/// minimized) `DefWindowProc` paints the default non-client frame and caption
/// buttons over the UI for one or more frames, which is the white "other
/// theme" border flash. Aura draws its own title bar and border, so the
/// default paint is answered here and never reaches `DefWindowProc`.
///
/// The first `WM_NCACTIVATE` is the exception: winit records the window as
/// active from it (`WindowState::set_active`), and `Window::has_focus()` is
/// `is_active && is_focused`. egui-winit only starts a title-bar drag when
/// `has_focus()` is true, so swallowing every activation message made the
/// window impossible to drag after v1.1.1. The priming message sent from
/// [`install_borderless_proc`] runs while the window is still hidden, so the
/// default frame paint cannot be seen, and winit keeps reporting focus
/// correctly through `WM_SETFOCUS`/`WM_KILLFOCUS`, which are always chained.
unsafe extern "system" fn aura_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        // "The non-client area is up to date": prevents the OS frame repaint.
        WM_NCACTIVATE => {
            if NC_ACTIVATE_PRIMED.swap(true, Ordering::SeqCst) {
                return LRESULT(1);
            }
        }
        WM_NCPAINT => return LRESULT(0),
        // Windows is ending the session: never keep Aura alive in the tray.
        WM_QUERYENDSESSION | WM_ENDSESSION => {
            SYSTEM_SHUTDOWN.store(true, Ordering::SeqCst);
        }
        _ => {}
    }

    let original = ORIGINAL_WINDOW_PROC.load(Ordering::Relaxed);
    if original != 0 {
        let proc: WndProcFn = unsafe { std::mem::transmute(original) };
        return unsafe { CallWindowProcW(Some(proc), hwnd, msg, wparam, lparam) };
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Installs [`aura_window_proc`] on the main window. Safe to call repeatedly:
/// only the first call per HWND does the subclassing.
fn install_borderless_proc(hwnd: HWND) {
    let value = hwnd.0 as isize;
    if SUBCLASSED_WINDOW.swap(value, Ordering::SeqCst) == value {
        return;
    }

    unsafe {
        SetLastError(ERROR_SUCCESS);
        let previous = SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            aura_window_proc as *const () as isize,
        );
        if GetLastError() != ERROR_SUCCESS {
            log::warn!(
                "could not subclass the main window procedure: {:?}",
                GetLastError()
            );
            SUBCLASSED_WINDOW.store(0, Ordering::SeqCst);
        } else {
            // A window can use its class procedure without having a per-window
            // one; in that case chain to the class procedure.
            let chain = if previous != 0 {
                previous
            } else {
                GetClassLongPtrW(hwnd, GCLP_WNDPROC) as isize
            };
            ORIGINAL_WINDOW_PROC.store(chain, Ordering::SeqCst);
            log::info!("borderless window procedure installed for {hwnd:?}");

            // Let winit record the window as active. This happens on the first
            // update, before the window is revealed, so the default non-client
            // paint triggered by DefWindowProc is never visible. From now on
            // `aura_window_proc` answers every activation message itself.
            let _ = SendMessageW(
                hwnd,
                WM_NCACTIVATE,
                Some(WPARAM(TRUE.0 as usize)),
                Some(LPARAM(0)),
            );
            log::info!("primed window active state for {hwnd:?}");
        }
    }
}

/// Removes the default window-class background brush, forces DWM's dark
/// non-client rendering, drops the 1 px system border and stops Windows from
/// painting the standard frame on activation.
///
/// A freshly created borderless/transparent window can otherwise let Windows
/// paint its white default client background before the first OpenGL frame is
/// presented, which shows up as a white flash while Aura starts. Windows 11 also
/// draws a thin frame around resizable windows using the system theme color; on
/// a light theme that frame is white and stays visible for a few frames while
/// the window is revealed. Aura paints its own border in `ui::window_border`,
/// so DWM's is removed.
pub fn prepare_window(hwnd: HWND) {
    MAIN_WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);
    install_borderless_proc(hwnd);

    unsafe {
        let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, 0);

        let dark = BOOL(1);
        let dark_ptr = &dark as *const _ as *const std::ffi::c_void;
        let dark_size = std::mem::size_of::<BOOL>() as u32;
        // Attribute 20 since Windows 10 20H1; older builds only know 19.
        if DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, dark_ptr, dark_size).is_err() {
            let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(19), dark_ptr, dark_size);
        }

        // Windows 11 21H2+: no system-colored frame. Older builds reject the
        // attribute, which is harmless.
        let no_border = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &no_border as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

/// Clips the borderless main window to rounded corners. The region is in
/// window coordinates, so it is refreshed when the window is resized or
/// maximized. Maximized windows stay square.
pub fn apply_rounded_corners(hwnd: HWND, maximized: bool) {
    let mut rect = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut rect);
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return;
    }

    static LAST_SHAPE: std::sync::Mutex<Option<(isize, i32, i32, bool)>> =
        std::sync::Mutex::new(None);
    let key = (hwnd.0 as isize, width, height, maximized);
    let mut last = LAST_SHAPE
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    if *last == Some(key) {
        return;
    }
    *last = Some(key);

    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    unsafe {
        if maximized {
            let _ = SetWindowRgn(hwnd, None, true);
        } else {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, 20, 20);
            if !region.is_invalid() {
                let _ = SetWindowRgn(hwnd, Some(region), true);
            }
        }
    }
}

#[allow(dead_code)]
pub fn reveal_path(path: &Path) {
    util::reveal_in_explorer(path);
}


#[cfg(test)]
mod tests {
    use super::{MonitorInfo, RectI};

    fn monitor(key: &str) -> MonitorInfo {
        MonitorInfo {
            key: key.to_string(),
            id: String::new(),
            ordinal: 0,
            name: String::new(),
            rect: RectI { left: 0, top: 0, right: 1920, bottom: 1080 },
            work: RectI { left: 0, top: 0, right: 1920, bottom: 1080 },
            primary: false,
            dpi: 96,
        }
    }

    #[test]
    fn display_numbers_match_device_names() {
        assert_eq!(monitor(r"\\.\DISPLAY1").number(), Some(1));
        assert_eq!(monitor(r"\\.\DISPLAY2").number(), Some(2));
        assert_eq!(monitor(r"\\.\DISPLAY12").number(), Some(12));
        assert_eq!(monitor("custom").number(), None);
        assert_eq!(super::display_number(r"\\.\display3"), Some(3));
        assert_eq!(super::display_number("*"), None);
    }

    #[test]
    fn monitor_identity_ignores_the_interface_guid_and_case() {
        let path = r"\\?\DISPLAY#GSM5C8A#5&d89a054&1&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert_eq!(
            super::normalize_monitor_identity(path).as_deref(),
            Some(r"\\?\DISPLAY#GSM5C8A#5&D89A054&1&UID4353")
        );
        // The same panel reported with another casing compares equal.
        assert_eq!(
            super::normalize_monitor_identity(
                r"\\?\display#gsm5c8a#5&d89a054&1&uid4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
            ),
            super::normalize_monitor_identity(path)
        );
        assert_eq!(super::normalize_monitor_identity(""), None);
    }

    fn monitor_at(key: &str, left: i32, top: i32) -> MonitorInfo {
        let mut info = monitor(key);
        info.rect = RectI {
            left,
            top,
            right: left + 1920,
            bottom: top + 1080,
        };
        info.work = info.rect;
        info
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectI {
        RectI {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn fullscreen_requires_almost_the_whole_monitor() {
        let screen = rect(0, 0, 1920, 1080);
        // Exact borderless fullscreen.
        assert!(super::covers_monitor(&rect(0, 0, 1920, 1080), &screen));
        // Maximized windows can overshoot the monitor by their frame size.
        assert!(super::covers_monitor(&rect(-8, -8, 1928, 1088), &screen));
        // A normal maximized window on a screen with a taskbar stays below.
        assert!(!super::covers_monitor(&rect(0, 0, 1920, 1040), &screen));
        // A window that only covers part of the screen is not fullscreen.
        assert!(!super::covers_monitor(&rect(0, 0, 960, 1080), &screen));
        // Empty windows/monitors never match.
        assert!(!super::covers_monitor(&rect(0, 0, 0, 0), &screen));
        assert!(!super::covers_monitor(&rect(0, 0, 1920, 1080), &rect(0, 0, 0, 0)));
    }

    #[test]
    fn fullscreen_windows_are_attributed_to_their_own_monitor() {
        let monitors = vec![
            monitor_at(r"\\.\DISPLAY1", 0, 0),
            monitor_at(r"\\.\DISPLAY2", 1920, 0),
        ];

        // Fullscreen on screen 2 only pauses screen 2.
        assert_eq!(
            super::monitors_covered_by(&[rect(1920, 0, 3840, 1080)], &monitors),
            vec![r"\\.\DISPLAY2".to_string()]
        );
        // Fullscreen on screen 1 only pauses screen 1.
        assert_eq!(
            super::monitors_covered_by(&[rect(-8, -8, 1928, 1088)], &monitors),
            vec![r"\\.\DISPLAY1".to_string()]
        );
        // Two fullscreen apps pause both screens.
        assert_eq!(
            super::monitors_covered_by(
                &[rect(0, 0, 1920, 1080), rect(1920, 0, 3840, 1080)],
                &monitors
            ),
            vec![r"\\.\DISPLAY1".to_string(), r"\\.\DISPLAY2".to_string()]
        );
        // A window spanning both screens pauses both.
        assert_eq!(
            super::monitors_covered_by(&[rect(0, 0, 3840, 1080)], &monitors).len(),
            2
        );
        // Small windows pause nothing.
        assert!(super::monitors_covered_by(&[rect(100, 100, 800, 600)], &monitors).is_empty());
        assert!(super::monitors_covered_by(&[], &monitors).is_empty());
    }

    #[test]
    fn windows_behind_a_fullscreen_app_do_not_occlude_other_screens() {
        let monitors = vec![
            monitor_at(r"\\.\DISPLAY1", 0, 0),
            monitor_at(r"\\.\DISPLAY2", 1920, 0),
        ];
        let fullscreen = rect(1920, 0, 3840, 1080);
        // Normal maximized window (work area) sitting behind the game.
        let behind = rect(1920, 0, 3840, 1040);
        let fullscreen_keys = super::monitors_covered_by(&[fullscreen], &monitors);

        // The game pauses screen 2; the window behind it must not pause screen
        // 1 through the occlusion check.
        assert!(super::monitors_occluded_by(
            &[fullscreen, behind],
            &monitors,
            &fullscreen_keys
        )
        .is_empty());

        // A large window on screen 1 only occludes screen 1.
        let covered_one = rect(0, 0, 1920, 1050);
        assert_eq!(
            super::monitors_occluded_by(&[fullscreen, covered_one], &monitors, &fullscreen_keys),
            vec![r"\\.\DISPLAY1".to_string()]
        );

        // Without a fullscreen app the maximized window occludes only its own
        // screen, so the other wallpaper keeps playing.
        assert_eq!(
            super::monitors_occluded_by(&[behind], &monitors, &[]),
            vec![r"\\.\DISPLAY2".to_string()]
        );
    }

    #[test]
    fn parking_position_is_not_saved_as_a_visible_placement() {
        let screens = vec![rect(0, 0, 1920, 1080)];
        assert!(super::rect_has_visible_area(rect(200, 120, 1440, 920), &screens));
        // The off-screen parking spot (or any rect outside every monitor) is
        // rejected so the next "Open from tray" recenters the window.
        assert!(!super::rect_has_visible_area(
            rect(-32000, -32000, -30760, -31200),
            &screens
        ));
        assert!(!super::rect_has_visible_area(rect(4000, 120, 5240, 920), &screens));
        assert!(!super::rect_has_visible_area(rect(200, 120, 200, 920), &screens));
    }
}
