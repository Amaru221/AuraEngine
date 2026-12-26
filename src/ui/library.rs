//! Local library page and shared media card renderer.

use std::path::Path;

use eframe::egui;
use egui::{
    Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::{
    ApplyMenuState, AuraApp, DeleteConfirmState, Filter, SortOrder,
};
use crate::config::MediaKind;
use crate::proxy::ProxyUiState;
use crate::scanner::MediaItem;
use crate::theme;
use crate::ui::page_header;

const CARD_W: f32 = 236.0;
const CARD_H: f32 = 150.0;
const CARD_TEXT_H: f32 = 46.0;
const GAP: f32 = 14.0;
const CARD_RADIUS: f32 = 12.0;
const IMAGE_RADIUS: f32 = 11.0;

impl AuraApp {
    pub fn library_ui(&mut self, ui: &mut egui::Ui) {
        page_header(ui, self.strings.library_title, self.strings.library_subtitle);

        self.library_toolbar(ui);
        ui.add_space(12.0);

        let indices = self.filtered_indices();
        let count = indices.len();

        if self.scanning && count == 0 {
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(self.strings.scanning).color(theme::muted()));
                });
            });
            ui.add_space(18.0);
            skeleton_cards(ui);
            return;
        }

        if count == 0 {
            self.library_empty(ui);
            return;
        }

        let total = self.items.len();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{count} {}", self.strings.items))
                    .size(11.5)
                    .color(theme::muted()),
            );
            if count != total {
                ui.label(
                    RichText::new(format!("/ {total}"))
                        .size(11.5)
                        .color(theme::muted()),
                );
            }
            if self.scanning {
                ui.spinner();
            }
        });
        ui.add_space(8.0);

        let available = ui.available_width();
        let columns = (((available + GAP) / (CARD_W + GAP)).floor() as usize).max(1);
        let row_height = CARD_H + CARD_TEXT_H + GAP;
        let rows = count.div_ceil(columns);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, row_height, rows, |ui, row_range| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                for row in row_range {
                    ui.horizontal(|ui| {
                        for column in 0..columns {
                            let index = row * columns + column;
                            let Some(&item_index) = indices.get(index) else {
                                break;
                            };
                            // Clone only the cards that are actually visible.
                            let item = self.items[item_index].clone();
                            self.library_card(ui, &item);
                        }
                    });
                }
            });
    }

    fn library_toolbar(&mut self, ui: &mut egui::Ui) {
        // Two responsive rows: the wrapped search + filters never collide with
        // the sort/folder controls at the minimum window width.
        ui.horizontal_wrapped(|ui| {
            egui::Frame::NONE
                .fill(theme::card())
                .stroke(Stroke::new(1.0_f32, theme::border()))
                .corner_radius(9)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::icon(theme::ICON_SEARCH).color(theme::muted()));
                        let focus = std::mem::take(&mut self.focus_search);
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut self.query)
                                .id_salt("library-search")
                                .hint_text(self.strings.search)
                                .desired_width(200.0)
                                .frame(false),
                        );
                        if focus {
                            response.request_focus();
                        }
                        if response.changed() {
                            self.invalidate_filter();
                        }
                        if !self.query.is_empty()
                            && ui
                                .add(egui::Button::new(theme::icon(theme::ICON_CLOSE)).frame(false))
                                .on_hover_text(self.strings.close)
                                .clicked()
                        {
                            self.query.clear();
                            self.invalidate_filter();
                        }
                    });
                });

            ui.add_space(4.0);
            filter_chip(ui, self, Filter::All, self.strings.filter_all);
            filter_chip(ui, self, Filter::Live, self.strings.filter_live);
            filter_chip(ui, self, Filter::Images, self.strings.filter_images);
            filter_chip(ui, self, Filter::Favorites, self.strings.filter_favorites);
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.strings.sort_by)
                    .size(11.0)
                    .color(theme::muted()),
            );
            let previous_sort = self.sort;
            egui::ComboBox::from_id_salt("library-sort")
                .selected_text(match self.sort {
                    SortOrder::Recent => self.strings.sort_recent,
                    SortOrder::Name => self.strings.sort_name,
                    SortOrder::Size => self.strings.sort_size,
                })
                .width(104.0)
                .show_ui(ui, |ui| {
                    for option in SortOrder::all() {
                        let label = match option {
                            SortOrder::Recent => self.strings.sort_recent,
                            SortOrder::Name => self.strings.sort_name,
                            SortOrder::Size => self.strings.sort_size,
                        };
                        ui.selectable_value(&mut self.sort, option, label);
                    }
                });
            if self.sort != previous_sort {
                self.invalidate_filter();
            }

            let mut folders: Vec<String> = self
                .items
                .iter()
                .map(|item| item.folder.clone())
                .filter(|folder| !folder.is_empty())
                .collect();
            folders.sort_by_key(|folder| folder.to_lowercase());
            folders.dedup();
            if self
                .folder_filter
                .as_ref()
                .is_some_and(|selected| !folders.contains(selected))
            {
                self.folder_filter = None;
                self.invalidate_filter();
            }
            if !folders.is_empty() {
                ui.add_space(6.0);
                let previous = self.folder_filter.clone();
                egui::ComboBox::from_id_salt("library-folder")
                    .selected_text(
                        self.folder_filter
                            .as_deref()
                            .unwrap_or(self.strings.all_folders),
                    )
                    .width(140.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.folder_filter,
                            None,
                            self.strings.all_folders,
                        );
                        for folder in &folders {
                            ui.selectable_value(
                                &mut self.folder_filter,
                                Some(folder.clone()),
                                folder,
                            );
                        }
                    });
                if self.folder_filter != previous {
                    self.invalidate_filter();
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(self.strings.rescan).clicked() {
                    self.rescan();
                }
                if ui.button(self.strings.add_folder).clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.cfg.add_library_dir(folder);
                        self.mark_dirty();
                        self.rescan();
                        self.info(self.strings.toast_folder_added);
                    }
                }
            });
        });

        if !self.selection.is_empty() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        self.selection.len(),
                        self.strings.selected_label
                    ))
                    .size(11.5)
                    .color(self.accent),
                );
                if ui.button(self.strings.favorite).clicked() {
                    let paths: Vec<_> = self.selection.iter().cloned().collect();
                    let mut changed = false;
                    for path in paths {
                        if !self.favorites.contains(&path) {
                            self.toggle_favorite(&path);
                            changed = true;
                        }
                    }
                    if changed {
                        self.info(self.strings.toast_favorite_added);
                    }
                }
                let selected_videos: Vec<std::path::PathBuf> = self
                    .selection
                    .iter()
                    .filter(|path| MediaKind::is_video_path(path))
                    .cloned()
                    .collect();
                if !selected_videos.is_empty()
                    && ui.button(self.strings.proxy_create_action).clicked()
                {
                    for path in selected_videos {
                        self.start_proxy_for(path);
                    }
                }
                if ui.button(self.strings.clear_selection).clicked() {
                    self.selection.clear();
                }
            });
        }
    }

    fn library_empty(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(70.0);
            ui.label(
                theme::icon_large(theme::ICON_PICTURES, 46.0).color(theme::border()),
            );
            ui.add_space(10.0);
            ui.label(RichText::new(self.strings.empty_library).size(18.0).strong());
            ui.add_space(4.0);
            ui.label(
                RichText::new(self.strings.empty_library_hint)
                    .size(12.0)
                    .color(theme::muted()),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let total = ui.available_width();
                ui.add_space(total / 2.0 - 150.0);
                if super::primary_button(ui, self.strings.add_folder).clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.cfg.add_library_dir(folder);
                        self.mark_dirty();
                        self.rescan();
                    }
                }
                if ui.button(self.strings.nav_explore).clicked() {
                    self.nav = crate::app::Nav::Explore;
                }
            });
            ui.add_space(26.0);
            ui.label(
                RichText::new(self.strings.drop_files_hint)
                    .size(11.5)
                    .color(theme::muted()),
            );
        });
    }

    fn library_card(&mut self, ui: &mut egui::Ui, item: &MediaItem) {
        self.request_thumb(item);
        let thumb_key = Self::thumb_key_for(item);
        // Detect the real per-monitor state, so two different wallpapers on
        // two displays are both marked correctly.
        let displays = self.applied_display_numbers(&item.path);
        let applied = !displays.is_empty() || self.is_media_applied(&item.path);
        let subtitle = if item.folder.is_empty() {
            None
        } else {
            Some(item.folder.as_str())
        };

        let (rect, _) = ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H + CARD_TEXT_H), Sense::hover());
        let selected = self.selection.contains(&item.path);
        let proxy_state = (item.kind == MediaKind::Video).then(|| self.proxy_state(&item.path));
        let proxy_tooltip = match proxy_state {
            Some(ProxyUiState::Available) => self.strings.proxy_tooltip_create,
            Some(ProxyUiState::Queued) => self.strings.proxy_tooltip_queued,
            Some(ProxyUiState::Building(_)) => self.strings.proxy_tooltip_building,
            Some(ProxyUiState::Ready) => self.strings.proxy_tooltip_ready,
            Some(ProxyUiState::Native) => self.strings.proxy_tooltip_native,
            None => "",
        };
        let info = CardInfo {
            name: &item.name,
            subtitle,
            kind: item.kind,
            kind_label: crate::i18n::kind_label(item.kind, self.strings),
            thumb_key: &thumb_key,
            thumb_failed: self.thumb_failed.contains(&thumb_key),
            favorite: self.favorites.contains(&item.path),
            selected,
            applied,
            applied_label: self.strings.applied_badge,
            displays: &displays,
            accent: self.accent,
            deletable: item.path.is_file(),
            downloading: None,
            downloading_label: self.strings.downloading,
            labels: CardLabels {
                apply: self.strings.apply,
                favorite: self.strings.favorite,
                unfavorite: self.strings.unfavorite,
                delete: self.strings.delete,
            },
            proxy: proxy_state,
            proxy_label: self.strings.proxy_chip,
            proxy_ready_label: self.strings.proxy_badge,
            proxy_queued_label: self.strings.proxy_queued_chip,
            proxy_building_label: self.strings.proxy_building_chip,
            proxy_native_label: self.strings.proxy_native_chip,
            proxy_tooltip,
        };
        let mut tooltip = format!("{}\n{}", item.name, crate::util::human_size(item.size));
        if !displays.is_empty() {
            let labels = displays
                .iter()
                .map(|number| format!("{} {number}", self.strings.display))
                .collect::<Vec<_>>()
                .join(", ");
            tooltip.push('\n');
            tooltip.push_str(&labels);
        }

        let result = draw_card(ui, rect, &self.thumbs, &info);
        let action_fired = result.apply_clicked
            || result.favorite_clicked
            || result.delete_clicked
            || result.proxy_clicked;

        if result.proxy_clicked {
            match proxy_state {
                Some(ProxyUiState::Available) => self.start_proxy_for(item.path.clone()),
                Some(ProxyUiState::Ready) => self.remove_proxy(&item.path),
                _ => {}
            }
        }
        if result.favorite_clicked {
            self.toggle_favorite(&item.path);
            let toast = if self.favorites.contains(&item.path) {
                self.strings.toast_favorite_added
            } else {
                self.strings.toast_favorite_removed
            };
            self.info(toast);
        }
        if result.delete_clicked {
            self.apply_menu = None;
            self.delete_confirm = Some(DeleteConfirmState {
                path: item.path.clone(),
                name: item.name.clone(),
                anchor: result.delete_anchor,
            });
        }
        if result.apply_clicked {
            self.delete_confirm = None;
            self.apply_menu = Some(ApplyMenuState {
                path: item.path.clone(),
                remote: None,
                anchor: result.apply_anchor,
            });
        }

        let response = result
            .response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tooltip);
        // A click that closes a context menu (or any popup) must not fall
        // through to the card underneath.
        let popup_open = ui.ctx().memory(|memory| memory.any_popup_open());
        let activated = super::activated(ui, &response);
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if !action_fired && !popup_open && response.double_clicked() {
            reveal_path(&item.path);
        } else if !action_fired && !popup_open && activated {
            if ctrl {
                if !self.selection.insert(item.path.clone()) {
                    self.selection.remove(&item.path);
                }
            } else {
                // Both clicks of a double click report `clicked()`; debounce
                // the same card so the wallpaper is only restarted once.
                let now = std::time::Instant::now();
                let duplicate = self
                    .last_apply_click
                    .as_ref()
                    .is_some_and(|(path, at)| {
                        path == &item.path
                            && now.duration_since(*at)
                                < std::time::Duration::from_millis(450)
                    });
                if !duplicate {
                    self.last_apply_click = Some((item.path.clone(), now));
                    self.apply_media(&item.path, None);
                }
            }
        }
    }
}

pub struct CardLabels<'a> {
    pub apply: &'a str,
    pub favorite: &'a str,
    pub unfavorite: &'a str,
    pub delete: &'a str,
}

pub struct CardInfo<'a> {
    pub name: &'a str,
    pub subtitle: Option<&'a str>,
    pub kind: MediaKind,
    pub kind_label: &'a str,
    pub thumb_key: &'a str,
    pub thumb_failed: bool,
    pub favorite: bool,
    pub selected: bool,
    pub applied: bool,
    pub applied_label: &'a str,
    /// Windows display numbers where this media is applied, ascending.
    pub displays: &'a [u32],
    pub accent: Color32,
    pub deletable: bool,
    /// `Some((downloaded, total))` while a remote item is being downloaded.
    pub downloading: Option<(u64, u64)>,
    pub downloading_label: &'a str,
    pub labels: CardLabels<'a>,
    /// 1080p proxy chip state; `None` hides it (images, remote cards).
    pub proxy: Option<ProxyUiState>,
    pub proxy_label: &'a str,
    pub proxy_ready_label: &'a str,
    pub proxy_queued_label: &'a str,
    pub proxy_building_label: &'a str,
    pub proxy_native_label: &'a str,
    pub proxy_tooltip: &'a str,
}

/// Result of clicking inside a card. `response` is the main card click area;
/// the boolean flags belong to the dedicated action buttons.
pub struct CardResult {
    pub response: egui::Response,
    pub apply_clicked: bool,
    pub favorite_clicked: bool,
    pub delete_clicked: bool,
    pub proxy_clicked: bool,
    pub apply_anchor: Rect,
    pub delete_anchor: Rect,
}

/// Paints a texture clipped to a rounded rectangle using a triangle fan mesh,
/// so loaded thumbnails share the exact rounded frame of placeholders.
pub fn paint_rounded_image(
    painter: &egui::Painter,
    texture: egui::TextureId,
    rect: Rect,
    uv: Rect,
    color: Color32,
    rounding: f32,
) {
    use egui::epaint::{Mesh, Vertex};
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let uv_of = |point: Pos2| {
        egui::pos2(
            uv.min.x + (point.x - rect.left()) / rect.width() * uv.width(),
            uv.min.y + (point.y - rect.top()) / rect.height() * uv.height(),
        )
    };
    let radius = rounding
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);

    let mut mesh = Mesh::with_texture(texture);
    let center = rect.center();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: uv_of(center),
        color,
    });

    let mut perimeter: Vec<Pos2> = Vec::new();
    let pi = std::f32::consts::PI;
    let corners = [
        (rect.left() + radius, rect.top() + radius, pi, 1.5 * pi),
        (rect.right() - radius, rect.top() + radius, 1.5 * pi, 2.0 * pi),
        (rect.right() - radius, rect.bottom() - radius, 0.0, 0.5 * pi),
        (rect.left() + radius, rect.bottom() - radius, 0.5 * pi, pi),
    ];
    const STEPS: usize = 6;
    for (cx, cy, start, end) in corners {
        for step in 0..=STEPS {
            let t = step as f32 / STEPS as f32;
            let angle = start + (end - start) * t;
            perimeter.push(egui::pos2(
                cx + radius * angle.cos(),
                cy + radius * angle.sin(),
            ));
        }
    }
    for point in &perimeter {
        mesh.vertices.push(Vertex {
            pos: *point,
            uv: uv_of(*point),
            color,
        });
    }
    let n = perimeter.len() as u32;
    for index in 0..n {
        let a = 1 + index;
        let b = 1 + (index + 1) % n;
        mesh.indices.extend_from_slice(&[0, a, b]);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Shared rounded media card used by the Library and Explore pages: thumbnail
/// or placeholder, kind badge, favorite heart, apply (dropdown) and delete
/// buttons, applied display badges, selection ring and download progress.
pub fn draw_card(
    ui: &mut egui::Ui,
    rect: Rect,
    thumbs: &std::collections::HashMap<String, crate::app::ThumbEntry>,
    info: &CardInfo<'_>,
) -> CardResult {
    let card_response = ui.interact(
        rect,
        egui::Id::new(("aura-card", info.thumb_key)),
        Sense::click(),
    );
    card_response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            true,
            info.applied || info.selected,
            info.name,
        )
    });

    let image_rect = Rect::from_min_size(
        rect.min + Vec2::splat(1.0),
        Vec2::new(rect.width() - 2.0, CARD_H - 2.0),
    );
    let actions_enabled = info.downloading.is_none();
    // Kind badge (top-left, shifted right when the selection check is shown).
    let badge_left = if info.selected {
        image_rect.left() + 34.0
    } else {
        image_rect.left() + 8.0
    };
    let badge_rect = Rect::from_min_size(
        egui::pos2(badge_left, image_rect.top() + 8.0),
        Vec2::new(58.0, 18.0),
    );
    let heart_rect = Rect::from_center_size(
        egui::pos2(image_rect.right() - 22.0, image_rect.top() + 22.0),
        Vec2::splat(30.0),
    );
    let apply_font = FontId::proportional(11.0);
    let apply_text_w = ui
        .painter()
        .layout_no_wrap(
            info.labels.apply.to_string(),
            apply_font.clone(),
            Color32::WHITE,
        )
        .size()
        .x;
    let apply_width = (14.0 + 11.0 + 5.0 + apply_text_w + 14.0).max(72.0);
    let apply_rect = Rect::from_min_size(
        egui::pos2(image_rect.left() + 8.0, image_rect.bottom() - 36.0),
        Vec2::new(apply_width, 28.0),
    );
    let delete_rect = Rect::from_min_size(
        egui::pos2(apply_rect.right() + 6.0, apply_rect.top()),
        Vec2::splat(28.0),
    );

    let heart_resp = actions_enabled.then(|| {
        let response = ui.interact(
            heart_rect,
            egui::Id::new(("aura-card-fav", info.thumb_key)),
            Sense::click(),
        );
        let label = if info.favorite {
            info.labels.unfavorite
        } else {
            info.labels.favorite
        };
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
        });
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label)
    });
    let apply_resp = actions_enabled.then(|| {
        let response = ui.interact(
            apply_rect,
            egui::Id::new(("aura-card-apply", info.thumb_key)),
            Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                info.labels.apply,
            )
        });
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(info.labels.apply)
    });
    let delete_resp = (actions_enabled && info.deletable).then(|| {
        let response = ui.interact(
            delete_rect,
            egui::Id::new(("aura-card-delete", info.thumb_key)),
            Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                info.labels.delete,
            )
        });
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(info.labels.delete)
    });

    let favorite_clicked = heart_resp
        .as_ref()
        .is_some_and(|response| super::activated(ui, response));
    let apply_clicked = apply_resp
        .as_ref()
        .is_some_and(|response| super::activated(ui, response));
    let delete_clicked = delete_resp
        .as_ref()
        .is_some_and(|response| super::activated(ui, response));

    // Proxy chip sits next to the kind badge: "+ Proxy 1080p" when available,
    // progress while building and a filled "PROXY 1080p" badge when ready.
    let proxy_rect_and_response = info.proxy.map(|state| {
        let font = FontId::proportional(10.5);
        let text = match state {
            ProxyUiState::Available => format!("+ {}", info.proxy_label),
            ProxyUiState::Queued => info.proxy_queued_label.to_string(),
            ProxyUiState::Building(fraction) => format!(
                "{} {}%",
                info.proxy_building_label,
                (fraction.clamp(0.0, 1.0) * 100.0).round() as u32
            ),
            ProxyUiState::Ready => info.proxy_ready_label.to_string(),
            ProxyUiState::Native => info.proxy_native_label.to_string(),
        };
        let text_w = ui
            .painter()
            .layout_no_wrap(text, font, Color32::WHITE)
            .size()
            .x;
        let width = (text_w + 14.0).max(24.0);
        let rect = Rect::from_min_size(
            egui::pos2(badge_rect.right() + 4.0, badge_rect.top()),
            Vec2::new(width, 18.0),
        );
        let actionable = matches!(state, ProxyUiState::Available | ProxyUiState::Ready);
        let response = actions_enabled.then(|| {
            let response = ui.interact(
                rect,
                egui::Id::new(("aura-card-proxy", info.thumb_key)),
                if actionable { Sense::click() } else { Sense::hover() },
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, info.proxy_tooltip)
            });
            let response = response.on_hover_text(info.proxy_tooltip);
            if actionable {
                response.on_hover_cursor(egui::CursorIcon::PointingHand)
            } else {
                response
            }
        });
        (rect, state, response)
    });
    let proxy_clicked = proxy_rect_and_response
        .as_ref()
        .is_some_and(|(_, state, response)| {
            matches!(state, ProxyUiState::Available | ProxyUiState::Ready)
                && response
                    .as_ref()
                    .is_some_and(|response| super::activated(ui, response))
        });

    let painter = ui.painter();
    let radius = CARD_RADIUS as u8;
    painter.rect_filled(rect, radius, theme::card());

    match thumbs.get(info.thumb_key) {
        Some(entry) => {
            let uv = cover_uv(entry.aspect, image_rect);
            paint_rounded_image(
                painter,
                entry.texture.id(),
                image_rect,
                uv,
                Color32::WHITE,
                IMAGE_RADIUS,
            );
        }
        None => {
            painter.rect_filled(image_rect, IMAGE_RADIUS as u8, theme::card_hover());
            painter.text(
                image_rect.center(),
                Align2::CENTER_CENTER,
                if info.thumb_failed {
                    "!"
                } else {
                    info.kind_label
                },
                FontId::proportional(11.0),
                if info.thumb_failed {
                    theme::danger()
                } else {
                    theme::muted()
                },
            );
        }
    }

    // Bottom fade for legibility, inset along the rounded bottom corners so it
    // never paints square pixels over the rounded frame.
    let band_h = 38.0;
    const FADE_STEPS: usize = 10;
    for step in 0..FADE_STEPS {
        let t = step as f32 / FADE_STEPS as f32;
        let y = image_rect.bottom() - band_h + band_h * t;
        let strip_h = band_h / FADE_STEPS as f32;
        let y_bottom = (y + strip_h).min(image_rect.bottom());
        let inset = if y_bottom > image_rect.bottom() - IMAGE_RADIUS {
            let d = (y_bottom - (image_rect.bottom() - IMAGE_RADIUS))
                .clamp(0.0, IMAGE_RADIUS);
            IMAGE_RADIUS - (IMAGE_RADIUS * IMAGE_RADIUS - d * d).max(0.0).sqrt()
        } else {
            0.0
        };
        let alpha = (10.0 + 125.0 * t * t) as u8;
        painter.rect_filled(
            Rect::from_min_max(
                egui::pos2(image_rect.left() + inset, y),
                egui::pos2(image_rect.right() - inset, y_bottom + 1.0),
            ),
            0,
            Color32::from_rgba_unmultiplied(5, 6, 9, alpha),
        );
    }

    // Kind badge (top-left, shifted right when the selection check is shown).
    painter.rect_filled(
        badge_rect,
        5,
        if info.kind == MediaKind::Video {
            Color32::from_rgba_unmultiplied(8, 10, 14, 200)
        } else {
            Color32::from_rgba_unmultiplied(8, 10, 14, 165)
        },
    );
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        info.kind_label,
        FontId::proportional(11.0),
        if info.kind == MediaKind::Video {
            info.accent
        } else {
            Color32::from_rgb(226, 230, 238)
        },
    );

    if let Some((chip_rect, state, response)) = &proxy_rect_and_response {
        let hovered = response.as_ref().is_some_and(|response| response.hovered());
        let focused = response.as_ref().is_some_and(|response| response.has_focus());
        let font = FontId::proportional(10.5);
        let text = match state {
            ProxyUiState::Available => format!("+ {}", info.proxy_label),
            ProxyUiState::Queued => info.proxy_queued_label.to_string(),
            ProxyUiState::Building(fraction) => format!(
                "{} {}%",
                info.proxy_building_label,
                (fraction.clamp(0.0, 1.0) * 100.0).round() as u32
            ),
            ProxyUiState::Ready => info.proxy_ready_label.to_string(),
            ProxyUiState::Native => info.proxy_native_label.to_string(),
        };
        match state {
            ProxyUiState::Available => {
                painter.rect_filled(
                    *chip_rect,
                    5,
                    Color32::from_rgba_unmultiplied(8, 10, 14, 170),
                );
                if hovered || focused {
                    painter.rect_stroke(
                        *chip_rect,
                        5,
                        Stroke::new(1.0_f32, info.accent),
                        StrokeKind::Inside,
                    );
                }
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    if hovered || focused {
                        info.accent
                    } else {
                        info.accent.gamma_multiply(0.88)
                    },
                );
            }
            ProxyUiState::Queued => {
                painter.rect_filled(
                    *chip_rect,
                    5,
                    Color32::from_rgba_unmultiplied(8, 10, 14, 170),
                );
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    Color32::from_white_alpha(185),
                );
            }
            ProxyUiState::Building(fraction) => {
                painter.rect_filled(
                    *chip_rect,
                    5,
                    Color32::from_rgba_unmultiplied(8, 10, 14, 195),
                );
                let filled = chip_rect.width() * fraction.clamp(0.0, 1.0);
                if filled > 4.0 {
                    let fill_rect = Rect::from_min_size(
                        chip_rect.min + Vec2::splat(1.0),
                        Vec2::new(filled - 2.0, chip_rect.height() - 2.0),
                    );
                    painter.rect_filled(fill_rect, 4, info.accent.gamma_multiply(0.5));
                }
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    Color32::WHITE,
                );
            }
            ProxyUiState::Ready => {
                painter.rect_filled(*chip_rect, 5, info.accent);
                if focused {
                    painter.rect_stroke(
                        chip_rect.expand(1.5),
                        6,
                        Stroke::new(1.5_f32, theme::text()),
                        StrokeKind::Outside,
                    );
                }
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    theme::contrast_on(info.accent),
                );
            }
            ProxyUiState::Native => {
                painter.rect_filled(
                    *chip_rect,
                    5,
                    Color32::from_rgba_unmultiplied(8, 10, 14, 170),
                );
                painter.text(
                    chip_rect.center(),
                    Align2::CENTER_CENTER,
                    text,
                    font,
                    Color32::from_rgb(190, 205, 198),
                );
            }
        }
    }

    if info.selected {
        let check_center = egui::pos2(image_rect.left() + 17.0, image_rect.top() + 17.0);
        painter.circle_filled(check_center, 9.0, info.accent);
        painter.text(
            check_center,
            Align2::CENTER_CENTER,
            theme::ICON_CHECK,
            FontId::new(10.0, egui::FontFamily::Name("icons".into())),
            theme::contrast_on(info.accent),
        );
    }

    // Applied / per-display chips sit bottom-right.
    if !info.displays.is_empty() {
        draw_display_badges(painter, image_rect, info.displays, info.accent);
    } else if info.applied {
        let applied_rect = Rect::from_min_size(
            egui::pos2(image_rect.right() - 84.0, image_rect.bottom() - 28.0),
            Vec2::new(76.0, 18.0),
        );
        painter.rect_filled(applied_rect, 5, info.accent);
        painter.text(
            applied_rect.center(),
            Align2::CENTER_CENTER,
            info.applied_label,
            FontId::proportional(11.0),
            theme::contrast_on(info.accent),
        );
    }

    if actions_enabled {
        // Heart (favorite) button, top-right.
        let heart_hovered = heart_resp
            .as_ref()
            .is_some_and(|response| response.hovered());
        let heart_focused = heart_resp
            .as_ref()
            .is_some_and(|response| response.has_focus());
        painter.circle_filled(
            heart_rect.center(),
            14.0,
            Color32::from_rgba_unmultiplied(
                8,
                10,
                14,
                if heart_hovered || heart_focused { 225 } else { 160 },
            ),
        );
        if heart_focused {
            painter.circle_stroke(
                heart_rect.center(),
                14.5,
                Stroke::new(1.5_f32, info.accent),
            );
        }
        painter.text(
            heart_rect.center(),
            Align2::CENTER_CENTER,
            if info.favorite {
                theme::ICON_HEART_FILLED
            } else {
                theme::ICON_HEART
            },
            FontId::new(14.0, egui::FontFamily::Name("icons".into())),
            if info.favorite {
                Color32::from_rgb(244, 96, 120)
            } else {
                Color32::from_white_alpha(225)
            },
        );

        // Apply pill button, bottom-left.
        let apply_hovered = apply_resp
            .as_ref()
            .is_some_and(|response| response.hovered());
        let apply_focused = apply_resp
            .as_ref()
            .is_some_and(|response| response.has_focus());
        let apply_fill = if apply_hovered {
            info.accent
        } else {
            info.accent.gamma_multiply(0.92)
        };
        painter.rect_filled(apply_rect, 8, apply_fill);
        if apply_focused {
            painter.rect_stroke(
                apply_rect.expand(1.5),
                9,
                Stroke::new(1.5_f32, theme::text()),
                StrokeKind::Outside,
            );
        }
        let apply_fg = theme::contrast_on(info.accent);
        painter.text(
            egui::pos2(apply_rect.left() + 14.0, apply_rect.center().y),
            Align2::LEFT_CENTER,
            theme::ICON_PLAY,
            FontId::new(10.0, egui::FontFamily::Name("icons".into())),
            apply_fg,
        );
        painter.text(
            egui::pos2(apply_rect.left() + 30.0, apply_rect.center().y),
            Align2::LEFT_CENTER,
            info.labels.apply,
            apply_font,
            apply_fg,
        );

        // Delete trash button, next to Apply, only when a local file exists.
        if info.deletable {
            let delete_hovered = delete_resp
                .as_ref()
                .is_some_and(|response| response.hovered());
            let delete_focused = delete_resp
                .as_ref()
                .is_some_and(|response| response.has_focus());
            painter.circle_filled(
                delete_rect.center(),
                14.0,
                if delete_hovered {
                    theme::danger()
                } else {
                    Color32::from_rgba_unmultiplied(8, 10, 14, 165)
                },
            );
            if delete_focused {
                painter.circle_stroke(
                    delete_rect.center(),
                    14.5,
                    Stroke::new(1.5_f32, theme::text()),
                );
            }
            painter.text(
                delete_rect.center(),
                Align2::CENTER_CENTER,
                theme::ICON_DELETE,
                FontId::new(13.0, egui::FontFamily::Name("icons".into())),
                if delete_hovered {
                    Color32::WHITE
                } else {
                    Color32::from_white_alpha(225)
                },
            );
        }
    }

    // Text block below the image, truncated by measured glyph width.
    let text_top = image_rect.bottom() + 8.0;
    let text_width = (rect.width() - 6.0).max(20.0);
    let name_font = FontId::proportional(12.5);
    let subtitle_font = FontId::proportional(11.0);
    painter.text(
        egui::pos2(rect.left() + 2.0, text_top),
        Align2::LEFT_TOP,
        truncate_to_width(painter, info.name, &name_font, text_width),
        name_font,
        theme::text(),
    );
    painter.text(
        egui::pos2(rect.left() + 2.0, text_top + 18.0),
        Align2::LEFT_TOP,
        truncate_to_width(
            painter,
            info.subtitle.unwrap_or(""),
            &subtitle_font,
            text_width,
        ),
        subtitle_font,
        theme::muted(),
    );

    // Download overlay covers the image (and its buttons) while in progress.
    if let Some((downloaded, total)) = info.downloading {
        painter.rect_filled(
            image_rect,
            IMAGE_RADIUS as u8,
            Color32::from_rgba_unmultiplied(6, 7, 11, 190),
        );
        let label = if total > 0 {
            format!(
                "{} {}%",
                info.downloading_label,
                downloaded.saturating_mul(100) / total
            )
        } else {
            info.downloading_label.to_string()
        };
        painter.text(
            image_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.0),
            Color32::WHITE,
        );
        let fraction = if total > 0 {
            (downloaded as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if fraction > 0.0 {
            let bar_rect = Rect::from_min_size(
                egui::pos2(image_rect.left() + 20.0, image_rect.bottom() - 24.0),
                Vec2::new((image_rect.width() - 40.0) * fraction, 4.0),
            );
            painter.rect_filled(bar_rect, 2, info.accent);
        }
    }

    if info.applied || card_response.hovered() {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(if info.applied { 1.6 } else { 1.0_f32 }, info.accent),
            StrokeKind::Inside,
        );
    }
    if info.selected {
        painter.rect_stroke(
            rect.shrink(1.0),
            radius,
            Stroke::new(2.5_f32, info.accent),
            StrokeKind::Inside,
        );
    }
    if card_response.has_focus() {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(2.0_f32, theme::text()),
            StrokeKind::Inside,
        );
    }

    CardResult {
        response: card_response,
        apply_clicked,
        favorite_clicked,
        delete_clicked,
        proxy_clicked,
        apply_anchor: apply_rect,
        delete_anchor: delete_rect,
    }
}

/// Small numbered chips (1, 2, …) over a card image, one per display where
/// that media is currently applied. Shared by the library and explore cards.
pub fn draw_display_badges(
    painter: &egui::Painter,
    image_rect: Rect,
    displays: &[u32],
    accent: Color32,
) {
    let height = 18.0;
    let gap = 4.0;
    let mut right = image_rect.right() - 8.0;
    let top = image_rect.bottom() - 28.0;
    for number in displays.iter().rev() {
        let text = number.to_string();
        let width = 16.0 + text.len() as f32 * 5.5;
        let rect = Rect::from_min_max(
            egui::pos2(right - width, top),
            egui::pos2(right, top + height),
        );
        painter.rect_filled(rect, 5, accent);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.0),
            theme::contrast_on(accent),
        );
        right -= width + gap;
    }
}

pub fn cover_uv(aspect: f32, rect: Rect) -> Rect {
    let target = if rect.height() > 0.0 {
        rect.width() / rect.height()
    } else {
        1.0
    };
    let mut uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    if aspect > target {
        let width = target / aspect;
        let inset = (1.0 - width) / 2.0;
        uv.min.x = inset;
        uv.max.x = 1.0 - inset;
    } else if aspect > 0.0 {
        let height = aspect / target;
        let inset = (1.0 - height) / 2.0;
        uv.min.y = inset;
        uv.max.y = 1.0 - inset;
    }
    uv
}

/// Truncates `text` with an ellipsis so it fits in `max_width` points when
/// rendered with `font`.
pub fn truncate_to_width(
    painter: &egui::Painter,
    text: &str,
    font: &FontId,
    max_width: f32,
) -> String {
    let fits = |candidate: &str| {
        painter
            .layout_no_wrap(candidate.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= max_width
    };
    if fits(text) {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate = format!("{}…", chars.iter().collect::<String>());
        if fits(&candidate) {
            return candidate;
        }
    }
    "…".to_string()
}

pub fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn filter_chip(ui: &mut egui::Ui, app: &mut AuraApp, filter: Filter, label: &str) {
    let selected = app.filter == filter;
    let text = RichText::new(label)
        .size(12.0)
        .color(if selected {
            theme::contrast_on(app.accent)
        } else {
            theme::muted()
        });
    let button = egui::Button::new(text)
        .fill(if selected {
            app.accent
        } else {
            Color32::TRANSPARENT
        })
        .stroke(if selected {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, theme::border())
        })
        .corner_radius(20)
        .min_size(Vec2::new(0.0, 26.0));
    if ui.add(button).clicked() {
        app.filter = filter;
        app.invalidate_filter();
    }
}

pub fn reveal_path(path: &Path) {
    crate::util::reveal_in_explorer(path);
}

/// Placeholder cards shown while the first library scan or catalog load runs.
pub fn skeleton_cards(ui: &mut egui::Ui) {
    let available = ui.available_width();
    let columns = (((available + GAP) / (CARD_W + GAP)).floor() as usize).max(1);
    for _row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
            for _ in 0..columns {
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(CARD_W, CARD_H + CARD_TEXT_H),
                    Sense::hover(),
                );
                let painter = ui.painter();
                painter.rect_filled(rect, CARD_RADIUS as u8, theme::card());
                let image_rect = Rect::from_min_size(
                    rect.min + Vec2::splat(1.0),
                    Vec2::new(rect.width() - 2.0, CARD_H - 2.0),
                );
                painter.rect_filled(image_rect, IMAGE_RADIUS as u8, theme::card_hover());
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(rect.left() + 2.0, image_rect.bottom() + 10.0),
                        Vec2::new(110.0, 10.0),
                    ),
                    4,
                    theme::card_hover(),
                );
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(rect.left() + 2.0, image_rect.bottom() + 28.0),
                        Vec2::new(70.0, 8.0),
                    ),
                    4,
                    theme::card_hover(),
                );
            }
        });
        ui.add_space(GAP);
    }
}
