//! UI shell: sidebar, page routing, overlays.

pub mod about;
pub mod card;
pub mod explore;
pub mod library;
pub mod monitors;
pub mod playback;
pub mod settings;
pub mod switcher;

use eframe::egui;
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, Vec2};

use crate::app::{AuraApp, Nav, ToastKind};
use crate::theme;

use playback::{playback_bar, playback_target_popup};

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
pub(super) fn menu_row(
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
