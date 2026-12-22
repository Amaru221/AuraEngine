//! Quick switcher HUD, rendered as a borderless always-on-top viewport.

use std::collections::HashMap;

use eframe::egui;
use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, FontId, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureId, Vec2,
};

use crate::app::{AuraApp, HUD_COLS, HUD_PAGE_SIZE, HUD_ROWS};
use crate::config::{HudStyle, MediaKind};
use crate::platform::win;
use crate::scanner::MediaItem;
use crate::theme;
use crate::ui::library::cover_uv;

type ThumbMap = HashMap<String, (TextureId, f32)>;

const SQRT3: f32 = 1.732_050_8;

/// Screen key for option `index` in the HUD chooser; the extra last option
/// (index == monitors.len()) means every screen (`None`).
fn modal_target(monitors: &[win::MonitorInfo], index: usize) -> Option<String> {
    monitors
        .get(index)
        .map(|monitor| monitor.key.clone())
}

impl AuraApp {
    pub fn hud_viewport(&mut self, ctx: &egui::Context) {
        // Snapshot taken when the HUD was opened; avoids cloning the library
        // and hashing every item on each frame.
        let items = std::mem::take(&mut self.hud_items);
        if items.is_empty() {
            log::warn!("quick switcher: items snapshot is empty, closing");
            self.hud_open = false;
            return;
        }
        let len = items.len();
        let mut index = self.hud_index.min(len - 1);
        let mut page_anim = self.hud_page_anim;
        let mut carousel = self.hud_carousel;

        let style = self.cfg.hud_style;

        // Pre-fetch thumbnails for the visible window.
        let (lo, hi) = if style == HudStyle::Grid {
            let page = index / HUD_PAGE_SIZE;
            (
                page.saturating_sub(1) * HUD_PAGE_SIZE,
                ((page + 2) * HUD_PAGE_SIZE).min(len),
            )
        } else {
            (index.saturating_sub(24), (index + 24).min(len))
        };
        for item in &items[lo..hi] {
            self.request_thumb(item);
        }
        let visible_keys: std::collections::HashSet<&str> = items[lo..hi]
            .iter()
            .map(|item| item.thumb_key.as_str())
            .collect();
        let thumbs: ThumbMap = self
            .thumbs
            .iter()
            .filter(|(key, _)| visible_keys.contains(key.as_str()))
            .map(|(key, entry)| (key.clone(), (entry.texture.id(), entry.aspect)))
            .collect();

        let monitor = win::monitor_for_cursor().or_else(|| self.monitors.first().cloned());
        let (position, size) = match monitor {
            Some(monitor) => {
                let scale = (monitor.dpi as f32 / 96.0).max(0.5);
                (
                    egui::pos2(
                        monitor.rect.left as f32 / scale,
                        monitor.rect.top as f32 / scale,
                    ),
                    egui::vec2(
                        monitor.rect.width() as f32 / scale,
                        monitor.rect.height() as f32 / scale,
                    ),
                )
            }
            None => (egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)),
        };

        let builder = egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_always_on_top()
            .with_active(true)
            .with_transparent(false)
            .with_resizable(false)
            .with_position(position)
            .with_inner_size(size)
            .with_title("Aura Quick Switcher");

        let accent = self.accent;
        let strings = self.strings;
        let filtered_hint = self
            .hud_filtered
            .then_some(strings.hud_filtered_hint);
        let hud_monitors = self.monitors.clone();
        let mut modal_open = self.hud_apply_open;
        let mut modal_index = self.hud_apply_index;
        let mut focus_attempts = self.hud_focus_attempts;
        let mut modal_apply: Option<Option<String>> = None;
        let mut modal_close = false;
        let mut close = false;
        let mut toggle_pause = false;
        let mut favorite = false;

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("aura-quick-switcher"),
            builder,
            |ctx, _class| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        // The HUD is opened from a global hotkey while another
                        // app may still own the foreground. Ask both winit and
                        // Win32 for focus until the overlay actually receives
                        // keyboard events, so no mouse click is needed first.
                        let focused = ctx
                            .input(|input| input.viewport().focused.unwrap_or(false));
                        if focused {
                            focus_attempts = 0;
                        } else if focus_attempts > 0 {
                            focus_attempts = focus_attempts.saturating_sub(1);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                            win::force_foreground_by_title("Aura Quick Switcher");
                        }

                        let screen = ui.max_rect();
                        let painter = ui.painter().clone();
                        let mut modal_opened_this_frame = false;

                        // Dark backdrop with a soft accent ambience.
                        painter.rect_filled(screen, 0, Color32::from_rgb(6, 7, 11));
                        painter.circle_filled(
                            egui::pos2(
                                screen.left() + screen.width() * 0.16,
                                screen.top() + screen.height() * 0.12,
                            ),
                            screen.width() * 0.34,
                            accent.gamma_multiply(0.030),
                        );
                        painter.circle_filled(
                            egui::pos2(
                                screen.right() - screen.width() * 0.12,
                                screen.bottom() - screen.height() * 0.08,
                            ),
                            screen.width() * 0.28,
                            accent.gamma_multiply(0.022),
                        );

                        // Close button.
                        let close_rect = Rect::from_center_size(
                            egui::pos2(screen.right() - 34.0, screen.top() + 30.0),
                            Vec2::splat(30.0),
                        );
                        painter.rect_filled(
                            close_rect,
                            8,
                            Color32::from_rgba_unmultiplied(30, 34, 44, 200),
                        );
                        painter.text(
                            close_rect.center(),
                            Align2::CENTER_CENTER,
                            theme::ICON_CLOSE,
                            FontId::new(13.0, egui::FontFamily::Name("icons".into())),
                            theme::text(),
                        );
                        let close_response = ui.interact(
                            close_rect,
                            egui::Id::new("hud-close"),
                            Sense::click(),
                        );
                        close_response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                strings.close,
                            )
                        });
                        let close_response = close_response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(strings.close);
                        if close_response.clicked() && !modal_open {
                            close = true;
                        }

                        let mut delta = 0isize;
                        let mut page_delta = 0isize;
                        let mut go_home = false;
                        let mut go_end = false;
                        let mut scroll = 0.0f32;
                        let mut clicked: Option<usize> = None;

                        if !modal_open {
                            ui.input(|input| {
                                if input.key_pressed(Key::Escape) {
                                    close = true;
                                }
                                if input.key_pressed(Key::Enter) {
                                    modal_open = true;
                                    modal_index = 0;
                                    modal_opened_this_frame = true;
                                }
                                if input.key_pressed(Key::Space) {
                                    toggle_pause = true;
                                }
                                if input.key_pressed(Key::F) {
                                    favorite = true;
                                }
                                if input.key_pressed(Key::ArrowRight) || input.key_pressed(Key::D) {
                                    delta += 1;
                                }
                                if input.key_pressed(Key::ArrowLeft) || input.key_pressed(Key::A) {
                                    delta -= 1;
                                }
                                let vertical = if style == HudStyle::Grid {
                                    HUD_COLS as isize
                                } else {
                                    1
                                };
                                if input.key_pressed(Key::ArrowDown) || input.key_pressed(Key::S) {
                                    delta += vertical;
                                }
                                if input.key_pressed(Key::ArrowUp) || input.key_pressed(Key::W) {
                                    delta -= vertical;
                                }
                                if input.key_pressed(Key::PageDown) {
                                    page_delta += 1;
                                }
                                if input.key_pressed(Key::PageUp) {
                                    page_delta -= 1;
                                }
                                if input.key_pressed(Key::Home) {
                                    go_home = true;
                                }
                                if input.key_pressed(Key::End) {
                                    go_end = true;
                                }
                                scroll += input.raw_scroll_delta.y;
                            });
                        }

                        let pages = len.div_ceil(HUD_PAGE_SIZE).max(1);
                        if page_delta != 0 {
                            if style == HudStyle::Grid {
                                let current_page = index / HUD_PAGE_SIZE;
                                let new_page = (current_page as isize + page_delta)
                                    .clamp(0, pages as isize - 1)
                                    as usize;
                                index = (new_page * HUD_PAGE_SIZE).min(len - 1);
                            } else {
                                // Cinematic/Dock use a circular carousel: page by
                                // the number of cards visible at once.
                                index = (index as isize + page_delta * HUD_COLS as isize)
                                    .rem_euclid(len as isize)
                                    as usize;
                            }
                        }
                        if scroll.abs() > 1.0 {
                            if style == HudStyle::Grid {
                                let current_page = index / HUD_PAGE_SIZE;
                                let step = if scroll > 0.0 { -1 } else { 1 };
                                let new_page = (current_page as isize + step)
                                    .clamp(0, pages as isize - 1)
                                    as usize;
                                index = (new_page * HUD_PAGE_SIZE).min(len - 1);
                            } else {
                                let step = if scroll > 0.0 { -1 } else { 1 };
                                index =
                                    (index as isize + step).rem_euclid(len as isize) as usize;
                            }
                        }
                        if delta != 0 {
                            index = (index as isize + delta).rem_euclid(len as isize) as usize;
                        }
                        if go_home {
                            index = 0;
                        }
                        if go_end {
                            index = len - 1;
                        }

                        // Title block.
                        painter.text(
                            egui::pos2(screen.center().x, screen.top() + 44.0),
                            Align2::CENTER_CENTER,
                            match filtered_hint {
                                Some(hint) => {
                                    format!("{}  -  {hint}", strings.quick_switcher)
                                }
                                None => strings.quick_switcher.to_string(),
                            },
                            FontId::proportional(11.0),
                            accent,
                        );
                        let current = &items[index];
                        painter.text(
                            egui::pos2(screen.center().x, screen.top() + 76.0),
                            Align2::CENTER_CENTER,
                            crate::ui::library::truncate(&current.name, 52),
                            theme::bold_font(26.0),
                            theme::text(),
                        );
                        painter.text(
                            egui::pos2(screen.center().x, screen.top() + 103.0),
                            Align2::CENTER_CENTER,
                            format!(
                                "{}  -  {}  -  {} / {}",
                                crate::i18n::kind_label(current.kind, strings),
                                current.folder,
                                index + 1,
                                len
                            ),
                            FontId::proportional(11.0),
                            theme::muted(),
                        );
                        if style == HudStyle::Grid {
                            painter.text(
                                egui::pos2(screen.center().x, screen.top() + 124.0),
                                Align2::CENTER_CENTER,
                                format!("{} / {}", index / HUD_PAGE_SIZE + 1, pages),
                                FontId::proportional(11.0),
                                accent.gamma_multiply(0.75),
                            );
                        }

                        let interactive = !modal_open;
                        match style {
                            HudStyle::Grid => {
                                draw_honeycomb(
                                    ui,
                                    &items,
                                    &thumbs,
                                    &mut index,
                                    &mut page_anim,
                                    &mut clicked,
                                    accent,
                                    screen,
                                    strings.quick_switcher,
                                    interactive,
                                );
                            }
                            HudStyle::Cinematic => {
                                draw_cinematic(
                                    ui,
                                    &items,
                                    &thumbs,
                                    &mut index,
                                    &mut carousel,
                                    &mut clicked,
                                    accent,
                                    screen,
                                    interactive,
                                );
                            }
                            HudStyle::Dock => {
                                draw_dock(
                                    ui,
                                    &items,
                                    &thumbs,
                                    &mut index,
                                    &mut carousel,
                                    &mut clicked,
                                    accent,
                                    screen,
                                    interactive,
                                );
                            }
                        }

                        if interactive {
                            if let Some(clicked_index) = clicked {
                                index = clicked_index.min(len - 1);
                                modal_open = true;
                                modal_index = 0;
                                modal_opened_this_frame = true;
                            }
                        }

                        // Hint bar.
                        let hint_rect = Rect::from_center_size(
                            egui::pos2(screen.center().x, screen.bottom() - 34.0),
                            egui::vec2(
                                1000.0_f32.min(screen.width() - 60.0).max(200.0),
                                30.0,
                            ),
                        );
                        painter.rect_filled(
                            hint_rect,
                            8,
                            Color32::from_rgba_unmultiplied(20, 23, 31, 220),
                        );
                        painter.text(
                            hint_rect.center(),
                            Align2::CENTER_CENTER,
                            if modal_open {
                                strings.hud_modal_hint
                            } else {
                                strings.hud_hint
                            },
                            FontId::proportional(11.0),
                            theme::muted(),
                        );

                        // Screen chooser modal opened from Enter / click.
                        if modal_open {
                            let option_count = hud_monitors.len() + 1;
                            let mut modal_delta = 0isize;
                            ui.input(|input| {
                                if input.key_pressed(Key::Escape) {
                                    modal_close = true;
                                }
                                if !modal_opened_this_frame && input.key_pressed(Key::Enter) {
                                    modal_apply = Some(modal_target(&hud_monitors, modal_index));
                                }
                                if input.key_pressed(Key::ArrowDown)
                                    || input.key_pressed(Key::ArrowRight)
                                    || input.key_pressed(Key::S)
                                    || input.key_pressed(Key::D)
                                    || input.key_pressed(Key::Tab)
                                {
                                    modal_delta += 1;
                                }
                                if input.key_pressed(Key::ArrowUp)
                                    || input.key_pressed(Key::ArrowLeft)
                                    || input.key_pressed(Key::W)
                                    || input.key_pressed(Key::A)
                                {
                                    modal_delta -= 1;
                                }
                            });
                            if modal_delta != 0 {
                                modal_index = (modal_index as isize + modal_delta)
                                    .rem_euclid(option_count as isize)
                                    as usize;
                            }
                            if modal_index >= option_count {
                                modal_index = 0;
                            }

                            let backdrop = ui.interact(
                                screen,
                                egui::Id::new("hud-apply-backdrop"),
                                Sense::click(),
                            );
                            painter.rect_filled(screen, 0, Color32::from_black_alpha(175));

                            let card_w = 400.0_f32.min(screen.width() - 60.0).max(260.0);
                            let row_h = 46.0;
                            let row_gap = 8.0;
                            let header_h = 108.0;
                            let footer_h = 42.0;
                            let card_h = header_h
                                + option_count as f32 * (row_h + row_gap)
                                - row_gap
                                + footer_h;
                            let card_rect = Rect::from_center_size(
                                screen.center(),
                                Vec2::new(card_w, card_h),
                            );

                            for (expand, alpha) in [(26.0, 26), (16.0, 40), (8.0, 58)] {
                                painter.rect_filled(
                                    card_rect.expand(expand),
                                    24,
                                    Color32::from_black_alpha(alpha),
                                );
                            }
                            painter.rect_filled(card_rect, 16, Color32::from_rgb(14, 17, 25));
                            painter.rect_stroke(
                                card_rect,
                                16,
                                Stroke::new(
                                    1.0_f32,
                                    accent.gamma_multiply(0.55),
                                ),
                                StrokeKind::Inside,
                            );
                            let pointer_inside = ui
                                .input(|input| input.pointer.interact_pos())
                                .is_some_and(|pos| card_rect.contains(pos));
                            if backdrop.clicked()
                                && !pointer_inside
                                && !modal_opened_this_frame
                            {
                                modal_close = true;
                            }

                            let header_left = card_rect.left() + 20.0;
                            painter.text(
                                egui::pos2(header_left, card_rect.top() + 24.0),
                                Align2::LEFT_CENTER,
                                strings.apply_to,
                                FontId::proportional(11.0),
                                accent,
                            );
                            let current_item = &items[index.min(len - 1)];
                            let title_font = FontId::proportional(16.0);
                            let modal_title = crate::ui::library::truncate_to_width(
                                &painter,
                                &current_item.name,
                                &title_font,
                                card_w - 136.0,
                            );
                            painter.text(
                                egui::pos2(header_left, card_rect.top() + 50.0),
                                Align2::LEFT_CENTER,
                                modal_title,
                                title_font,
                                theme::text(),
                            );
                            let subtitle = if current_item.folder.is_empty() {
                                crate::i18n::kind_label(current_item.kind, strings)
                                    .to_string()
                            } else {
                                format!(
                                    "{}  -  {}",
                                    crate::i18n::kind_label(current_item.kind, strings),
                                    current_item.folder
                                )
                            };
                            let sub_font = FontId::proportional(11.0);
                            let subtitle = crate::ui::library::truncate_to_width(
                                &painter,
                                &subtitle,
                                &sub_font,
                                card_w - 136.0,
                            );
                            painter.text(
                                egui::pos2(header_left, card_rect.top() + 72.0),
                                Align2::LEFT_CENTER,
                                subtitle,
                                sub_font,
                                theme::muted(),
                            );

                            // Thumbnail preview on the header right.
                            let preview = Rect::from_min_size(
                                egui::pos2(
                                    card_rect.right() - 112.0,
                                    card_rect.top() + 20.0,
                                ),
                                Vec2::new(92.0, 56.0),
                            );
                            painter.rect_filled(preview, 10, Color32::from_rgb(24, 28, 38));
                            if let Some((texture, aspect)) =
                                thumbs.get(&current_item.thumb_key)
                            {
                                let uv = cover_uv(*aspect, preview);
                                crate::ui::library::paint_rounded_image(
                                    &painter,
                                    *texture,
                                    preview,
                                    uv,
                                    Color32::WHITE,
                                    10.0,
                                );
                            } else {
                                painter.text(
                                    preview.center(),
                                    Align2::CENTER_CENTER,
                                    crate::i18n::kind_label(current_item.kind, strings),
                                    FontId::proportional(11.0),
                                    theme::muted(),
                                );
                            }
                            painter.rect_stroke(
                                preview,
                                10,
                                Stroke::new(
                                    1.0_f32,
                                    accent.gamma_multiply(0.30),
                                ),
                                StrokeKind::Inside,
                            );

                            let divider_y = card_rect.top() + header_h - 10.0;
                            painter.line_segment(
                                [
                                    egui::pos2(card_rect.left() + 20.0, divider_y),
                                    egui::pos2(card_rect.right() - 20.0, divider_y),
                                ],
                                Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
                            );

                            let rows_top = card_rect.top() + header_h;
                            let mut clicked_row: Option<usize> = None;
                            for option in 0..option_count {
                                let row_rect = Rect::from_min_size(
                                    egui::pos2(
                                        card_rect.left() + 16.0,
                                        rows_top
                                            + option as f32 * (row_h + row_gap),
                                    ),
                                    Vec2::new(card_w - 32.0, row_h),
                                );
                                let (title, subtitle) = if option < hud_monitors.len() {
                                    let monitor = &hud_monitors[option];
                                    let title = if monitor.ordinal == 0 {
                                        monitor.label()
                                    } else {
                                        format!("{} {}", strings.display, monitor.ordinal)
                                    };
                                    let subtitle = if monitor.primary {
                                        format!(
                                            "{}  -  {}",
                                            monitor.resolution(),
                                            strings.primary
                                        )
                                    } else {
                                        monitor.resolution()
                                    };
                                    (title, subtitle)
                                } else {
                                    (strings.all_screens.to_string(), String::new())
                                };
                                let selected = option == modal_index;
                                let response = ui.interact(
                                    row_rect,
                                    egui::Id::new(("hud-apply-row", option)),
                                    Sense::click(),
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::Button,
                                        true,
                                        selected,
                                        title.clone(),
                                    )
                                });
                                let hovered = response.hovered();
                                let focused = response.has_focus();
                                let fill = if selected {
                                    accent.gamma_multiply(0.18)
                                } else if hovered {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                                } else {
                                    Color32::from_rgb(19, 22, 31)
                                };
                                painter.rect_filled(row_rect, 11, fill);
                                painter.rect_stroke(
                                    row_rect,
                                    11,
                                    Stroke::new(
                                        if selected { 1.6 } else { 1.0_f32 },
                                        if selected {
                                            accent
                                        } else if focused {
                                            theme::text()
                                        } else {
                                            Color32::from_rgba_unmultiplied(
                                                255, 255, 255, 22,
                                            )
                                        },
                                    ),
                                    StrokeKind::Inside,
                                );
                                let icon_center = egui::pos2(
                                    row_rect.left() + 25.0,
                                    row_rect.center().y,
                                );
                                painter.circle_filled(
                                    icon_center,
                                    14.0,
                                    if selected {
                                        accent.gamma_multiply(0.28)
                                    } else {
                                        Color32::from_rgb(27, 31, 42)
                                    },
                                );
                                painter.text(
                                    icon_center,
                                    Align2::CENTER_CENTER,
                                    theme::ICON_MONITOR,
                                    FontId::new(
                                        14.0,
                                        egui::FontFamily::Name("icons".into()),
                                    ),
                                    if selected {
                                        accent
                                    } else {
                                        Color32::from_rgb(190, 197, 212)
                                    },
                                );
                                let text_x = row_rect.left() + 49.0;
                                let title_font = FontId::proportional(13.0);
                                let row_title = crate::ui::library::truncate_to_width(
                                    &painter,
                                    &title,
                                    &title_font,
                                    row_rect.width() - 76.0,
                                );
                                painter.text(
                                    egui::pos2(
                                        text_x,
                                        row_rect.center().y
                                            - if subtitle.is_empty() { 0.0 } else { 8.0 },
                                    ),
                                    Align2::LEFT_CENTER,
                                    row_title,
                                    title_font,
                                    theme::text(),
                                );
                                if !subtitle.is_empty() {
                                    let sub_font = FontId::proportional(11.0);
                                    let row_sub =
                                        crate::ui::library::truncate_to_width(
                                            &painter,
                                            &subtitle,
                                            &sub_font,
                                            row_rect.width() - 76.0,
                                        );
                                    painter.text(
                                        egui::pos2(text_x, row_rect.center().y + 8.0),
                                        Align2::LEFT_CENTER,
                                        row_sub,
                                        sub_font,
                                        theme::muted(),
                                    );
                                }
                                if selected {
                                    let check_center = egui::pos2(
                                        row_rect.right() - 24.0,
                                        row_rect.center().y,
                                    );
                                    painter.circle_filled(check_center, 10.0, accent);
                                    painter.text(
                                        check_center,
                                        Align2::CENTER_CENTER,
                                        theme::ICON_CHECK,
                                        FontId::new(
                                            11.0,
                                            egui::FontFamily::Name("icons".into()),
                                        ),
                                        theme::contrast_on(accent),
                                    );
                                }
                                let response = response
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                if response.clicked() && !modal_opened_this_frame {
                                    clicked_row = Some(option);
                                }
                            }
                            if let Some(row) = clicked_row {
                                modal_index = row;
                                modal_apply =
                                    Some(modal_target(&hud_monitors, row));
                            }
                            painter.text(
                                egui::pos2(
                                    card_rect.center().x,
                                    card_rect.bottom() - 22.0,
                                ),
                                Align2::CENTER_CENTER,
                                strings.hud_modal_hint,
                                FontId::proportional(11.0),
                                theme::muted(),
                            );
                        }
                    });
            },
        );

        let current_path = items[index.min(len - 1)].path.clone();
        let favorite_path = if favorite {
            Some(items[index.min(len - 1)].path.clone())
        } else {
            None
        };

        // Keep repainting at 60 Hz only while the slide/carousel is moving.
        self.hud_animating = match style {
            HudStyle::Grid => {
                let target = (index / HUD_PAGE_SIZE) as f32;
                (page_anim - target).abs() > 0.001
            }
            HudStyle::Cinematic | HudStyle::Dock => {
                let len_f = len as f32;
                wrap_offset(index as f32, carousel, len_f).abs() > 0.01
            }
        };
        self.hud_items = items;
        self.hud_index = index;
        self.hud_page_anim = page_anim;
        self.hud_carousel = carousel;
        self.hud_focus_attempts = focus_attempts;
        if focus_attempts > 0 {
            ctx.request_repaint();
        }
        self.hud_apply_open = modal_open && !modal_close;
        self.hud_apply_index = modal_index;

        if let Some(target) = modal_apply {
            self.apply_media(&current_path, target);
            self.hud_open = false;
            self.hud_apply_open = false;
            self.hud_apply_index = 0;
        }
        if modal_close {
            self.hud_apply_open = false;
        }
        if close {
            self.hud_open = false;
            self.hud_apply_open = false;
        }
        if toggle_pause {
            self.toggle_pause();
        }
        if let Some(path) = favorite_path {
            let was_favorite = self.favorites.contains(&path);
            self.toggle_favorite(&path);
            let toast = if was_favorite {
                self.strings.toast_favorite_removed
            } else {
                self.strings.toast_favorite_added
            };
            self.info(toast);
        }
    }
}

/// Honeycomb layout: 6 columns x 4 rows per page, with a horizontal page slide.
#[allow(clippy::too_many_arguments)]
fn draw_honeycomb(
    ui: &mut egui::Ui,
    items: &[MediaItem],
    thumbs: &ThumbMap,
    index: &mut usize,
    anim: &mut f32,
    clicked: &mut Option<usize>,
    accent: Color32,
    screen: Rect,
    label: &str,
    interactive: bool,
) {
    let len = items.len();
    let pages = len.div_ceil(HUD_PAGE_SIZE).max(1);
    let current_page = (*index / HUD_PAGE_SIZE) as isize;
    let target = current_page as f32;
    *anim += (target - *anim) * 0.22;
    if (*anim - target).abs() < 0.001 {
        *anim = target;
    }

    let cols = HUD_COLS as f32;
    let rows = HUD_ROWS as f32;
    let available_w = (screen.width() - 320.0).max(320.0);
    let available_h = (screen.height() - 300.0).max(240.0);
    // Layout radius (hexagons touch); they are drawn slightly smaller to leave
    // a clean gap between panels.
    let radius = (available_w / (cols * SQRT3 + SQRT3 * 0.5))
        .min(available_h / (2.0 + (rows - 1.0) * 1.5))
        .clamp(38.0, 170.0);
    let draw_radius = radius * 0.90;

    let hex_w = SQRT3 * radius;
    let grid_w = cols * hex_w + hex_w * 0.5;
    let grid_h = 2.0 * radius + (rows - 1.0) * 1.5 * radius;
    let center_y = screen.center().y + 12.0;

    let page_x = |page: isize| {
        screen.center().x - grid_w / 2.0
            + (page as f32 - *anim) * (grid_w + 150.0)
    };

    // Hit-test the current page before painting.
    let pointer = ui.input(|input| input.pointer.hover_pos());
    let mut hover_index: Option<usize> = None;
    if interactive {
        if let Some(pointer) = pointer {
            'outer: for row in 0..HUD_ROWS {
                for col in 0..HUD_COLS {
                    let item_index =
                        current_page as usize * HUD_PAGE_SIZE + row * HUD_COLS + col;
                    if item_index >= len {
                        continue;
                    }
                    let origin = egui::pos2(page_x(current_page), center_y - grid_h / 2.0);
                    let center = hex_center(origin, row, col, radius);
                    if point_in_hex(pointer, center, draw_radius) {
                        hover_index = Some(item_index);
                        break 'outer;
                    }
                }
            }
        }
        if let Some(hit) = hover_index {
            *index = hit;
        }
    }

    // Neighbour pages first, current page on top.
    for page_offset in [-1isize, 1, 0] {
        let page = current_page + page_offset;
        if page < 0 || page >= pages as isize {
            continue;
        }
        let origin = egui::pos2(page_x(page), center_y - grid_h / 2.0);
        for row in 0..HUD_ROWS {
            for col in 0..HUD_COLS {
                let item_index = page as usize * HUD_PAGE_SIZE + row * HUD_COLS + col;
                if item_index >= len {
                    continue;
                }
                let item = &items[item_index];
                let center = hex_center(origin, row, col, radius);
                let selected = item_index == *index;
                let hovered = hover_index == Some(item_index);
                paint_hex(
                    ui,
                    center,
                    draw_radius,
                    thumbs.get(&item.thumb_key),
                    selected,
                    hovered,
                    accent,
                    item.kind == MediaKind::Video,
                );
            }
        }
    }

    // Grid click (one interaction avoids overlapping hex bounding boxes).
    if interactive {
        let grid_rect = Rect::from_center_size(
            egui::pos2(screen.center().x, center_y),
            egui::vec2(grid_w + 24.0, grid_h + 24.0),
        );
        let response = ui.interact(
            grid_rect,
            egui::Id::new("hud-honeycomb-grid"),
            Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
        });
        if response.clicked() {
            if let Some(hit) = hover_index {
                *clicked = Some(hit);
            }
        }
    }

    // Side arrows for page navigation.
    let arrow_size = egui::vec2(54.0, 112.0);
    let arrow_y = center_y;
    for (side, target_page) in [(-1isize, current_page - 1), (1, current_page + 1)] {
        let x = if side < 0 {
            screen.left() + 52.0
        } else {
            screen.right() - 52.0
        };
        let rect = Rect::from_center_size(egui::pos2(x, arrow_y), arrow_size);
        let enabled = target_page >= 0 && target_page < pages as isize;
        let hovered = ui
            .input(|input| input.pointer.hover_pos())
            .map(|p| rect.contains(p))
            .unwrap_or(false);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            14,
            if hovered && enabled {
                accent.gamma_multiply(0.16)
            } else {
                Color32::from_rgba_unmultiplied(24, 27, 36, 200)
            },
        );
        painter.rect_stroke(
            rect,
            14,
            Stroke::new(
                1.0_f32,
                if hovered && enabled {
                    accent.gamma_multiply(0.6)
                } else {
                    theme::border()
                },
            ),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if side < 0 {
                theme::ICON_CHEVRON_LEFT
            } else {
                theme::ICON_CHEVRON_RIGHT
            },
            FontId::new(20.0, egui::FontFamily::Name("icons".into())),
            if enabled {
                if hovered {
                    accent
                } else {
                    theme::text()
                }
            } else {
                theme::border()
            },
        );
        if interactive
            && enabled
            && ui
                .interact(
                    rect,
                    egui::Id::new(("hud-page-arrow", side)),
                    Sense::click(),
                )
                .clicked()
        {
            *index = (target_page as usize * HUD_PAGE_SIZE).min(len - 1);
        }
    }

    // Page dots. With many pages only a sliding window of dots is drawn so
    // the row never overflows the screen on large libraries.
    if pages > 1 {
        let dot_y = screen.bottom() - 66.0;
        let spacing = 18.0;
        const DOT_WINDOW: usize = 11;
        let (start, end) = if pages <= DOT_WINDOW {
            (0usize, pages)
        } else {
            let half = DOT_WINDOW / 2;
            let raw = (current_page.max(0) as usize).saturating_sub(half);
            let start = raw.min(pages - DOT_WINDOW);
            (start, start + DOT_WINDOW)
        };
        let visible_dots = end - start;
        let total = (visible_dots as f32 - 1.0) * spacing;
        for (slot, page) in (start..end).enumerate() {
            let x = screen.center().x - total / 2.0 + slot as f32 * spacing;
            let active = page as isize == current_page;
            let rect = Rect::from_center_size(egui::pos2(x, dot_y), Vec2::splat(16.0));
            let hovered = ui
                .input(|input| input.pointer.hover_pos())
                .map(|p| rect.contains(p))
                .unwrap_or(false);
            ui.painter().circle_filled(
                egui::pos2(x, dot_y),
                if active {
                    4.5
                } else if hovered {
                    4.0
                } else {
                    3.0
                },
                if active {
                    accent
                } else if hovered {
                    theme::text()
                } else {
                    theme::muted().gamma_multiply(0.6)
                },
            );
            if interactive
                && ui
                    .interact(
                        rect,
                        egui::Id::new(("hud-page-dot", page)),
                        Sense::click(),
                    )
                    .clicked()
            {
                *index = (page * HUD_PAGE_SIZE).min(len - 1);
            }
        }
    }
}

fn paint_hex(
    ui: &egui::Ui,
    center: Pos2,
    radius: f32,
    thumb: Option<&(TextureId, f32)>,
    selected: bool,
    hovered: bool,
    accent: Color32,
    is_video: bool,
) {
    let painter = ui.painter();
    let draw_radius = radius * if selected { 1.05 } else if hovered { 1.025 } else { 1.0 };
    let points = hex_points(center, draw_radius);

    // Drop shadow.
    let shadow = hex_points(center + Vec2::new(0.0, 7.0), draw_radius);
    painter.add(Shape::convex_polygon(
        shadow.to_vec(),
        Color32::from_black_alpha(110),
        Stroke::NONE,
    ));

    if selected {
        for (extra, alpha, width) in [(13.0, 0.10, 10.0_f32), (6.0, 0.22, 5.0_f32)] {
            painter.add(Shape::closed_line(
                hex_points(center, draw_radius + extra).to_vec(),
                Stroke::new(width, accent.gamma_multiply(alpha)),
            ));
        }
        painter.add(Shape::convex_polygon(
            points.to_vec(),
            accent.gamma_multiply(0.08),
            Stroke::NONE,
        ));
    }

    if let Some((texture, aspect)) = thumb {
        let bbox = Rect::from_center_size(
            center,
            egui::vec2(SQRT3 * draw_radius, 2.0 * draw_radius),
        );
        let uv = cover_uv(*aspect, bbox);
        let mut mesh = Mesh::with_texture(*texture);
        mesh.vertices = points
            .iter()
            .map(|point| {
                let u = uv.min.x + (point.x - bbox.left()) / bbox.width() * uv.width();
                let v = uv.min.y + (point.y - bbox.top()) / bbox.height() * uv.height();
                Vertex {
                    pos: *point,
                    uv: egui::pos2(u, v),
                    color: Color32::WHITE,
                }
            })
            .collect();
        mesh.indices = vec![0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5];
        painter.add(Shape::mesh(mesh));
    } else {
        painter.add(Shape::convex_polygon(
            points.to_vec(),
            theme::card(),
            Stroke::NONE,
        ));
    }

    // Subtle inner shade for legibility.
    painter.add(Shape::closed_line(
        points.to_vec(),
        Stroke::new(
            if selected {
                2.5_f32
            } else if hovered {
                1.8_f32
            } else {
                1.0_f32
            },
            if selected {
                accent
            } else if hovered {
                accent.gamma_multiply(0.7)
            } else {
                theme::border()
            },
        ),
    ));

    if is_video {
        let badge = center + Vec2::new(0.0, draw_radius * 0.58);
        painter.circle_filled(badge, 13.0, Color32::from_black_alpha(140));
        painter.text(
            badge,
            Align2::CENTER_CENTER,
            theme::ICON_PLAY,
            FontId::new(11.0, egui::FontFamily::Name("icons".into())),
            Color32::from_white_alpha(230),
        );
    }
}

fn hex_points(center: Pos2, radius: f32) -> [Pos2; 6] {
    std::array::from_fn(|i| {
        let angle = -std::f32::consts::FRAC_PI_2
            + i as f32 * std::f32::consts::FRAC_PI_3;
        center + Vec2::new(angle.cos(), angle.sin()) * radius
    })
}

fn hex_center(origin: Pos2, row: usize, col: usize, radius: f32) -> Pos2 {
    let width = SQRT3 * radius;
    egui::pos2(
        origin.x
            + col as f32 * width
            + if row % 2 == 1 { width * 0.5 } else { 0.0 }
            + width * 0.5,
        origin.y + row as f32 * 1.5 * radius + radius,
    )
}

fn point_in_hex(point: Pos2, center: Pos2, radius: f32) -> bool {
    let x = (point.x - center.x) / radius;
    let y = (point.y - center.y) / radius;
    let q = (SQRT3 / 3.0) * x - (1.0 / 3.0) * y;
    let r = (2.0 / 3.0) * y;
    q.abs().max(r.abs()).max((q + r).abs()) <= 1.0
}

/// Frame-rate independent exponential smoothing.
fn smooth_towards(current: &mut f32, target: f32, dt: f32, speed: f32) {
    let factor = 1.0 - (-speed * dt).exp();
    *current += (target - *current) * factor;
    if (target - *current).abs() < 0.001 {
        *current = target;
    }
}

/// Shortest signed distance from `center` to `value` on a circular list.
fn wrap_offset(value: f32, center: f32, len: f32) -> f32 {
    if len <= 0.0 {
        return 0.0;
    }
    (value - center + len * 0.5).rem_euclid(len) - len * 0.5
}

/// Continuous target for the carousel: the congruent index just ahead/behind
/// the current animated position, so wrap-around keeps the same direction.
fn carousel_target(anim: f32, index: usize, len: f32) -> f32 {
    anim + wrap_offset(index as f32, anim, len)
}

#[allow(clippy::too_many_arguments)]
fn draw_cinematic(
    ui: &mut egui::Ui,
    items: &[MediaItem],
    thumbs: &ThumbMap,
    index: &mut usize,
    anim: &mut f32,
    clicked: &mut Option<usize>,
    accent: Color32,
    screen: Rect,
    interactive: bool,
) {
    let len = items.len();
    if len == 0 {
        return;
    }
    let len_f = len as f32;
    let dt = ui.input(|input| input.stable_dt).clamp(0.001, 0.1);
    // Aim at the congruent copy of `index` closest to the current position so
    // wrapping from the last item to the first slides forward seamlessly
    // instead of rewinding across the whole carousel.
    let target = carousel_target(*anim, *index, len_f);
    smooth_towards(anim, target, dt, 16.0);
    *anim = (*anim).rem_euclid(len_f);

    let painter = ui.painter().clone();
    let center = egui::pos2(screen.center().x, screen.center().y + 26.0);

    // Farthest cards first so the focused one is painted on top.
    let mut visible: Vec<(usize, f32)> = (0..len)
        .map(|i| (i, wrap_offset(i as f32, *anim, len_f)))
        .filter(|(_, rel)| rel.abs() <= 2.6)
        .collect();
    visible.sort_by(|a, b| {
        b.1.abs()
            .partial_cmp(&a.1.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for (item_index, rel) in visible {
        let item = &items[item_index];
        let key = AuraApp::thumb_key_for(item);
        let selected = item_index == *index;
        let distance = rel.abs();

        // Continuous coverflow: size and lift interpolate while the carousel
        // slides, which keeps the transition smooth at any frame rate.
        let width = if distance <= 1.0 {
            310.0 + (220.0 - 310.0) * distance
        } else {
            220.0 + (175.0 - 220.0) * (distance - 1.0).min(1.0)
        };
        let height = width * 9.0 / 16.0;
        let lift = 10.0 * distance.min(1.0) + 8.0 * (distance - 1.0).clamp(0.0, 1.0);
        let x = center.x + rel * 250.0;
        let rect =
            Rect::from_center_size(egui::pos2(x, center.y + lift), Vec2::new(width, height));
        let skew = 10.0 * rel.signum() * distance.min(1.0);
        let fade = (1.0 - (distance / 2.6) * 0.55).clamp(0.35, 1.0);

        if selected {
            let glow = 0.02 + (1.0 - distance.min(1.0)) * 0.07;
            for step in (1..=3).rev() {
                painter.rect_filled(
                    rect.expand(step as f32 * 7.0),
                    18,
                    accent.gamma_multiply(glow),
                );
            }
        }

        paint_skewed(
            ui,
            rect,
            thumbs.get(&key),
            skew,
            selected,
            accent,
            (255.0 * fade) as u8,
        );

        if interactive {
            let response = ui.interact(
                rect.expand(4.0),
                egui::Id::new(("hud-cine", item_index)),
                Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    true,
                    selected,
                    &item.name,
                )
            });
            let response = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&item.name);
            if response.clicked() {
                *clicked = Some(item_index);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dock(
    ui: &mut egui::Ui,
    items: &[MediaItem],
    thumbs: &ThumbMap,
    index: &mut usize,
    anim: &mut f32,
    clicked: &mut Option<usize>,
    accent: Color32,
    screen: Rect,
    interactive: bool,
) {
    let len = items.len();
    if len == 0 {
        return;
    }
    let len_f = len as f32;
    let dt = ui.input(|input| input.stable_dt).clamp(0.001, 0.1);
    let target = carousel_target(*anim, *index, len_f);
    smooth_towards(anim, target, dt, 15.0);
    *anim = (*anim).rem_euclid(len_f);

    let painter = ui.painter().clone();
    let base_y: f32 = screen.bottom() - 185.0;
    let spacing: f32 = 170.0;

    let dock_width = (spacing * 8.0 + 186.0).min(screen.width() - 120.0);
    let dock_rect = Rect::from_center_size(
        egui::pos2(screen.center().x, base_y + 12.0),
        Vec2::new(dock_width, 210.0),
    );
    painter.rect_filled(
        dock_rect,
        22,
        Color32::from_rgba_unmultiplied(18, 21, 29, 240),
    );
    painter.rect_stroke(
        dock_rect,
        22,
        Stroke::new(1.0_f32, theme::border()),
        StrokeKind::Inside,
    );

    let mut visible: Vec<(usize, f32)> = (0..len)
        .map(|i| (i, wrap_offset(i as f32, *anim, len_f)))
        .filter(|(_, rel)| rel.abs() <= 4.3)
        .collect();
    visible.sort_by(|a, b| {
        b.1.abs()
            .partial_cmp(&a.1.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for (item_index, rel) in visible {
        let item = &items[item_index];
        let key = AuraApp::thumb_key_for(item);
        let selected = item_index == *index;
        let distance = rel.abs();

        let width = if distance <= 1.0 {
            184.0 + (146.0 - 184.0) * distance
        } else if distance <= 2.0 {
            146.0 + (122.0 - 146.0) * (distance - 1.0)
        } else if distance <= 3.0 {
            122.0 + (102.0 - 122.0) * (distance - 2.0)
        } else {
            102.0
        };
        let height = width * 0.71;
        let lift = 18.0 * (1.0 - distance.min(1.0));
        let x = screen.center().x + rel * spacing;
        let rect = Rect::from_center_size(
            egui::pos2(x, base_y + height / 2.0 - lift),
            Vec2::new(width, height),
        );
        let fade = (1.0 - (distance / 4.3) * 0.5).clamp(0.4, 1.0);

        if selected {
            painter.rect_filled(rect.expand(4.0), 14, accent.gamma_multiply(0.15));
        }
        paint_card(
            ui,
            rect,
            thumbs.get(&key),
            selected,
            accent,
            (255.0 * fade) as u8,
        );

        if interactive {
            let response = ui.interact(
                rect,
                egui::Id::new(("hud-dock", item_index)),
                Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Button,
                    true,
                    selected,
                    &item.name,
                )
            });
            let response = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(&item.name);
            if response.clicked() {
                *clicked = Some(item_index);
            }
        }
    }
}

fn paint_card(
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&(TextureId, f32)>,
    selected: bool,
    accent: Color32,
    alpha: u8,
) {
    let painter = ui.painter();
    painter.rect_filled(rect, 12, theme::card());

    if let Some((texture, aspect)) = thumb {
        let uv = cover_uv(*aspect, rect);
        painter.image(
            *texture,
            rect,
            uv,
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
    } else {
        painter.rect_filled(rect, 12, Color32::from_rgb(27, 30, 40));
    }

    painter.rect_stroke(
        rect,
        12,
        Stroke::new(
            if selected { 2.0 } else { 1.0_f32 },
            if selected {
                accent
            } else {
                theme::border()
            },
        ),
        StrokeKind::Inside,
    );
}

fn paint_skewed(
    ui: &egui::Ui,
    rect: Rect,
    thumb: Option<&(TextureId, f32)>,
    skew: f32,
    selected: bool,
    accent: Color32,
    alpha: u8,
) {
    let painter = ui.painter();
    let fade = alpha as f32 / 255.0;
    if let Some((texture, _)) = thumb {
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let corners = [
            egui::pos2(rect.left() + skew, rect.top()),
            egui::pos2(rect.right() + skew, rect.top()),
            egui::pos2(rect.right() - skew, rect.bottom()),
            egui::pos2(rect.left() - skew, rect.bottom()),
        ];
        let uvs = [
            uv.left_top(),
            uv.right_top(),
            uv.right_bottom(),
            uv.left_bottom(),
        ];
        let mut mesh = Mesh::with_texture(*texture);
        mesh.vertices = corners
            .iter()
            .zip(uvs.iter())
            .map(|(pos, uv)| Vertex {
                pos: *pos,
                uv: *uv,
                color: Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            })
            .collect();
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        painter.add(Shape::mesh(mesh));
    } else {
        painter.rect_filled(rect, 12, theme::card().gamma_multiply(fade));
    }

    let outline = [
        egui::pos2(rect.left() + skew, rect.top()),
        egui::pos2(rect.right() + skew, rect.top()),
        egui::pos2(rect.right() - skew, rect.bottom()),
        egui::pos2(rect.left() - skew, rect.bottom()),
    ];
    painter.add(Shape::closed_line(
        outline.to_vec(),
        Stroke::new(
            if selected { 2.0 } else { 1.0_f32 },
            if selected {
                accent.gamma_multiply(fade)
            } else {
                theme::border().gamma_multiply(fade.max(0.35))
            },
        ),
    ));
}

#[cfg(test)]
mod tests {
    use super::{carousel_target, smooth_towards, wrap_offset};

    #[test]
    fn wrap_offset_uses_the_shortest_path() {
        assert!((wrap_offset(0.0, 9.0, 10.0) - 1.0).abs() < 1e-5);
        assert!((wrap_offset(9.0, 0.0, 10.0) + 1.0).abs() < 1e-5);
        assert_eq!(wrap_offset(5.0, 5.0, 10.0), 0.0);
    }

    #[test]
    fn carousel_wraps_forward_and_backward_without_reversing() {
        // Last item -> first moves forward to the next congruent copy (5).
        assert!((carousel_target(4.0, 0, 5.0) - 5.0).abs() < 1e-5);
        // First item -> last moves backward to the previous copy (-1).
        assert!((carousel_target(0.0, 4, 5.0) + 1.0).abs() < 1e-5);
        // Already settled on the wrapped copy: no residual movement.
        assert!((carousel_target(5.0, 0, 5.0) - 5.0).abs() < 1e-5);
        assert!((carousel_target(4.0, 4, 5.0) - 4.0).abs() < 1e-5);
    }

    #[test]
    fn smooth_towards_converges_without_overshooting() {
        let mut value = 0.0;
        for _ in 0..120 {
            smooth_towards(&mut value, 5.0, 1.0 / 60.0, 16.0);
            assert!(value <= 5.0);
        }
        assert!((value - 5.0).abs() < 0.01);
    }
}
