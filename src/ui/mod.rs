//! UI shell: sidebar, page routing, overlays.

pub mod about;
pub mod explore;
pub mod library;
pub mod monitors;
pub mod settings;
pub mod switcher;

use eframe::egui;
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, Vec2};

use crate::app::{AuraApp, Nav, ToastKind};
use crate::theme;

/// Keyboard activation (Enter/Space) for custom-painted clickable widgets.
pub fn activated(ui: &egui::Ui, response: &egui::Response) -> bool {
    response.clicked()
        || (response.has_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)))
}

fn handle_shortcuts(app: &mut AuraApp, ctx: &egui::Context) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let (ctrl, digits, cycle, find) = ctx.input(|i| {
        let ctrl = i.modifiers.ctrl || i.modifiers.command;
        (
            ctrl,
            [
                i.key_pressed(egui::Key::Num1),
                i.key_pressed(egui::Key::Num2),
                i.key_pressed(egui::Key::Num3),
                i.key_pressed(egui::Key::Num4),
                i.key_pressed(egui::Key::Num5),
            ],
            ctrl && i.key_pressed(egui::Key::Tab),
            ctrl && i.key_pressed(egui::Key::F),
        )
    });
    if !ctrl && !digits.iter().any(|&pressed| pressed) && !cycle && !find {
        return;
    }
    if ctrl {
        if digits[0] {
            app.nav = Nav::Library;
        } else if digits[1] {
            app.nav = Nav::Explore;
        } else if digits[2] {
            app.nav = Nav::Monitors;
        } else if digits[3] {
            app.nav = Nav::Settings;
        } else if digits[4] {
            app.nav = Nav::About;
        }
        if cycle {
            app.nav = match app.nav {
                Nav::Library => Nav::Explore,
                Nav::Explore => Nav::Monitors,
                Nav::Monitors => Nav::Settings,
                Nav::Settings => Nav::About,
                Nav::About => Nav::Library,
            };
        }
        if find {
            app.nav = Nav::Library;
            app.focus_search = true;
        }
    }
}

pub fn main_ui(app: &mut AuraApp, ctx: &egui::Context) {
    handle_shortcuts(app, ctx);
    title_bar(app, ctx);
    // Added before the side panel/central panel so it spans the full width.
    playback_bar(app, ctx);

    egui::SidePanel::left("aura-sidebar")
        .show_separator_line(false)
        .exact_width(244.0)
        .resizable(false)
        .frame(
            // The side panel shares the window background; its content sits in
            // a floating rounded card with an inner border (no full-height
            // straight-edge rectangular box).
            egui::Frame::NONE
                .fill(theme::bg())
                .inner_margin(egui::Margin::symmetric(12, 8)),
        )
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(theme::nav())
                .corner_radius(18)
                .inner_margin(egui::Margin::symmetric(16, 18))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(ui.available_height());
                    sidebar(app, ui);
                });
        });

    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(theme::bg())
                .inner_margin(egui::Margin::symmetric(26, 22)),
        )
        .show(ctx, |ui| {
            if !app.engine.mpv_available() {
                mpv_banner(app, ui);
            }
            match app.nav {
                Nav::Library => app.library_ui(ui),
                Nav::Explore => app.explore_ui(ui),
                Nav::Monitors => app.monitors_ui(ui),
                Nav::Settings => app.settings_ui(ui),
                Nav::About => app.about_ui(ui),
            }
        });

    card_overlays(app, ctx);
    playback_target_popup(app, ctx);
    toast(app, ctx);
    drop_overlay(app, ctx);
    resize_grip(ctx);
    resize_edges(ctx);
}

/// Styled dropdown row used by the card popovers (apply screen picker and
/// delete confirmation).
fn menu_row(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    selected: bool,
    danger: bool,
) -> bool {
    let accent = ui.visuals().hyperlink_color;
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 8, accent.gamma_multiply(0.13));
    } else if selected {
        painter.rect_filled(rect, 8, accent.gamma_multiply(0.08));
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            8,
            Stroke::new(1.5_f32, accent),
            egui::StrokeKind::Inside,
        );
    }
    let icon_color = if danger {
        theme::danger()
    } else if selected {
        accent
    } else {
        theme::muted()
    };
    painter.text(
        egui::pos2(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        icon,
        FontId::new(15.0, egui::FontFamily::Name("icons".into())),
        icon_color,
    );
    let label_font = FontId::proportional(12.0);
    let label_color = if danger {
        theme::danger()
    } else {
        theme::text()
    };
    let text = crate::ui::library::truncate_to_width(
        painter,
        label,
        &label_font,
        (rect.width() - 58.0).max(40.0),
    );
    painter.text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        label_font,
        label_color,
    );
    if selected {
        painter.text(
            egui::pos2(rect.right() - 14.0, rect.center().y),
            Align2::CENTER_CENTER,
            theme::ICON_CHECK,
            FontId::new(12.0, egui::FontFamily::Name("icons".into())),
            accent,
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    activated(ui, &response)
}

/// Draws the Apply-screen dropdown and the delete confirmation popover above
/// the page content, styled with the same palette, radii and shadows as the
/// rest of Aura.
fn card_overlays(app: &mut AuraApp, ctx: &egui::Context) {
    let screen = ctx.screen_rect();

    if let Some(menu) = app.apply_menu.clone() {
        let width = 264.0;
        let rows = 1 + app.monitors.len();
        let height = 42.0 + rows as f32 * 32.0 + app.monitors.len().min(1) as f32 * 4.0 + 14.0;
        let mut pos = egui::pos2(menu.anchor.left(), menu.anchor.bottom() + 6.0);
        if pos.y + height > screen.bottom() - 8.0 {
            pos.y = (menu.anchor.top() - height - 6.0).max(screen.top() + 8.0);
        }
        if pos.x + width > screen.right() - 8.0 {
            pos.x = screen.right() - width - 8.0;
        }
        pos.x = pos.x.max(screen.left() + 8.0);
        pos.y = pos.y.max(screen.top() + 8.0);

        let all_selected = !app.monitors.is_empty()
            && app.monitors.iter().all(|monitor| {
                app.assignment_for_monitor(monitor)
                    .is_some_and(|assignment| assignment.path == menu.path)
            });

        let mut chosen: Option<Option<String>> = None;
        let area = egui::Area::new(egui::Id::new("aura-apply-menu"))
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
                            RichText::new(app.strings.apply_to)
                                .size(11.0)
                                .color(theme::muted()),
                        );
                        ui.add_space(4.0);
                        if menu_row(
                            ui,
                            theme::ICON_MONITOR,
                            app.strings.all_screens,
                            all_selected,
                            false,
                        ) {
                            chosen = Some(None);
                        }
                        if !app.monitors.is_empty() {
                            ui.add_space(4.0);
                        }
                        for monitor in app.monitors.clone() {
                            let selected = app
                                .assignment_for_monitor(&monitor)
                                .is_some_and(|assignment| assignment.path == menu.path);
                            let label = app.monitor_menu_label(&monitor);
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
        let clicked_inside = pointer.is_some_and(|p| {
            area_rect.contains(p) || menu.anchor.expand(4.0).contains(p)
        });
        let outside_click = ctx.input(|i| i.pointer.any_click()) && !clicked_inside;
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if let Some(target) = chosen {
            app.apply_menu = None;
            match menu.remote {
                Some(remote) => {
                    if menu.path.is_file() {
                        app.apply_media(&menu.path, target);
                    } else {
                        app.download_remote_to(remote, true, target);
                    }
                }
                None => app.apply_media(&menu.path, target),
            }
        } else if outside_click || escape {
            app.apply_menu = None;
        }
    }

    if let Some(confirm) = app.delete_confirm.clone() {
        let width = 304.0;
        let height = 118.0;
        let mut pos = egui::pos2(confirm.anchor.left() - 8.0, confirm.anchor.bottom() + 6.0);
        if pos.y + height > screen.bottom() - 8.0 {
            pos.y = (confirm.anchor.top() - height - 6.0).max(screen.top() + 8.0);
        }
        if pos.x + width > screen.right() - 8.0 {
            pos.x = screen.right() - width - 8.0;
        }
        pos.x = pos.x.max(screen.left() + 8.0);
        pos.y = pos.y.max(screen.top() + 8.0);

        let mut confirm_delete = false;
        let mut cancel = false;
        let area = egui::Area::new(egui::Id::new("aura-delete-confirm"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme::palette().panel)
                    .stroke(Stroke::new(1.0_f32, theme::danger().gamma_multiply(0.65)))
                    .corner_radius(12)
                    .inner_margin(egui::Margin::same(14))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(150),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        ui.horizontal(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                            let painter = ui.painter();
                            painter.circle_filled(
                                icon_rect.center(),
                                16.0,
                                theme::danger().gamma_multiply(0.18),
                            );
                            painter.text(
                                icon_rect.center(),
                                Align2::CENTER_CENTER,
                                theme::ICON_DELETE,
                                FontId::new(14.0, egui::FontFamily::Name("icons".into())),
                                theme::danger(),
                            );
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(app.strings.delete_file_confirm)
                                        .size(12.5)
                                        .strong()
                                        .color(theme::text()),
                                );
                                ui.label(
                                    RichText::new(crate::ui::library::truncate(
                                        &confirm.name,
                                        32,
                                    ))
                                    .size(11.0)
                                    .color(theme::muted()),
                                );
                            });
                        });
                        ui.add_space(12.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let delete_button = egui::Button::new(
                                RichText::new(app.strings.delete)
                                    .color(Color32::WHITE)
                                    .strong(),
                            )
                            .fill(theme::danger())
                            .stroke(Stroke::NONE)
                            .corner_radius(8)
                            .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(delete_button).clicked() {
                                confirm_delete = true;
                            }
                            if ui.button(app.strings.cancel).clicked() {
                                cancel = true;
                            }
                        });
                    });
            });

        let area_rect = area.response.rect;
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let clicked_inside = pointer.is_some_and(|p| {
            area_rect.contains(p) || confirm.anchor.expand(4.0).contains(p)
        });
        let outside_click = ctx.input(|i| i.pointer.any_click()) && !clicked_inside;
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if confirm_delete {
            app.delete_confirm = None;
            app.delete_media(&confirm.path);
        } else if cancel || outside_click || escape {
            app.delete_confirm = None;
        }
    }
}

/// Styled dropdown for choosing which screen the playback bar controls act
/// on. Opens upward above the selector pill and closes on outside click/Esc.
fn playback_target_popup(app: &mut AuraApp, ctx: &egui::Context) {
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

fn title_bar(app: &mut AuraApp, ctx: &egui::Context) {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));

    egui::TopBottomPanel::top("aura-titlebar")
        .show_separator_line(false)
        .exact_height(38.0)
        .frame(egui::Frame::NONE.fill(theme::bg()))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let drag = ui.interact(
                rect,
                egui::Id::new("aura-titlebar-drag"),
                Sense::click_and_drag(),
            );
            if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }

            let painter = ui.painter();
            let logo = egui::pos2(rect.left() + 20.0, rect.center().y);
            painter.circle_filled(logo, 9.0, app.accent);
            painter.text(
                logo + Vec2::new(1.0, 0.0),
                Align2::CENTER_CENTER,
                theme::ICON_PLAY,
                FontId::new(9.0, egui::FontFamily::Name("icons".into())),
                theme::contrast_on(app.accent),
            );
            painter.text(
                egui::pos2(rect.left() + 38.0, rect.center().y),
                Align2::LEFT_CENTER,
                app.strings.app_name,
                FontId::proportional(12.5),
                theme::text(),
            );

            let width = 46.0;
            let height = rect.height();
            let close = egui::Rect::from_min_size(
                egui::pos2(rect.right() - width, rect.top()),
                egui::vec2(width, height),
            );
            let maximize = close.translate(egui::vec2(-width, 0.0));
            let minimize = maximize.translate(egui::vec2(-width, 0.0));

            window_button(
                ui,
                minimize,
                "minimize",
                theme::ICON_MINIMIZE,
                app.strings.window_minimize,
                false,
                || ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            );
            window_button(
                ui,
                maximize,
                "maximize",
                if maximized {
                    theme::ICON_RESTORE
                } else {
                    theme::ICON_MAXIMIZE
                },
                if maximized {
                    app.strings.window_restore
                } else {
                    app.strings.window_maximize
                },
                false,
                || ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
            );
            window_button(
                ui,
                close,
                "close",
                theme::ICON_CLOSE,
                app.strings.close,
                true,
                || ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            );
        });
}

fn window_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: &'static str,
    icon: &str,
    label: &str,
    danger: bool,
    action: impl FnOnce(),
) {
    let hit = rect.shrink2(Vec2::new(1.0, 4.0));
    let response = ui.interact(
        hit,
        egui::Id::new(("aura-window-button", id)),
        Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
    });
    let hovered = response.hovered();
    let fill = if hovered {
        if danger {
            Color32::from_rgb(196, 43, 28)
        } else {
            theme::card_hover()
        }
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(hit, 6, fill);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            hit,
            6,
            Stroke::new(1.5_f32, theme::text()),
            egui::StrokeKind::Inside,
        );
    }
    let color = if hovered && danger {
        Color32::WHITE
    } else {
        theme::text()
    };
    ui.painter().text(
        hit.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::new(11.0, egui::FontFamily::Name("icons".into())),
        color,
    );
    let response = response.on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand);
    if activated(ui, &response) {
        action();
    }
}

fn resize_grip(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("aura-resize-grip"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.right_bottom() - Vec2::splat(20.0))
        .show(ctx, |ui| {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::splat(18.0), Sense::drag());
            if response.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(
                    egui::ResizeDirection::SouthEast,
                ));
            }
            response.on_hover_cursor(egui::CursorIcon::ResizeNwSe);

            let painter = ui.painter();
            for index in 0..3 {
                let offset = 4.0 + index as f32 * 4.0;
                painter.line_segment(
                    [
                        egui::pos2(rect.right() - offset, rect.bottom() - 2.0),
                        egui::pos2(rect.right() - 2.0, rect.bottom() - offset),
                    ],
                    Stroke::new(1.0_f32, theme::muted().gamma_multiply(0.55)),
                );
            }
        });
}

/// Invisible resize strips along every border and corner of the borderless
/// window so it can be resized from anywhere, not just the bottom-right grip.
fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    use egui::CursorIcon;
    use egui::ResizeDirection;
    const T: f32 = 6.0;
    const C: f32 = 12.0;
    let s = ctx.screen_rect();
    let edges: [(&'static str, egui::Rect, ResizeDirection, CursorIcon); 8] = [
        (
            "w",
            egui::Rect::from_min_max(egui::pos2(s.left(), s.top() + C), egui::pos2(s.left() + T, s.bottom() - C)),
            ResizeDirection::West,
            CursorIcon::ResizeWest,
        ),
        (
            "e",
            egui::Rect::from_min_max(egui::pos2(s.right() - T, s.top() + C), egui::pos2(s.right(), s.bottom() - C)),
            ResizeDirection::East,
            CursorIcon::ResizeEast,
        ),
        (
            "s",
            egui::Rect::from_min_max(egui::pos2(s.left() + C, s.bottom() - T), egui::pos2(s.right() - C, s.bottom())),
            ResizeDirection::South,
            CursorIcon::ResizeSouth,
        ),
        (
            "n",
            egui::Rect::from_min_max(egui::pos2(s.left() + C, s.top()), egui::pos2(s.right() - C, s.top() + T)),
            ResizeDirection::North,
            CursorIcon::ResizeNorth,
        ),
        (
            "nw",
            egui::Rect::from_min_size(s.left_top(), Vec2::splat(C)),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNorthWest,
        ),
        (
            "ne",
            egui::Rect::from_min_size(egui::pos2(s.right() - C, s.top()), Vec2::splat(C)),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNorthEast,
        ),
        (
            "sw",
            egui::Rect::from_min_size(egui::pos2(s.left(), s.bottom() - C), Vec2::splat(C)),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeSouthWest,
        ),
        (
            "se",
            egui::Rect::from_min_size(egui::pos2(s.right() - C, s.bottom() - C), Vec2::splat(C)),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeSouthEast,
        ),
    ];
    for (id, rect, direction, cursor) in edges {
        egui::Area::new(egui::Id::new(("aura-resize-edge", id)))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(rect.size(), Sense::drag());
                if response.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
                }
                response.on_hover_cursor(cursor);
            });
    }
}

fn sidebar(app: &mut AuraApp, ui: &mut egui::Ui) {
    // Logo
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
        let center = rect.center();
        ui.painter().circle_filled(
            center,
            19.0,
            app.accent.gamma_multiply(0.9),
        );
        ui.painter()
            .circle_filled(center, 14.0, theme::palette().bg);
        let icon_pos = center + Vec2::new(1.0, 0.0);
        ui.painter().text(
            icon_pos,
            Align2::CENTER_CENTER,
            theme::ICON_PLAY,
            FontId::new(15.0, egui::FontFamily::Name("icons".into())),
            app.accent,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(theme::heading(app.strings.app_name, 18.0));
            ui.label(
                RichText::new(app.strings.tagline)
                    .size(11.0)
                    .color(theme::muted()),
            );
        });
    });

    ui.add_space(26.0);

    nav_item(app, ui, Nav::Library, theme::ICON_PICTURES, app.strings.nav_library);
    nav_item(app, ui, Nav::Explore, theme::ICON_GLOBE, app.strings.nav_explore);
    nav_item(app, ui, Nav::Monitors, theme::ICON_MONITOR, app.strings.nav_monitors);
    nav_item(app, ui, Nav::Settings, theme::ICON_SETTINGS, app.strings.nav_settings);
    nav_item(app, ui, Nav::About, theme::ICON_INFO, app.strings.nav_about);

    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.add_space(2.0);
        ui.label(
            RichText::new(format!("v{} - GPL-3.0", env!("CARGO_PKG_VERSION")))
                .size(11.0)
                .color(theme::muted()),
        );
    });
}

/// Full-width bottom playback bar. It uses opaque palette surfaces (not the
/// translucent window fills) so its text and controls stay crisp over any
/// wallpaper behind the window.
fn playback_bar(app: &mut AuraApp, ctx: &egui::Context) {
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

fn nav_item(app: &mut AuraApp, ui: &mut egui::Ui, nav: Nav, icon: &str, label: &str) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
    let selected = app.nav == nav;
    if selected {
        ui.painter()
            .rect_filled(rect, 10, app.accent.gamma_multiply(0.16));
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            2,
            app.accent,
        );
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 10, theme::card_hover());
    }

    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, label)
    });
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            10,
            Stroke::new(1.5_f32, app.accent),
            egui::StrokeKind::Inside,
        );
    }
    let color = if selected { theme::text() } else { theme::muted() };
    let icon_color = if selected { app.accent } else { theme::muted() };
    ui.painter().text(
        rect.left_center() + Vec2::new(16.0, 0.0),
        Align2::LEFT_CENTER,
        icon,
        FontId::new(16.0, egui::FontFamily::Name("icons".into())),
        icon_color,
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(44.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        color,
    );

    let activated = activated(ui, &response);
    if activated {
        app.nav = nav;
    }
    if response.hovered() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(color.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.55)))
        .corner_radius(20)
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(color));
        });
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let accent = ui.visuals().hyperlink_color;
    let text_color = theme::contrast_on(accent);
    ui.add(
        egui::Button::new(RichText::new(text).color(text_color).strong())
            .fill(accent)
            .stroke(Stroke::NONE)
            .corner_radius(9)
            .min_size(Vec2::new(0.0, 32.0)),
    )
}

fn mpv_banner(app: &mut AuraApp, ui: &mut egui::Ui) {
    egui::Frame::NONE
        .fill(theme::card())
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(214, 170, 70)))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::icon(theme::ICON_INFO).color(Color32::from_rgb(240, 190, 90)));
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(app.strings.mpv_not_found)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(app.strings.mpv_not_found_hint)
                            .size(11.5)
                            .color(theme::muted()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.installing {
                        ui.add(
                            egui::ProgressBar::new(if app.install_progress.1 > 0 {
                                app.install_progress.0 as f32 / app.install_progress.1 as f32
                            } else {
                                0.0
                            })
                            .desired_width(120.0)
                            .text(app.strings.downloading_mpv),
                        );
                    } else if primary_button(ui, app.strings.download_mpv).clicked() {
                        app.start_mpv_install();
                    }
                    if ui.button(app.strings.browse).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("mpv", &["exe"])
                            .pick_file()
                        {
                            app.cfg.mpv_path = Some(path);
                            app.engine.refresh_mpv(app.cfg.mpv_path.clone());
                            app.mpv_version = app
                                .engine
                                .mpv_path()
                                .and_then(crate::engine::mpv::version);
                            app.mark_dirty();
                        }
                    }
                });
            });
        });
    ui.add_space(12.0);
}

fn toast(app: &mut AuraApp, ctx: &egui::Context) {
    let Some(toast) = app.toasts.front() else {
        return;
    };
    let color = match toast.kind {
        ToastKind::Info => app.accent,
        ToastKind::Error => theme::danger(),
    };
    let text = toast.text.clone();
    let mut dismiss = false;
    egui::Area::new(egui::Id::new("aura-toast"))
        .anchor(Align2::CENTER_BOTTOM, [0.0, -26.0])
        .interactable(true)
        .show(ctx, |ui| {
            let response = egui::Frame::NONE
                .fill(theme::card())
                .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.7)))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(16, 10))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(120),
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.0, color);
                        ui.label(RichText::new(&text).size(13.0).color(theme::text()));
                        ui.label(
                            RichText::new(theme::ICON_CLOSE)
                                .font(FontId::new(10.0, egui::FontFamily::Name("icons".into())))
                                .color(theme::muted()),
                        );
                    });
                })
                .response;
            let clickable = response
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(app.strings.close);
            if clickable.clicked() {
                dismiss = true;
            }
        });
    if dismiss {
        app.toasts.pop_front();
        if let Some(next) = app.toasts.front_mut() {
            next.until = std::time::Instant::now() + next.duration;
        }
    }
}

fn drop_overlay(app: &AuraApp, ctx: &egui::Context) {
    let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
    if !hovering {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("aura-drop"),
    ));
    let screen = ctx.screen_rect();
    painter.rect_filled(screen, 0, Color32::from_black_alpha(170));
    painter.rect_stroke(
        screen.shrink(40.0),
        16,
        Stroke::new(2.0_f32, app.accent),
        egui::StrokeKind::Inside,
    );
    painter.text(
        screen.center(),
        Align2::CENTER_CENTER,
        app.strings.drop_to_apply,
        FontId::proportional(24.0),
        Color32::WHITE,
    );
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(theme::heading(title, 25.0));
            ui.label(RichText::new(subtitle).size(12.0).color(theme::muted()));
        });
    });
    ui.add_space(16.0);
}

pub fn section_card<R>(
    ui: &mut egui::Ui,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Frame::NONE
        .fill(theme::card())
        .stroke(Stroke::new(1.0_f32, theme::border()))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::heading(title, 14.5));
            ui.add_space(10.0);
            add_contents(ui)
        })
        .inner
}
