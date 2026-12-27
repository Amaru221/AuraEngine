//! Local library page and shared media card renderer.

use std::path::Path;

use eframe::egui;
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Stroke, Vec2};

use crate::app::{ApplyMenuState, AuraApp, DeleteConfirmState, Filter, SortOrder};
use crate::config::MediaKind;
use crate::proxy::ProxyUiState;
use crate::scanner::MediaItem;
use crate::theme;
use crate::ui::page_header;

use crate::ui::card::{CARD_H, CARD_RADIUS, CARD_TEXT_H, CARD_W, IMAGE_RADIUS};

const GAP: f32 = 14.0;

pub use crate::ui::card::{
    CardInfo, CardLabels, cover_uv, draw_card, paint_rounded_image, truncate, truncate_to_width,
};

impl AuraApp {
    pub fn library_ui(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            self.strings.library_title,
            self.strings.library_subtitle,
        );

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
                if ui.button(self.strings.add_folder).clicked()
                    && let Some(folder) = self.file_dialog().pick_folder()
                {
                    self.cfg.add_library_dir(folder);
                    self.mark_dirty();
                    self.rescan();
                    self.info(self.strings.toast_folder_added);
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
            ui.label(theme::icon_large(theme::ICON_PICTURES, 46.0).color(theme::border()));
            ui.add_space(10.0);
            ui.label(
                RichText::new(self.strings.empty_library)
                    .size(18.0)
                    .strong(),
            );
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
                if super::primary_button(ui, self.strings.add_folder).clicked()
                    && let Some(folder) = self.file_dialog().pick_folder()
                {
                    self.cfg.add_library_dir(folder);
                    self.mark_dirty();
                    self.rescan();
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

        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H + CARD_TEXT_H), Sense::hover());
        let selected = self.selection.contains(&item.path);
        let proxy_state = (item.kind == MediaKind::Video).then(|| self.proxy_state(&item.path));
        let proxy_tooltip = match proxy_state {
            Some(ProxyUiState::Available) => self.strings.proxy_tooltip_create,
            Some(ProxyUiState::Queued) => self.strings.proxy_tooltip_queued,
            Some(ProxyUiState::Building(_)) => {
                if self.proxy_cancelling() {
                    self.strings.proxy_tooltip_cancelling
                } else {
                    self.strings.proxy_tooltip_building
                }
            }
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
            revealable: item.path.is_file(),
            downloading: None,
            downloading_label: self.strings.downloading,
            labels: CardLabels {
                apply: self.strings.apply,
                favorite: self.strings.favorite,
                unfavorite: self.strings.unfavorite,
                delete: self.strings.delete,
                reveal: self.strings.reveal,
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
            || result.reveal_clicked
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
        if result.reveal_clicked {
            self.apply_menu = None;
            self.delete_confirm = None;
            reveal_path(&item.path);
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
                let duplicate = self.last_apply_click.as_ref().is_some_and(|(path, at)| {
                    path == &item.path
                        && now.duration_since(*at) < std::time::Duration::from_millis(450)
                });
                if !duplicate {
                    self.last_apply_click = Some((item.path.clone(), now));
                    self.apply_media(&item.path, None);
                }
            }
        }
    }
}

fn filter_chip(ui: &mut egui::Ui, app: &mut AuraApp, filter: Filter, label: &str) {
    let selected = app.filter == filter;
    let text = RichText::new(label).size(12.0).color(if selected {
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
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H + CARD_TEXT_H), Sense::hover());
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
