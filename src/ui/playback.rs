//! Bottom playback bar, transport controls and playback target selector.

use eframe::egui;
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, Vec2};

use crate::app::AuraApp;
use crate::theme;

use super::menu_row;

/// Styled dropdown for choosing which screen the playback bar controls act
/// on. Opens upward above the selector pill and closes on outside click/Esc.
pub(super) fn playback_target_popup(app: &mut AuraApp, ctx: &egui::Context) {
    if !app.playback_target_open {
        return;
    }
    let screen = ctx.screen_rect();
    let width = 252.0;
    let option_count = 1 + app.monitors.len();
    let height = 40.0 + option_count as f32 * 32.0 + 14.0;
    let anchor = app.playback_target_anchor;
    let mut pos = egui::pos2(anchor.left(), anchor.top() - height - 8.0);
    if pos.y < screen.top() + 8.0 {
        pos.y = anchor.bottom() + 8.0;
    }
    if pos.x + width > screen.right() - 8.0 {
        pos.x = screen.right() - width - 8.0;
    }
    pos.x = pos.x.max(screen.left() + 8.0);

    let mut chosen: Option<Option<String>> = None;
    let area = egui::Area::new(egui::Id::new("aura-playback-target-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme::palette().panel)
                .stroke(Stroke::new(1.0_f32, theme::border()))
                .corner_radius(12)
                .inner_margin(egui::Margin::same(10))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                })
                .show(ui, |ui| {
                    ui.set_width(width - 20.0);
                    ui.label(
                        RichText::new(app.strings.playback_target)
                            .size(11.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(4.0);
                    if menu_row(
                        ui,
                        theme::ICON_MONITOR,
                        app.strings.all_screens,
                        app.playback_target.is_none(),
                        false,
                    ) {
                        chosen = Some(None);
                    }
                    for monitor in app.monitors.clone() {
                        let selected = app.playback_target.as_deref()
                            == Some(monitor.key.as_str());
                        let label = format!(
                            "{}  -  {}",
                            app.monitor_title(&monitor),
                            monitor.resolution()
                        );
                        if menu_row(
                            ui,
                            theme::ICON_MONITOR,
                            &label,
                            selected,
                            false,
                        ) {
                            chosen = Some(Some(monitor.key.clone()));
                        }
                    }
                });
        });

    let area_rect = area.response.rect;
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let inside = pointer.is_some_and(|p| {
        area_rect.contains(p) || anchor.expand(4.0).contains(p)
    });
    let outside_click = ctx.input(|i| i.pointer.any_click()) && !inside;
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if let Some(target) = chosen {
        app.playback_target = target;
        app.playback_target_open = false;
    } else if outside_click || escape {
        app.playback_target_open = false;
    }
}

/// Full-width bottom playback bar. It uses opaque palette surfaces (not the
/// translucent window fills) so its text and controls stay crisp over any
/// wallpaper behind the window.
pub(super) fn playback_bar(app: &mut AuraApp, ctx: &egui::Context) {
    if app
        .playback_target
        .as_ref()
        .is_some_and(|key| !app.monitors.iter().any(|monitor| &monitor.key == key))
    {
        app.playback_target = None;
        app.playback_target_open = false;
    }

    egui::TopBottomPanel::bottom("aura-playback")
        .show_separator_line(false)
        .frame(
            egui::Frame::NONE
                .fill(theme::bg())
                .inner_margin(egui::Margin::symmetric(12, 8)),
        )
        .show(ctx, |ui| {
            // Inverted scheme by default: accent bar surface + app primary
            // color for controls. The user can opt into independent colors
            // for the playback bar from Settings > Appearance.
            let (bar_bg, button_fill) = if app.cfg.playback_custom {
                (
                    app.cfg
                        .playback_bg
                        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                        .unwrap_or(app.accent),
                    app.cfg
                        .playback_button
                        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                        .unwrap_or(theme::palette().bg),
                )
            } else {
                (app.accent, theme::palette().bg)
            };
            let fg = theme::contrast_on(bar_bg);
            let button_fg = theme::contrast_on(button_fill);
            egui::Frame::NONE
                .fill(bar_bg)
                .corner_radius(18)
                .inner_margin(egui::Margin::symmetric(18, 11))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 5],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(130),
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    playback_bar_content(
                        app,
                        ui,
                        bar_bg,
                        fg,
                        button_fill,
                        button_fg,
                    );
                });
        });
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Hover surface derived from a custom solid color (lift dark, deepen light).
fn hover_surface(color: Color32) -> Color32 {
    if theme::contrast_on(color) == Color32::WHITE {
        Color32::from_rgb(
            color.r().saturating_add(18),
            color.g().saturating_add(18),
            color.b().saturating_add(20),
        )
    } else {
        Color32::from_rgb(
            color.r().saturating_sub(12),
            color.g().saturating_sub(12),
            color.b().saturating_sub(10),
        )
    }
}

fn playback_bar_content(
    app: &mut AuraApp,
    ui: &mut egui::Ui,
    bar_bg: Color32,
    fg: Color32,
    button_fill: Color32,
    button_fg: Color32,
) {
    let target_monitor = app
        .playback_target
        .as_ref()
        .and_then(|key| app.monitors.iter().find(|m| &m.key == key).cloned());
    let paused = app.engine.is_paused_for(app.playback_target.as_deref());
    let running_entries = app.engine.running();
    let running_for_target = running_entries.iter().any(|(key, _, _)| {
        app.playback_target
            .as_ref()
            .is_none_or(|target| target == key)
    });
    let current_path = if let Some(monitor) = &target_monitor {
        app.assignment_for_monitor(monitor)
            .map(|assignment| assignment.path.clone())
    } else {
        app.cfg
            .last_applied
            .clone()
            .or_else(|| running_entries.first().map(|(_, path, _)| path.clone()))
    };
    let (status_text, status_color) = if running_for_target && paused {
        let env = app.engine.env();
        let by_environment = env.fullscreen || env.occluded || env.battery;
        let text = if by_environment {
            format!("{}: {}", app.strings.paused, app.pause_reason())
        } else {
            app.strings.paused.to_string()
        };
        (text, fg)
    } else if running_for_target {
        (app.strings.playing.to_string(), fg)
    } else {
        (app.strings.idle.to_string(), with_alpha(fg, 170))
    };

    let total_width = ui.available_width();
    // Controls are exactly 164 px wide (34 + 38 + 34 + 34 + 3 * 8). Keep them
    // centered when there is room, and reserve enough space for the right
    // cluster at the minimum window width.
    let controls_width = 164.0_f32;
    let right_needed = 396.0_f32;
    let half = ((total_width - controls_width) * 0.5).max(0.0);
    let left_width = if half >= right_needed {
        half
    } else {
        (total_width - controls_width - right_needed).max(200.0)
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Zone 1: current wallpaper name + state for the selected target.
        ui.allocate_ui_with_layout(
            Vec2::new(left_width, 44.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(left_width, 44.0));
                let (dot_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                ui.painter().circle_filled(dot_rect.center(), 4.5, status_color);
                if running_for_target {
                    ui.painter().circle_stroke(
                        dot_rect.center(),
                        7.0,
                        Stroke::new(1.0_f32, with_alpha(fg, 90)),
                    );
                }
                ui.add_space(8.0);
                let info_width = (left_width - 32.0).clamp(140.0, 360.0);
                ui.vertical(|ui| {
                    ui.set_width(info_width);
                    let (name, tooltip) = match &current_path {
                        Some(path) => (
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_string(),
                            path.display().to_string(),
                        ),
                        None => (app.strings.none.to_string(), String::new()),
                    };
                    let name = crate::ui::library::truncate(&name, 64);
                    ui.add(
                        egui::Label::new(
                            RichText::new(name)
                                .size(13.5)
                                .strong()
                                .color(fg),
                        )
                        .truncate(),
                    )
                    .on_hover_text(tooltip);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&status_text)
                                .size(11.0)
                                .color(status_color),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&status_text);
                });
            },
        );

        // Zone 2: transport controls for the selected screen target.
        ui.allocate_ui_with_layout(
            Vec2::new(controls_width, 44.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(controls_width, 44.0));
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                if transport_button(
                    ui,
                    34.0,
                    theme::ICON_PREV,
                    app.strings.prev,
                    false,
                    bar_bg,
                    fg,
                    button_fill,
                    button_fg,
                )
                .clicked()
                {
                    app.next_wallpaper_for(-1, app.playback_target.clone());
                }
                let pause_icon = if paused {
                    theme::ICON_PLAY
                } else {
                    theme::ICON_PAUSE
                };
                let pause_label = if paused {
                    app.strings.resume
                } else {
                    app.strings.pause
                };
                if transport_button(
                    ui,
                    38.0,
                    pause_icon,
                    pause_label,
                    true,
                    bar_bg,
                    fg,
                    button_fill,
                    button_fg,
                )
                .clicked()
                {
                    app.toggle_pause_for_target(app.playback_target.clone());
                }
                if transport_button(
                    ui,
                    34.0,
                    theme::ICON_NEXT,
                    app.strings.next,
                    false,
                    bar_bg,
                    fg,
                    button_fill,
                    button_fg,
                )
                .clicked()
                {
                    app.next_wallpaper_for(1, app.playback_target.clone());
                }
                if transport_button(
                    ui,
                    34.0,
                    theme::ICON_STOP,
                    app.strings.stop,
                    false,
                    bar_bg,
                    fg,
                    button_fill,
                    button_fg,
                )
                .clicked()
                {
                    app.stop_for_target(app.playback_target.clone());
                }
            },
        );

        // Zone 3: volume + screen target selector, right aligned.
        let right_width = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(right_width, 44.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(right_width, 44.0));
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    RichText::new(format!("{}%", app.cfg.volume))
                        .size(11.0)
                        .strong()
                        .color(fg),
                );
                let mut volume = app.cfg.volume;
                let volume_changed =
                    volume_slider(ui, &mut volume, app.strings.volume, fg);
                let muted = app.cfg.muted;
                let mute_icon = if muted {
                    theme::ICON_MUTE
                } else {
                    theme::ICON_VOLUME
                };
                if transport_button(
                    ui,
                    32.0,
                    mute_icon,
                    app.strings.mute,
                    false,
                    bar_bg,
                    fg,
                    button_fill,
                    button_fg,
                )
                .clicked()
                {
                    app.cfg.muted = !muted;
                    app.engine.set_muted(!muted);
                    app.mark_dirty();
                }
                if volume_changed {
                    app.cfg.volume = volume;
                    app.engine.set_volume(volume);
                    if volume > 0 && app.cfg.muted {
                        app.cfg.muted = false;
                        app.engine.set_muted(false);
                    }
                    app.mark_dirty();
                }
                ui.add_space(6.0);
                // Thin divider between the volume group and the screen pill.
                let (divider_rect, _) =
                    ui.allocate_exact_size(Vec2::new(2.0, 24.0), Sense::hover());
                ui.painter().line_segment(
                    [
                        egui::pos2(divider_rect.center().x, divider_rect.top()),
                        egui::pos2(divider_rect.center().x, divider_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, with_alpha(fg, 70)),
                );
                ui.add_space(6.0);
                let target_label = match &target_monitor {
                    Some(monitor) => app.monitor_title(monitor),
                    None => app.strings.all_screens.to_string(),
                };
                let response = target_button(
                    ui,
                    &target_label,
                    app.strings.playback_target,
                    fg,
                    button_fill,
                    button_fg,
                );
                if response.clicked() {
                    app.playback_target_open = !app.playback_target_open;
                    app.playback_target_anchor = response.rect;
                }
            },
        );
    });
}

/// Small custom volume slider designed for the accent-colored bar.
fn volume_slider(
    ui: &mut egui::Ui,
    volume: &mut u8,
    label: &str,
    fg: Color32,
) -> bool {
    let before = *volume;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(88.0, 26.0), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::slider(true, *volume as f64, label)
    });
    let track_left = rect.left() + 4.0;
    let track_right = rect.right() - 4.0;
    let track_width = track_right - track_left;

    if response.dragged() || response.clicked() {
        if let Some(pointer) = ui.input(|i| i.pointer.interact_pos()) {
            let t = ((pointer.x - track_left) / track_width).clamp(0.0, 1.0);
            *volume = (t * 100.0).round() as u8;
        }
    }
    if response.has_focus() {
        if ui.input(|i| {
            i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp)
        }) {
            *volume = (*volume).saturating_add(5).min(100);
        }
        if ui.input(|i| {
            i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown)
        }) {
            *volume = (*volume).saturating_sub(5);
        }
    }

    let painter = ui.painter();
    let cy = rect.center().y;
    let track_rect = egui::Rect::from_min_max(
        egui::pos2(track_left, cy - 2.5),
        egui::pos2(track_right, cy + 2.5),
    );
    painter.rect_filled(track_rect, 2, with_alpha(fg, 70));
    let fraction = *volume as f32 / 100.0;
    if fraction > 0.0 {
        let fill_rect = egui::Rect::from_min_max(
            egui::pos2(track_left, cy - 2.5),
            egui::pos2(track_left + track_width * fraction, cy + 2.5),
        );
        painter.rect_filled(fill_rect, 2, fg);
    }
    let knob = egui::pos2(track_left + track_width * fraction, cy);
    let knob_radius = if response.hovered() || response.dragged() {
        7.0
    } else {
        6.0
    };
    painter.circle_filled(knob, knob_radius, fg);
    painter.circle_stroke(
        knob,
        knob_radius + 1.2,
        Stroke::new(1.0_f32, with_alpha(fg, 90)),
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            8,
            Stroke::new(1.2_f32, fg),
            egui::StrokeKind::Inside,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    *volume != before
}

#[allow(clippy::too_many_arguments)]
fn transport_button(
    ui: &mut egui::Ui,
    size: f32,
    icon: &str,
    tooltip: &str,
    primary: bool,
    bar_bg: Color32,
    bar_fg: Color32,
    button_fill: Color32,
    button_fg: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip)
    });
    let hovered = response.hovered();
    let focused = response.has_focus();
    let painter = ui.painter();
    // Primary play/pause is a bright contrasting tile with the bar color as
    // glyph; fall back to dark ink if the bar color is too light on white.
    let primary_ink = if theme::contrast_ratio(Color32::WHITE, bar_bg) >= 3.0 {
        bar_bg
    } else {
        Color32::from_rgb(14, 16, 22)
    };
    let fill = if primary {
        Color32::WHITE
    } else if hovered {
        hover_surface(button_fill)
    } else {
        button_fill
    };
    painter.rect_filled(rect, 11, fill);
    if primary {
        if hovered {
            painter.rect_stroke(
                rect,
                11,
                Stroke::new(2.0_f32, with_alpha(primary_ink, 130)),
                egui::StrokeKind::Inside,
            );
        }
    } else if hovered {
        painter.rect_stroke(
            rect,
            11,
            Stroke::new(1.2_f32, with_alpha(button_fg, 130)),
            egui::StrokeKind::Inside,
        );
    } else {
        painter.rect_stroke(
            rect,
            11,
            Stroke::new(1.0_f32, with_alpha(button_fg, 55)),
            egui::StrokeKind::Inside,
        );
    }
    if focused {
        painter.rect_stroke(
            rect,
            11,
            Stroke::new(
                1.6_f32,
                if primary { primary_ink } else { bar_fg },
            ),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::new(
            if primary { 16.0 } else { 14.0 },
            egui::FontFamily::Name("icons".into()),
        ),
        if primary { primary_ink } else { button_fg },
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

fn target_button(
    ui: &mut egui::Ui,
    label: &str,
    tooltip: &str,
    bar_fg: Color32,
    button_fill: Color32,
    button_fg: Color32,
) -> egui::Response {
    let font = FontId::proportional(12.0);
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let width = (12.0 + 15.0 + 7.0 + text_width + 8.0 + 10.0 + 12.0 + 4.0).max(120.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
    });
    let hovered = response.hovered();
    let focused = response.has_focus();
    let painter = ui.painter();
    let fill = if hovered {
        hover_surface(button_fill)
    } else {
        button_fill
    };
    painter.rect_filled(rect, 17, fill);
    painter.rect_stroke(
        rect,
        17,
        Stroke::new(
            1.0_f32,
            if hovered {
                with_alpha(bar_fg, 140)
            } else {
                with_alpha(bar_fg, 80)
            },
        ),
        egui::StrokeKind::Inside,
    );
    if focused {
        painter.rect_stroke(
            rect,
            17,
            Stroke::new(1.6_f32, bar_fg),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        theme::ICON_MONITOR,
        FontId::new(14.0, egui::FontFamily::Name("icons".into())),
        with_alpha(button_fg, 200),
    );
    let text = crate::ui::library::truncate_to_width(
        painter,
        label,
        &font,
        (rect.width() - 62.0).max(40.0),
    );
    painter.text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        button_fg,
    );
    painter.text(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        Align2::CENTER_CENTER,
        theme::ICON_CHEVRON_DOWN,
        FontId::new(10.0, egui::FontFamily::Name("icons".into())),
        with_alpha(button_fg, 200),
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}
