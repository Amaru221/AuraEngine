//! Displays page: virtual desktop map, screen selector and the selected
//! screen's panel with a horizontal picker of library wallpapers.

use eframe::egui;
use egui::{
    Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::{AuraApp, Nav};
use crate::config::{MediaKind, Scaling};
use crate::i18n;
use crate::platform::win;
use crate::scanner;
use crate::theme;
use crate::ui::library::{cover_uv, paint_rounded_image, truncate_to_width};
use crate::ui::page_header;

const STRIP_CARD_W: f32 = 128.0;
const STRIP_CARD_H: f32 = 104.0;
const STRIP_IMG_H: f32 = 72.0;
const STRIP_PITCH: f32 = 140.0;

impl AuraApp {
    pub fn monitors_ui(&mut self, ui: &mut egui::Ui) {
        // Ensure a valid selection before painting the map so screen 1 is
        // highlighted from the very first frame.
        let valid_selection = self
            .selected_monitor
            .as_ref()
            .is_some_and(|key| self.monitors.iter().any(|monitor| &monitor.key == key));
        if !valid_selection {
            self.selected_monitor = self.monitors.first().map(|monitor| monitor.key.clone());
        }

        page_header(
            ui,
            self.strings.monitors_title,
            self.strings.monitors_subtitle,
        );

        self.desktop_map(ui);
        ui.add_space(16.0);

        if self.monitors.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(
                    RichText::new(self.strings.no_displays)
                        .size(13.0)
                        .color(theme::muted()),
                );
            });
            return;
        }

        self.monitor_selector(ui);
        ui.add_space(12.0);

        let selected = self
            .selected_monitor
            .as_ref()
            .and_then(|key| self.monitors.iter().find(|m| &m.key == key).cloned());
        if let Some(monitor) = selected {
            egui::ScrollArea::vertical()
                .id_salt("monitor-panel-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.monitor_panel(ui, &monitor);
                    ui.add_space(20.0);
                });
        }
    }

    /// Segmented tabs to pick which screen's menu is open. The first screen is
    /// selected by default; clicking a tab (or a screen on the map) switches.
    fn monitor_selector(&mut self, ui: &mut egui::Ui) {
        let mut monitors = self.monitors.clone();
        // Same left-to-right order as the desktop map so tabs and map match.
        monitors.sort_by_key(|monitor| (monitor.rect.left, monitor.rect.top));
        let selected_key = self.selected_monitor.clone();
        let mut clicked: Option<String> = None;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for monitor in &monitors {
                let selected = selected_key.as_deref() == Some(monitor.key.as_str());
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(196.0, 56.0), Sense::click());
                let title = self.monitor_title(monitor);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        true,
                        selected,
                        title.clone(),
                    )
                });
                let accent = self.accent;
                let hovered = response.hovered();
                let painter = ui.painter();
                let fill = if selected {
                    accent.gamma_multiply(0.16)
                } else if hovered {
                    theme::card_hover()
                } else {
                    theme::card()
                };
                painter.rect_filled(rect, 12, fill);
                painter.rect_stroke(
                    rect,
                    12,
                    Stroke::new(
                        if selected { 1.6 } else { 1.0_f32 },
                        if selected {
                            accent
                        } else {
                            theme::border()
                        },
                    ),
                    StrokeKind::Inside,
                );
                if response.has_focus() {
                    painter.rect_stroke(
                        rect,
                        12,
                        Stroke::new(1.5_f32, theme::text()),
                        StrokeKind::Inside,
                    );
                }

                let icon_center = egui::pos2(rect.left() + 28.0, rect.center().y);
                painter.circle_filled(
                    icon_center,
                    15.0,
                    if selected {
                        accent.gamma_multiply(0.26)
                    } else {
                        theme::palette().panel
                    },
                );
                painter.text(
                    icon_center,
                    Align2::CENTER_CENTER,
                    theme::ICON_MONITOR,
                    FontId::new(15.0, egui::FontFamily::Name("icons".into())),
                    if selected { accent } else { theme::muted() },
                );
                painter.text(
                    egui::pos2(rect.left() + 50.0, rect.center().y - 8.0),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(13.0),
                    theme::text(),
                );
                let subtitle = if monitor.name.is_empty() {
                    monitor.resolution()
                } else {
                    format!("{} · {}", monitor.label(), monitor.resolution())
                };
                let subtitle_font = FontId::proportional(11.0);
                let subtitle = truncate_to_width(
                    painter,
                    &subtitle,
                    &subtitle_font,
                    rect.width() - 58.0,
                );
                painter.text(
                    egui::pos2(rect.left() + 50.0, rect.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    subtitle,
                    subtitle_font,
                    theme::muted(),
                );

                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if super::activated(ui, &response) {
                    clicked = Some(monitor.key.clone());
                }
            }
        });

        if let Some(key) = clicked {
            self.selected_monitor = Some(key);
        }
    }

    fn desktop_map(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width().max(200.0);
        let height = 240.0;
        let (canvas, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let painter = ui.painter();

        painter.rect_filled(canvas, 14, theme::card());
        painter.rect_stroke(
            canvas,
            14,
            Stroke::new(1.0_f32, theme::border()),
            StrokeKind::Inside,
        );

        let monitors = self.monitors.clone();
        self.monitor_map_rects.clear();
        if monitors.is_empty() {
            painter.text(
                canvas.center(),
                Align2::CENTER_CENTER,
                self.strings.no_displays,
                FontId::proportional(13.0),
                theme::muted(),
            );
            return;
        }

        let min_x = monitors.iter().map(|m| m.rect.left).min().unwrap_or(0);
        let min_y = monitors.iter().map(|m| m.rect.top).min().unwrap_or(0);
        let max_x = monitors.iter().map(|m| m.rect.right).max().unwrap_or(1);
        let max_y = monitors.iter().map(|m| m.rect.bottom).max().unwrap_or(1);
        let virtual_w = (max_x - min_x).max(1) as f32;
        let virtual_h = (max_y - min_y).max(1) as f32;

        let padding = 34.0;
        let scale = ((width - padding * 2.0) / virtual_w)
            .min((height - padding * 2.0) / virtual_h)
            .max(0.02);

        for monitor in &monitors {
            let x = canvas.left() + padding + (monitor.rect.left - min_x) as f32 * scale;
            let y = canvas.top() + padding + (monitor.rect.top - min_y) as f32 * scale;
            let w = monitor.rect.width() as f32 * scale;
            let h = monitor.rect.height() as f32 * scale;
            let rect = Rect::from_min_size(egui::pos2(x, y), Vec2::new(w.max(20.0), h.max(14.0)));
            self.monitor_map_rects.push((monitor.key.clone(), rect));

            let selected = self.selected_monitor.as_deref() == Some(monitor.key.as_str());
            painter.rect_filled(rect, 8, theme::palette().panel);

            // Wallpaper preview.
            let assignment = self.assignment_for_monitor(monitor).cloned();
            let mut drew_preview = false;
            if let Some(assignment) = &assignment {
                if !assignment.thumb_key.is_empty() {
                    self.request_thumb_by_key(
                        assignment.thumb_key.clone(),
                        &assignment.path,
                        assignment.kind,
                    );
                    if let Some(entry) = self.thumbs.get(&assignment.thumb_key) {
                        let uv = cover_uv(entry.aspect, rect);
                        paint_rounded_image(
                            painter,
                            entry.texture.id(),
                            rect,
                            uv,
                            Color32::WHITE,
                            8.0,
                        );
                        drew_preview = true;
                    }
                } else if let Some(item) = scanner::item_for(&assignment.path) {
                    // Legacy configuration without a cached key.
                    self.request_thumb(&item);
                    if let Some(entry) = self.thumbs.get(&item.thumb_key) {
                        let uv = cover_uv(entry.aspect, rect);
                        paint_rounded_image(
                            painter,
                            entry.texture.id(),
                            rect,
                            uv,
                            Color32::WHITE,
                            8.0,
                        );
                        drew_preview = true;
                    }
                }
            }
            if !drew_preview {
                painter.rect_filled(rect, 8, theme::card_hover());
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    monitor.resolution(),
                    FontId::proportional(11.0),
                    theme::muted(),
                );
            }

            painter.rect_stroke(
                rect,
                8,
                Stroke::new(
                    if selected { 2.4 } else { 1.0_f32 },
                    if selected {
                        self.accent
                    } else if monitor.primary {
                        self.accent.gamma_multiply(0.55)
                    } else {
                        theme::border()
                    },
                ),
                StrokeKind::Inside,
            );

            let label = format!(
                "{} {}  -  {}",
                self.strings.display,
                monitor.ordinal,
                monitor.resolution()
            );
            painter.text(
                rect.center_bottom() + Vec2::new(0.0, 6.0),
                Align2::CENTER_TOP,
                label,
                FontId::proportional(11.0),
                if selected {
                    theme::text()
                } else {
                    theme::muted()
                },
            );

            // Contiguous display number (1..=N), matching the tab title.
            if monitor.ordinal > 0 {
                let badge = rect.left_top() + Vec2::new(17.0, 17.0);
                painter.circle_filled(
                    badge,
                    12.0,
                    if selected {
                        self.accent
                    } else {
                        self.accent.gamma_multiply(0.7)
                    },
                );
                painter.text(
                    badge,
                    Align2::CENTER_CENTER,
                    monitor.ordinal.to_string(),
                    FontId::proportional(12.0),
                    theme::contrast_on(self.accent),
                );
            }

            if monitor.primary {
                painter.text(
                    rect.right_top() + Vec2::new(-6.0, 6.0),
                    Align2::RIGHT_TOP,
                    self.strings.primary,
                    FontId::proportional(11.0),
                    self.accent,
                );
            }
        }

        // Clicking a screen on the map selects it too.
        let map_rects = self.monitor_map_rects.clone();
        let mut clicked: Option<String> = None;
        for (key, rect) in map_rects {
            let response = ui.interact(
                rect,
                egui::Id::new(("monitor-map", &key)),
                Sense::click(),
            );
            let title = monitors
                .iter()
                .find(|monitor| monitor.key == key)
                .map(|monitor| self.monitor_title(monitor))
                .unwrap_or_default();
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title.clone())
            });
            let response = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(title);
            if super::activated(ui, &response) {
                clicked = Some(key);
            }
        }
        if let Some(key) = clicked {
            self.selected_monitor = Some(key);
        }
    }

    /// The open menu of the selected screen: its status, actions, scaling mode
    /// and a horizontal carousel of library wallpapers to apply with one click.
    fn monitor_panel(&mut self, ui: &mut egui::Ui, monitor: &win::MonitorInfo) {
        let title = self.monitor_title(monitor);
        let name = monitor.label();
        egui::Frame::NONE
            .fill(theme::card())
            .stroke(Stroke::new(1.0_f32, theme::border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());

                // Header: identity on the left, actions horizontally to the
                // right of "Pantalla X".
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter().rect_filled(rect, 9, theme::card_hover());
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        theme::ICON_MONITOR,
                        FontId::new(17.0, egui::FontFamily::Name("icons".into())),
                        if monitor.primary {
                            self.accent
                        } else {
                            theme::muted()
                        },
                    );
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::heading(&title, 15.0));
                            if monitor.primary {
                                super::pill(ui, self.strings.primary, self.accent);
                            }
                        });
                        let info = format!(
                            "{}x{} @ {} dpi",
                            monitor.rect.width(),
                            monitor.rect.height(),
                            monitor.dpi
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(info).size(11.0).color(theme::muted()),
                            )
                            .truncate(),
                        )
                        .on_hover_text(name);
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(self.strings.stop_here).clicked() {
                            self.engine.stop_monitor(&monitor.key);
                            self.restore_original_for(&monitor.key, monitor);
                            if let Some(key) = self.cfg.assignment_key_for(monitor) {
                                self.cfg.clear_assignment(&key);
                            }
                            self.mark_dirty();
                        }
                        if ui.button(self.strings.choose_file).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter(
                                    "Wallpapers",
                                    &[
                                        "mp4", "webm", "mkv", "mov", "jpg", "jpeg",
                                        "png", "webp", "gif",
                                    ],
                                )
                                .pick_file()
                            {
                                self.apply_to_monitor(&path, monitor.key.clone());
                            }
                        }
                        if let Some(last) = self.cfg.last_applied.clone() {
                            if ui.button(self.strings.apply_here).clicked() {
                                self.apply_to_monitor(&last, monitor.key.clone());
                            }
                        }
                    });
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                // Horizontal library picker, right below the header.
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.strings.choose_wallpaper)
                            .size(12.0)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(format!("({})", self.items.len()))
                            .size(11.0)
                            .color(theme::muted()),
                    );
                });
                ui.add_space(6.0);
                self.wallpaper_strip(ui, monitor);

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(10.0);

                // Last row: current wallpaper + scaling mode.
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(self.strings.current_wallpaper)
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    let current = self.assignment_for_monitor(monitor).cloned();
                    match current {
                        Some(assignment) => {
                            ui.label(
                                RichText::new(
                                    assignment
                                        .path
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy(),
                                )
                                .size(11.5)
                                .color(theme::text()),
                            );
                            super::pill(
                                ui,
                                i18n::kind_label(assignment.kind, self.strings),
                                self.accent,
                            );
                        }
                        None => {
                            ui.label(
                                RichText::new(self.strings.none)
                                    .size(11.5)
                                    .color(theme::muted()),
                            );
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let strings = self.strings;
                        let previous = self
                            .monitor_scaling
                            .get(&monitor.key)
                            .copied()
                            .or_else(|| self.assignment_for_monitor(monitor).map(|a| a.scaling))
                            .unwrap_or(Scaling::Fill);
                        let mut scaling = previous;

                        egui::ComboBox::from_id_salt(("scaling", &monitor.key))
                            .selected_text(i18n::scaling_name(scaling, strings))
                            .width(110.0)
                            .show_ui(ui, |ui| {
                                for option in Scaling::all() {
                                    ui.selectable_value(
                                        &mut scaling,
                                        option,
                                        i18n::scaling_name(option, strings),
                                    );
                                }
                            });

                        ui.label(
                            RichText::new(strings.scaling)
                                .size(11.0)
                                .color(theme::muted()),
                        );

                        if scaling != previous {
                            self.monitor_scaling.insert(monitor.key.clone(), scaling);
                            let assignment_key = self.cfg.assignment_key_for(monitor);
                            if let Some(key) = assignment_key {
                                let image_path = self
                                    .cfg
                                    .assignments
                                    .get_mut(&key)
                                    .map(|assignment| {
                                        assignment.scaling = scaling;
                                        if assignment.kind == MediaKind::Image {
                                            Some(assignment.path.clone())
                                        } else {
                                            None
                                        }
                                    })
                                    .flatten();
                                // Static wallpapers live in Explorer, not mpv:
                                // re-apply the image so the new fit mode takes
                                // effect immediately.
                                if let Some(path) = image_path {
                                    let _ =
                                        crate::platform::static_wallpaper::set_wallpaper_for(
                                            monitor, None, &path, scaling,
                                        );
                                }
                            }
                            self.engine.set_scaling(&monitor.key, scaling);
                            self.mark_dirty();
                        }
                    });
                });
            });
    }

    fn wallpaper_strip(&mut self, ui: &mut egui::Ui, monitor: &win::MonitorInfo) {
        if self.items.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.strings.empty_library)
                        .size(12.0)
                        .color(theme::muted()),
                );
                if ui.button(self.strings.nav_library).clicked() {
                    self.nav = Nav::Library;
                }
            });
            return;
        }

        let total_width = self.items.len() as f32 * STRIP_PITCH;
        let mut apply_path = None;
        egui::ScrollArea::horizontal()
            .id_salt(("monitor-strip", &monitor.key))
            .auto_shrink([false, true])
            .show_viewport(ui, |ui, viewport| {
                let (content_rect, _) =
                    ui.allocate_exact_size(Vec2::new(total_width.max(1.0), STRIP_CARD_H), Sense::hover());
                let start = (viewport.min.x / STRIP_PITCH).floor().max(0.0) as usize;
                let end = ((viewport.max.x / STRIP_PITCH).ceil() as usize + 2)
                    .min(self.items.len());
                if start >= end {
                    return;
                }
                let items: Vec<scanner::MediaItem> = self.items[start..end].to_vec();

                for (offset, item) in items.iter().enumerate() {
                    let index = start + offset;
                    let card = Rect::from_min_size(
                        egui::pos2(
                            content_rect.left() + index as f32 * STRIP_PITCH,
                            content_rect.top(),
                        ),
                        Vec2::new(STRIP_CARD_W, STRIP_CARD_H),
                    );
                    self.request_thumb(item);
                    let applied = self
                        .assignment_for_monitor(monitor)
                        .is_some_and(|assignment| assignment.path == item.path);

                    let response = ui.interact(
                        card,
                        egui::Id::new(("monitor-strip-item", &monitor.key, &item.thumb_key)),
                        Sense::click(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::Button,
                            true,
                            applied,
                            item.name.clone(),
                        )
                    });
                    let hovered = response.hovered();
                    let focused = response.has_focus();
                    let painter = ui.painter();
                    painter.rect_filled(card, 11, theme::card());
                    if hovered {
                        painter.rect_filled(card, 11, theme::card_hover());
                    }

                    let image_rect = Rect::from_min_size(
                        card.min + Vec2::new(1.0, 1.0),
                        Vec2::new(STRIP_CARD_W - 2.0, STRIP_IMG_H),
                    );
                    if let Some(entry) = self.thumbs.get(&item.thumb_key) {
                        let uv = cover_uv(entry.aspect, image_rect);
                        paint_rounded_image(
                            painter,
                            entry.texture.id(),
                            image_rect,
                            uv,
                            Color32::WHITE,
                            9.0,
                        );
                    } else {
                        painter.rect_filled(image_rect, 9, theme::card_hover());
                        painter.text(
                            image_rect.center(),
                            Align2::CENTER_CENTER,
                            crate::i18n::kind_label(item.kind, self.strings),
                            FontId::proportional(11.0),
                            theme::muted(),
                        );
                    }

                    if applied {
                        painter.rect_stroke(
                            card,
                            11,
                            Stroke::new(2.0_f32, self.accent),
                            StrokeKind::Inside,
                        );
                        let check_center =
                            image_rect.right_top() + Vec2::new(-15.0, 15.0);
                        painter.circle_filled(check_center, 9.0, self.accent);
                        painter.text(
                            check_center,
                            Align2::CENTER_CENTER,
                            theme::ICON_CHECK,
                            FontId::new(
                                10.0,
                                egui::FontFamily::Name("icons".into()),
                            ),
                            theme::contrast_on(self.accent),
                        );
                    } else if hovered {
                        painter.rect_stroke(
                            card,
                            11,
                            Stroke::new(1.2_f32, self.accent),
                            StrokeKind::Inside,
                        );
                    }
                    if focused {
                        painter.rect_stroke(
                            card,
                            11,
                            Stroke::new(1.8_f32, theme::text()),
                            StrokeKind::Inside,
                        );
                    }

                    let name_font = FontId::proportional(11.5);
                    painter.text(
                        egui::pos2(card.left() + 5.0, image_rect.bottom() + 8.0),
                        Align2::LEFT_TOP,
                        truncate_to_width(
                            painter,
                            &item.name,
                            &name_font,
                            STRIP_CARD_W - 10.0,
                        ),
                        name_font,
                        theme::text(),
                    );

                    let response = response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(format!(
                            "{}\n{}",
                            item.name,
                            crate::util::human_size(item.size)
                        ));
                    if super::activated(ui, &response) {
                        apply_path = Some(item.path.clone());
                    }
                }
            });

        if let Some(path) = apply_path {
            self.apply_to_monitor(&path, monitor.key.clone());
        }
    }
}
