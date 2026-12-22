//! Visual theme: palette, fonts and egui styling.
#![allow(dead_code)]

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, RwLock};

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

use crate::config::ThemePreset;

/// A complete set of surface/text colors. The accent is kept separate so it
/// can follow the wallpaper or a user-picked color.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub nav: Color32,
    pub title: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub danger: Color32,
    pub light: bool,
}

impl Palette {
    pub const DARK: Self = Self {
        bg: Color32::from_rgb(10, 11, 15),
        nav: Color32::from_rgb(6, 7, 10),
        title: Color32::from_rgb(8, 9, 13),
        panel: Color32::from_rgb(15, 17, 23),
        card: Color32::from_rgb(22, 25, 34),
        card_hover: Color32::from_rgb(30, 34, 46),
        border: Color32::from_rgb(38, 43, 56),
        text: Color32::from_rgb(231, 235, 244),
        muted: Color32::from_rgb(148, 156, 174),
        danger: Color32::from_rgb(235, 94, 94),
        light: false,
    };

    pub const MIDNIGHT: Self = Self {
        bg: Color32::from_rgb(6, 9, 20),
        nav: Color32::from_rgb(3, 5, 12),
        title: Color32::from_rgb(4, 6, 14),
        panel: Color32::from_rgb(10, 14, 28),
        card: Color32::from_rgb(16, 22, 40),
        card_hover: Color32::from_rgb(23, 31, 54),
        border: Color32::from_rgb(34, 45, 74),
        text: Color32::from_rgb(226, 233, 248),
        muted: Color32::from_rgb(137, 150, 178),
        danger: Color32::from_rgb(240, 100, 110),
        light: false,
    };

    pub const LIGHT: Self = Self {
        bg: Color32::from_rgb(244, 246, 250),
        nav: Color32::from_rgb(232, 235, 243),
        title: Color32::from_rgb(238, 241, 247),
        panel: Color32::from_rgb(252, 253, 255),
        card: Color32::from_rgb(255, 255, 255),
        card_hover: Color32::from_rgb(238, 242, 249),
        border: Color32::from_rgb(210, 216, 228),
        text: Color32::from_rgb(28, 32, 42),
        muted: Color32::from_rgb(100, 108, 124),
        danger: Color32::from_rgb(200, 55, 65),
        light: true,
    };

    /// Derives a coherent palette from a custom background color.
    pub fn custom(bg: Color32) -> Self {
        let light = luminance(bg) > 0.55;
        let (panel_amount, card_amount, hover_amount, border_amount) = if light {
            (-0.04, 0.05, 0.09, -0.16)
        } else {
            (0.04, 0.08, 0.14, 0.18)
        };
        Self {
            bg,
            nav: shade(bg, if light { -0.07 } else { -0.4 }),
            title: shade(bg, if light { -0.04 } else { -0.28 }),
            panel: shade(bg, panel_amount),
            card: shade(bg, card_amount),
            card_hover: shade(bg, hover_amount),
            border: shade(bg, border_amount),
            text: if light {
                Color32::from_rgb(26, 30, 40)
            } else {
                Color32::from_rgb(231, 235, 244)
            },
            muted: if light {
                Color32::from_rgb(96, 104, 120)
            } else {
                Color32::from_rgb(148, 156, 174)
            },
            danger: if light {
                Color32::from_rgb(200, 55, 65)
            } else {
                Color32::from_rgb(235, 94, 94)
            },
            light,
        }
    }
}

fn luminance(color: Color32) -> f32 {
    let [r, g, b, _] = color.to_array();
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0
}

fn shade(color: Color32, amount: f32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    let adjust = |c: u8| {
        let c = c as f32;
        if amount >= 0.0 {
            (c + (255.0 - c) * amount).clamp(0.0, 255.0) as u8
        } else {
            (c * (1.0 + amount)).clamp(0.0, 255.0) as u8
        }
    };
    Color32::from_rgb(adjust(r), adjust(g), adjust(b))
}

static PALETTE: RwLock<Palette> = RwLock::new(Palette::DARK);
static MAIN_OPACITY: AtomicU8 = AtomicU8::new(92);
static NAV_OPACITY: AtomicU8 = AtomicU8::new(96);
static TITLE_OPACITY: AtomicU8 = AtomicU8::new(94);

pub fn set_opacities(main: u8, nav: u8, title: u8) {
    MAIN_OPACITY.store(main.clamp(40, 100), Ordering::Relaxed);
    NAV_OPACITY.store(nav.clamp(40, 100), Ordering::Relaxed);
    TITLE_OPACITY.store(title.clamp(40, 100), Ordering::Relaxed);
}

fn percent_alpha(percent: u8) -> u8 {
    ((percent as u16 * 255 + 50) / 100) as u8
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = color.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

pub fn set_preset(preset: ThemePreset, custom_bg: Option<[u8; 3]>) {
    let palette = match preset {
        ThemePreset::Dark => Palette::DARK,
        ThemePreset::Midnight => Palette::MIDNIGHT,
        ThemePreset::Light => Palette::LIGHT,
        ThemePreset::Custom => {
            let [r, g, b] = custom_bg.unwrap_or([18, 20, 28]);
            Palette::custom(Color32::from_rgb(r, g, b))
        }
    };
    *PALETTE.write().unwrap_or_else(|e| e.into_inner()) = palette;
}

pub fn palette() -> Palette {
    *PALETTE.read().unwrap_or_else(|e| e.into_inner())
}

/// Main content background, translucent according to the user's setting.
pub fn bg() -> Color32 {
    with_alpha(
        palette().bg,
        percent_alpha(MAIN_OPACITY.load(Ordering::Relaxed)),
    )
}

/// Sidebar background, with its own opacity.
pub fn nav() -> Color32 {
    with_alpha(
        palette().nav,
        percent_alpha(NAV_OPACITY.load(Ordering::Relaxed)),
    )
}

/// Custom title bar background, with its own opacity.
pub fn titlebar() -> Color32 {
    with_alpha(
        palette().title,
        percent_alpha(TITLE_OPACITY.load(Ordering::Relaxed)),
    )
}

/// Alpha used by content surfaces so lowering the window opacity also lets the
/// desktop show through cards, keeping the translucent window coherent. Capped
/// at a readable minimum so text never floats over a fully transparent card.
fn content_alpha() -> u8 {
    percent_alpha(MAIN_OPACITY.load(Ordering::Relaxed)).max(150)
}

pub fn panel() -> Color32 {
    with_alpha(palette().panel, content_alpha())
}
pub fn card() -> Color32 {
    with_alpha(palette().card, content_alpha())
}
pub fn card_hover() -> Color32 {
    with_alpha(palette().card_hover, content_alpha())
}
pub fn border() -> Color32 {
    palette().border
}
pub fn text() -> Color32 {
    palette().text
}
pub fn muted() -> Color32 {
    palette().muted
}
pub fn danger() -> Color32 {
    palette().danger
}

fn srgb_to_linear(channel: u8) -> f32 {
    let c = channel as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(color: Color32) -> f32 {
    let [r, g, b, _] = color.to_array();
    0.2126 * srgb_to_linear(r)
        + 0.7152 * srgb_to_linear(g)
        + 0.0722 * srgb_to_linear(b)
}

/// Dark or white text, whichever gives the higher WCAG contrast ratio on
/// `color`. Uses perceptual relative luminance instead of a rough average so
/// mid-bright accents (coral, pastel blue, mint) get dark text instead of
/// washed-out white.
pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

pub fn contrast_on(color: Color32) -> Color32 {
    const DARK: Color32 = Color32::from_rgb(14, 16, 22);
    if contrast_ratio(color, DARK) >= contrast_ratio(color, Color32::WHITE) {
        DARK
    } else {
        Color32::WHITE
    }
}

pub const ICON_PLAY: &str = "\u{E768}";
pub const ICON_PAUSE: &str = "\u{E769}";
pub const ICON_NEXT: &str = "\u{E893}";
pub const ICON_PREV: &str = "\u{E892}";
pub const ICON_SETTINGS: &str = "\u{E713}";
pub const ICON_STAR: &str = "\u{E734}";
pub const ICON_STAR_FILLED: &str = "\u{E735}";
pub const ICON_HEART: &str = "\u{E00B}";
pub const ICON_HEART_FILLED: &str = "\u{E00C}";
pub const ICON_PICTURES: &str = "\u{E8B9}";
pub const ICON_GLOBE: &str = "\u{E774}";
pub const ICON_MONITOR: &str = "\u{E7F4}";
pub const ICON_REFRESH: &str = "\u{E72C}";
pub const ICON_ADD: &str = "\u{E710}";
pub const ICON_DELETE: &str = "\u{E74D}";
pub const ICON_FOLDER: &str = "\u{E8B7}";
pub const ICON_SEARCH: &str = "\u{E721}";
pub const ICON_CLOSE: &str = "\u{E711}";
pub const ICON_VOLUME: &str = "\u{E767}";
pub const ICON_MUTE: &str = "\u{E74F}";
pub const ICON_INFO: &str = "\u{E946}";
pub const ICON_DOWNLOAD: &str = "\u{E896}";
pub const ICON_STOP: &str = "\u{E71A}";
pub const ICON_CHEVRON_LEFT: &str = "\u{E76B}";
pub const ICON_CHEVRON_RIGHT: &str = "\u{E76C}";
pub const ICON_OPEN: &str = "\u{E8A7}";
pub const ICON_SPARKLE: &str = "\u{E945}";
pub const ICON_UPDATE: &str = "\u{E895}";
pub const ICON_CHECK: &str = "\u{E73E}";
pub const ICON_CHEVRON_DOWN: &str = "\u{E70D}";
pub const ICON_MINIMIZE: &str = "\u{E921}";
pub const ICON_MAXIMIZE: &str = "\u{E922}";
pub const ICON_RESTORE: &str = "\u{E923}";

pub fn icon(text: &str) -> egui::RichText {
    egui::RichText::new(text).font(FontId::new(15.0, FontFamily::Name("icons".into())))
}

pub fn icon_large(text: &str, size: f32) -> egui::RichText {
    egui::RichText::new(text).font(FontId::new(size, FontFamily::Name("icons".into())))
}

/// Bold display font used for page and section headings.
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Section/page title rich text: real bold weight, theme text color and a
/// little extra presence over the semibold body font.
pub fn heading(label: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(label)
        .font(bold_font(size))
        .color(text())
}

/// Theme used by the app palette. Pinning this (instead of following the OS)
/// keeps the interface on the palette the user picked.
pub fn theme_of(palette: Palette) -> egui::Theme {
    if palette.light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Load the three Windows UI weights once at startup: regular, semibold
    // and bold. The regular Segoe UI looked thin when rendered by egui's
    // grayscale antialiasing, so the body now uses Semibold and headings use
    // Bold for clear hierarchy.
    let mut have_regular = false;
    let mut have_semibold = false;
    let mut have_bold = false;
    for (key, path, flag) in [
        ("segoe", r"C:\Windows\Fonts\segoeui.ttf", 0),
        ("segoe-semibold", r"C:\Windows\Fonts\seguisb.ttf", 1),
        ("segoe-bold", r"C:\Windows\Fonts\segoeuib.ttf", 2),
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                key.to_string(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            match flag {
                0 => have_regular = true,
                1 => have_semibold = true,
                _ => have_bold = true,
            }
        }
    }

    // Capture egui's built-in fallback chain (emoji, symbols, etc.) before
    // replacing the proportional family.
    let fallback_family = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut proportional = Vec::new();
    if have_semibold {
        proportional.push("segoe-semibold".to_string());
    }
    if have_regular {
        proportional.push("segoe".to_string());
    }
    proportional.extend(fallback_family.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);

    let mut bold_family = Vec::new();
    if have_bold {
        bold_family.push("segoe-bold".to_string());
    }
    if have_semibold {
        bold_family.push("segoe-semibold".to_string());
    }
    if have_regular {
        bold_family.push("segoe".to_string());
    }
    bold_family.extend(fallback_family.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_family);

    // Prefer Segoe MDL2 Assets (Win10/11). Recent Windows builds also ship
    // Segoe Fluent Icons, and Segoe UI Symbol is a last resort that still has
    // a usable fallback family instead of rendering empty glyphs.
    let icon_font = [
        r"C:\Windows\Fonts\segmdl2.ttf",
        r"C:\Windows\Fonts\SegoeIcons.ttf",
        r"C:\Windows\Fonts\seguisym.ttf",
    ]
    .into_iter()
    .find_map(|path| std::fs::read(path).ok());
    if let Some(bytes) = icon_font {
        fonts
            .font_data
            .insert("icons".to_string(), Arc::new(egui::FontData::from_owned(bytes)));
        let mut family = vec!["icons".to_string()];
        if have_semibold {
            family.push("segoe-semibold".to_string());
        } else if have_regular {
            family.push("segoe".to_string());
        }
        fonts
            .families
            .insert(FontFamily::Name("icons".into()), family);
    } else if have_semibold || have_regular {
        fonts.families.insert(
            FontFamily::Name("icons".into()),
            vec![if have_semibold {
                "segoe-semibold".to_string()
            } else {
                "segoe".to_string()
            }],
        );
    }

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(
        TextStyle::Heading,
        bold_font(26.0),
    );
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.scroll.bar_width = 8.0;
    // `set_style` only writes the slot of the currently resolved theme. At this
    // point the system theme is not known yet, so write both slots: an OS
    // light/dark switch would otherwise expose egui's default spacing and font
    // sizes (the "other theme" flash).
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
}

pub fn apply(ctx: &egui::Context, accent: Color32) {
    let palette = palette();
    let theme = theme_of(palette);

    // Pin the preference so a system theme switch (or the `ThemeChanged` event
    // winit emits right after creating the window) can never resolve to egui's
    // built-in style of the other theme.
    ctx.set_theme(match theme {
        egui::Theme::Light => egui::ThemePreference::Light,
        egui::Theme::Dark => egui::ThemePreference::Dark,
    });

    let visuals = build_visuals(palette, accent);

    // Fill both style slots. `set_visuals` only writes the slot that is active
    // *right now*, so the other one kept egui's default visuals (white
    // surfaces on the light theme) and the first frame could paint them.
    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Light, visuals.clone());
    ctx.set_visuals(visuals);

    // Keep the native window frame in the app palette instead of following
    // Windows' app theme. Without this, DWM paints a light/white border around
    // the borderless window while it is being revealed.
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(match theme {
        egui::Theme::Light => egui::SystemTheme::Light,
        egui::Theme::Dark => egui::SystemTheme::Dark,
    }));
}

fn build_visuals(palette: Palette, accent: Color32) -> Visuals {
    let mut visuals = if palette.light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = bg();
    visuals.window_fill = palette.panel;
    visuals.extreme_bg_color = if palette.light {
        palette.card
    } else {
        Color32::from_rgb(7, 8, 11)
    };
    visuals.faint_bg_color = palette.card;
    visuals.code_bg_color = palette.card;
    // Do not override every text color globally: doing so also flattened the
    // muted/disabled widget colors and made disabled controls look active.
    visuals.override_text_color = None;
    visuals.hyperlink_color = accent;
    visuals.warn_fg_color = Color32::from_rgb(240, 190, 90);
    visuals.error_fg_color = palette.danger;
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.selection.bg_fill = accent.gamma_multiply(0.38);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent);

    visuals.widgets.noninteractive.bg_fill = palette.card;
    visuals.widgets.noninteractive.weak_bg_fill = palette.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    visuals.widgets.inactive.bg_fill = palette.card;
    visuals.widgets.inactive.weak_bg_fill = palette.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(10);

    visuals.widgets.hovered.bg_fill = palette.card_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent.gamma_multiply(0.75));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(10);

    visuals.widgets.active.bg_fill = palette.card_hover;
    visuals.widgets.active.weak_bg_fill = palette.card_hover;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent);
    // `.strong()` text in egui derives its color from the active widget text
    // color, so keep this on the theme text color (readable on the background)
    // instead of an accent contrast color.
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(10);

    visuals.widgets.open.bg_fill = palette.card_hover;
    visuals.widgets.open.weak_bg_fill = palette.card_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.open.corner_radius = CornerRadius::same(10);

    visuals
}

pub fn accent_from_path(path: &Path) -> Option<(Color32, bool)> {
    let image = image::open(path).ok()?;
    Some(accent_from_dynamic(&image))
}

pub fn accent_from_dynamic(image: &image::DynamicImage) -> (Color32, bool) {
    let rgb = image.to_rgb8();
    let sample = image::imageops::resize(&rgb, 96, 96, image::imageops::FilterType::Nearest);

    let mut best_vibrancy = -1.0f32;
    let mut best = (255u8, 132u8, 64u8);
    let mut total_lum = 0.0f64;

    for pixel in sample.pixels() {
        let r = pixel[0] as f32 / 255.0;
        let g = pixel[1] as f32 / 255.0;
        let b = pixel[2] as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let sat = if max <= 0.0 { 0.0 } else { delta / max };
        let value = max;
        if value > 0.15 && value < 0.97 {
            let vibrancy = sat * value;
            if vibrancy > best_vibrancy {
                best_vibrancy = vibrancy;
                best = (pixel[0], pixel[1], pixel[2]);
            }
        }
        total_lum += 0.299 * pixel[0] as f64 + 0.587 * pixel[1] as f64 + 0.114 * pixel[2] as f64;
    }

    let count = (sample.width() * sample.height()) as f64;
    let is_dark = total_lum / count.max(1.0) < 128.0;

    let (mut r, mut g, mut b) = best;
    if best_vibrancy < 0.06 {
        // Neutral slate for monochrome art.
        if is_dark {
            r = 115;
            g = 140;
            b = 166;
        } else {
            r = 89;
            g = 115;
            b = 140;
        }
    }

    (boost(Color32::from_rgb(r, g, b)), is_dark)
}

/// Raises saturation/lightness a little so the accent pops on dark surfaces.
fn boost(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    let max = r.max(g).max(b) as f32;
    let min = r.min(g).min(b) as f32;
    if max <= 1.0 {
        return color;
    }
    let mid = (max + min) / 2.0;
    let boost = (200.0 - mid) * 0.35;
    Color32::from_rgb(
        (r as f32 + boost).clamp(0.0, 255.0) as u8,
        (g as f32 + boost).clamp(0.0, 255.0) as u8,
        (b as f32 + boost).clamp(0.0, 255.0) as u8,
    )
}

pub const DEFAULT_ACCENT: Color32 = Color32::from_rgb(122, 162, 247);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_extracts_a_strong_color() {
        let mut img = image::RgbImage::new(32, 32);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = if x < 16 {
                image::Rgb([220, 40, 40])
            } else {
                image::Rgb([10, 10, 10])
            };
            let _ = y;
        }
        let (color, _) = accent_from_dynamic(&image::DynamicImage::ImageRgb8(img));
        assert!(color.r() > color.g());
    }

    #[test]
    fn contrast_picks_dark_text_on_bright_accents() {
        // Mid-bright coral and pastel blue need dark text for readability.
        assert_eq!(
            contrast_on(Color32::from_rgb(238, 96, 100)),
            Color32::from_rgb(14, 16, 22)
        );
        assert_eq!(
            contrast_on(Color32::from_rgb(122, 162, 247)),
            Color32::from_rgb(14, 16, 22)
        );
        // Deep colors keep white text.
        assert_eq!(contrast_on(Color32::from_rgb(24, 36, 84)), Color32::WHITE);
        assert_eq!(contrast_on(Color32::from_rgb(10, 11, 15)), Color32::WHITE);
    }

    #[test]
    fn custom_palettes_pick_contrasting_text() {
        let dark = Palette::custom(Color32::from_rgb(18, 20, 28));
        assert!(!dark.light);
        assert!(dark.text.r() > 200);

        let light = Palette::custom(Color32::from_rgb(240, 242, 248));
        assert!(light.light);
        assert!(light.text.r() < 80);
    }

    #[test]
    fn apply_writes_the_palette_to_both_theme_slots() {
        // egui resolves `ThemePreference::System` to the OS theme on the first
        // pass. If only one slot is written, the other one keeps egui's default
        // visuals (white on the light theme) and the window flashes "another
        // theme" while it is being revealed.
        let ctx = egui::Context::default();
        set_preset(ThemePreset::Dark, None);
        apply(&ctx, DEFAULT_ACCENT);

        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let visuals = ctx.style_of(theme).visuals.clone();
            assert_eq!(visuals.panel_fill, bg());
            assert_eq!(visuals.window_fill, palette().panel);
        }
    }
}
