//! Online catalog page.

use eframe::egui;
use egui::{Align, Align2, Color32, FontId, Layout, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::app::{ApplyMenuState, AuraApp, DeleteConfirmState};
use crate::online::{MotionBgsCategory, Provider, SearchError};
use crate::theme;
use crate::ui::library::{CardInfo, CardLabels, draw_card};
use crate::ui::page_header;

const CARD_W: f32 = 236.0;
const CARD_H: f32 = 150.0;
const CARD_TEXT_H: f32 = 46.0;
const GAP: f32 = 14.0;

impl AuraApp {
    pub fn explore_ui(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            self.strings.explore_title,
            self.strings.explore_subtitle,
        );
        self.explore_toolbar(ui);
        if self.remote_provider == Provider::MotionBgs {
            ui.add_space(10.0);
            self.motionbgs_categories(ui);
        }
        ui.add_space(14.0);

        if self.remote_provider == Provider::Pexels && self.cfg.pexels_api_key.trim().is_empty() {
            egui::Frame::NONE
                .fill(theme::card())
                .stroke(Stroke::new(1.0_f32, theme::border()))
                .corner_radius(12)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(self.strings.pexels_key)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new(self.strings.pexels_key_hint)
                            .size(12.0)
                            .color(theme::muted()),
                    );
                    ui.add_space(8.0);
                    if ui.button(self.strings.open_settings).clicked() {
                        self.nav = crate::app::Nav::Settings;
                    }
                });
            return;
        }

        let mut retry = false;
        let mut open_site = false;
        if let Some(error) = self.remote_error.clone() {
            let is_motionbgs = self.remote_provider == Provider::MotionBgs;
            // Network details are often raw OS messages; only show the useful
            // technical data for blocks (HTTP/CF-Ray) and unexpected errors.
            let detail = match &error {
                SearchError::Blocked { .. } | SearchError::Other(_) => {
                    error.detail().map(str::to_owned)
                }
                _ => None,
            };
            let (title, hint, show_vpn) = match &error {
                SearchError::Blocked { .. } => (
                    self.strings.motionbgs_blocked_title,
                    self.strings.motionbgs_blocked_hint,
                    true,
                ),
                SearchError::RateLimited { .. } => (
                    self.strings.motionbgs_rate_title,
                    self.strings.motionbgs_rate_hint,
                    false,
                ),
                SearchError::Offline(_) => (
                    self.strings.connection_error_title,
                    self.strings.connection_error_hint,
                    false,
                ),
                SearchError::Empty(_) => {
                    (self.strings.no_results, self.strings.no_results_hint, false)
                }
                SearchError::Other(_) => (
                    self.strings.catalog_error_title,
                    self.strings.catalog_error_hint,
                    false,
                ),
            };

            egui::Frame::NONE
                .fill(theme::card())
                .stroke(Stroke::new(1.0_f32, theme::danger().gamma_multiply(0.6)))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(title)
                            .size(14.0)
                            .strong()
                            .color(theme::text()),
                    );
                    ui.add_space(3.0);
                    ui.label(RichText::new(hint).size(11.5).color(theme::muted()));
                    if show_vpn {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(self.strings.use_vpn_hint)
                                .size(11.5)
                                .strong()
                                .color(Color32::from_rgb(240, 190, 90)),
                        );
                    }
                    if let Some(detail) = &detail {
                        ui.add_space(4.0);
                        ui.label(RichText::new(detail).size(11.0).color(theme::muted()));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(self.strings.retry).clicked() {
                            retry = true;
                        }
                        if is_motionbgs && ui.button(self.strings.open_in_browser).clicked() {
                            open_site = true;
                        }
                    });
                });
            ui.add_space(10.0);
        }

        if retry {
            self.retry_online();
        }
        if open_site {
            let url = crate::online::motionbgs_page_url(
                &self.remote_query,
                self.remote_page,
                self.motionbgs_category,
            );
            crate::util::open_url(&url);
        }
        if self.remote_error.is_some() && self.remote.is_empty() {
            return;
        }

        if self.remote_loading && self.remote.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(self.strings.loading).color(theme::muted()));
                });
            });
            ui.add_space(18.0);
            crate::ui::library::skeleton_cards(ui);
            return;
        }

        if self.remote.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(70.0);
                ui.label(theme::icon_large(theme::ICON_GLOBE, 42.0).color(theme::border()));
                ui.add_space(10.0);
                ui.label(RichText::new(self.strings.no_results).color(theme::muted()));
            });
            return;
        }

        // Arc snapshot: cards borrow the items instead of cloning seven
        // strings per visible card on every frame.
        let remote = self.remote.clone();
        let remote_len = remote.len();
        let available = ui.available_width();
        let columns = (((available + GAP) / (CARD_W + GAP)).floor() as usize).max(1);
        let row_height = CARD_H + CARD_TEXT_H + GAP;
        let rows = remote_len.div_ceil(columns);
        let footer_height = if self.remote_provider.supports_pages() {
            64.0
        } else {
            30.0
        };

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - footer_height).max(120.0))
            .show_rows(ui, row_height, rows, |ui, row_range| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                for row in row_range {
                    ui.horizontal(|ui| {
                        for column in 0..columns {
                            let index = row * columns + column;
                            if index >= remote_len {
                                break;
                            }
                            self.remote_card(ui, &remote[index]);
                        }
                    });
                }
            });

        self.explore_footer(ui, remote_len);
    }

    /// Result footer for the catalog grid. For paginated providers it is a
    /// full-width bar with the result count on the left and a prominent accent
    /// "Load more" button on the right, always visible below the scroll area.
    fn explore_footer(&mut self, ui: &mut egui::Ui, count: usize) {
        let provider = self.remote_provider_name();
        let results_label = format!("{} {}", count, self.strings.results);
        if !self.remote_provider.supports_pages() {
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(results_label)
                        .size(11.0)
                        .color(theme::muted()),
                );
                ui.label(RichText::new("·").size(11.0).color(theme::muted()));
                ui.label(RichText::new(provider).size(11.5).color(theme::text()));
            });
            return;
        }

        ui.add_space(8.0);
        let mut load_more = false;
        egui::Frame::NONE
            .fill(theme::card())
            .stroke(Stroke::new(1.0_f32, theme::border()))
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(14, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    let dot_color = if self.remote_loading {
                        theme::muted()
                    } else {
                        self.accent
                    };
                    ui.painter()
                        .circle_filled(dot_rect.center(), 3.5, dot_color);
                    ui.label(RichText::new(provider).size(12.0).color(theme::text()));
                    ui.label(RichText::new("·").size(12.0).color(theme::muted()));
                    ui.label(
                        RichText::new(&results_label)
                            .size(11.5)
                            .color(theme::muted()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.remote_loading {
                            ui.allocate_ui_with_layout(
                                Vec2::new(148.0, 32.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(self.strings.loading)
                                            .size(12.0)
                                            .color(theme::muted()),
                                    );
                                    ui.add(egui::Spinner::new().size(13.0));
                                },
                            );
                        } else if self.remote_error.is_none() {
                            let response =
                                load_more_button(ui, self.strings.load_more, self.accent);
                            load_more = super::activated(ui, &response);
                        }
                    });
                });
            });
        if load_more {
            self.remote_page = self.remote_page.saturating_add(1);
            self.search_online(false);
        }
    }

    fn explore_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for provider in Provider::all() {
                let selected = self.remote_provider == provider;
                let label = match provider {
                    Provider::Wallhaven => self.strings.provider_wallhaven,
                    Provider::Bing => self.strings.provider_bing,
                    Provider::MotionBgs => self.strings.provider_motionbgs,
                    Provider::Pexels => self.strings.provider_pexels,
                };
                let text = RichText::new(label).size(12.5).color(if selected {
                    theme::contrast_on(self.accent)
                } else {
                    theme::muted()
                });
                let button = egui::Button::new(text)
                    .fill(if selected { self.accent } else { theme::card() })
                    .stroke(if selected {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0_f32, theme::border())
                    })
                    .corner_radius(9)
                    .min_size(Vec2::new(0.0, 30.0));
                if ui.add(button).clicked() && !selected {
                    self.remote_provider = provider;
                    self.search_online(true);
                }
            }

            ui.add_space(8.0);

            if self.remote_provider.supports_search() {
                egui::Frame::NONE
                    .fill(theme::card())
                    .stroke(Stroke::new(1.0_f32, theme::border()))
                    .corner_radius(9)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(theme::icon(theme::ICON_SEARCH).color(theme::muted()));
                            let response = ui.add(
                                egui::TextEdit::singleline(&mut self.remote_query)
                                    .hint_text(self.strings.search_online)
                                    .desired_width(240.0)
                                    .frame(false),
                            );
                            if response.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                // MotionBGS search is global, not category-scoped.
                                if self.remote_provider == Provider::MotionBgs {
                                    self.motionbgs_category = MotionBgsCategory::All;
                                }
                                self.search_online(true);
                            }
                        });
                    });
                if ui.button(self.strings.search).clicked() {
                    if self.remote_provider == Provider::MotionBgs {
                        self.motionbgs_category = MotionBgsCategory::All;
                    }
                    self.search_online(true);
                }
            }

            ui.add_space(4.0);
            if ui.button(self.strings.refresh).clicked() {
                self.refresh_online();
            }
        });
    }

    fn motionbgs_categories(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for category in MotionBgsCategory::all() {
                let selected = self.motionbgs_category == category;
                let label = match category {
                    MotionBgsCategory::All => self.strings.motionbgs_all,
                    MotionBgsCategory::Anime => self.strings.motionbgs_anime,
                    MotionBgsCategory::Games => self.strings.motionbgs_games,
                    MotionBgsCategory::Ultra4k => self.strings.motionbgs_4k,
                    MotionBgsCategory::Superhero => self.strings.motionbgs_superhero,
                    MotionBgsCategory::Nature => self.strings.motionbgs_nature,
                };
                let text = RichText::new(label).size(11.5).color(if selected {
                    theme::contrast_on(self.accent)
                } else {
                    theme::muted()
                });
                let button = egui::Button::new(text)
                    .fill(if selected { self.accent } else { theme::card() })
                    .stroke(if selected {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0_f32, theme::border())
                    })
                    .corner_radius(18)
                    .min_size(Vec2::new(0.0, 28.0));
                if ui.add(button).clicked() && !selected {
                    self.motionbgs_category = category;
                    self.remote_query.clear();
                    self.search_online(true);
                }
            }
        });
    }

    fn remote_provider_name(&self) -> &'static str {
        match self.remote_provider {
            Provider::Wallhaven => self.strings.provider_wallhaven,
            Provider::Bing => self.strings.provider_bing,
            Provider::MotionBgs => self.strings.provider_motionbgs,
            Provider::Pexels => self.strings.provider_pexels,
        }
    }

    fn remote_card(&mut self, ui: &mut egui::Ui, item: &crate::online::RemoteItem) {
        self.request_remote_thumb(item);
        let key = item.thumb_key().to_string();
        let downloading = self.downloading.contains(&item.id);
        let progress = self.download_progress.get(&item.id).copied();
        let local_path = crate::util::online_dir().join(item.local_filename());
        let displays = self.applied_display_numbers(&local_path);
        let applied = !displays.is_empty() || self.is_media_applied(&local_path);
        let subtitle = format!("{} · {}", item.source, item.resolution);

        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H + CARD_TEXT_H), Sense::hover());
        let info = CardInfo {
            name: &item.title,
            subtitle: Some(&subtitle),
            kind: item.kind,
            kind_label: crate::i18n::kind_label(item.kind, self.strings),
            thumb_key: &key,
            thumb_failed: self.thumb_failed.contains(&key),
            favorite: self.favorites.contains(&local_path),
            selected: false,
            applied,
            applied_label: self.strings.applied_badge,
            displays: &displays,
            accent: self.accent,
            deletable: local_path.is_file(),
            revealable: false,
            downloading: if downloading {
                Some(progress.unwrap_or((0, 0)))
            } else {
                None
            },
            downloading_label: self.strings.downloading,
            labels: CardLabels {
                apply: self.strings.apply,
                favorite: self.strings.favorite,
                unfavorite: self.strings.unfavorite,
                delete: self.strings.delete,
                reveal: self.strings.reveal,
            },
            proxy: None,
            proxy_label: "",
            proxy_ready_label: "",
            proxy_queued_label: "",
            proxy_building_label: "",
            proxy_native_label: "",
            proxy_tooltip: "",
        };
        let result = draw_card(ui, rect, &self.thumbs, &info);
        let action_fired = result.apply_clicked
            || result.favorite_clicked
            || result.delete_clicked
            || result.proxy_clicked;

        if result.favorite_clicked {
            self.toggle_favorite(&local_path);
            let toast = if self.favorites.contains(&local_path) {
                self.strings.toast_favorite_added
            } else {
                self.strings.toast_favorite_removed
            };
            self.info(toast);
        }
        if result.delete_clicked {
            self.apply_menu = None;
            self.delete_confirm = Some(DeleteConfirmState {
                path: local_path.clone(),
                name: item.title.clone(),
                anchor: result.delete_anchor,
            });
        }
        if result.apply_clicked {
            self.delete_confirm = None;
            self.apply_menu = Some(ApplyMenuState {
                path: local_path.clone(),
                remote: Some(item.clone()),
                anchor: result.apply_anchor,
            });
        }

        let response = result
            .response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}\n{} · {}",
                item.title, item.source, item.resolution
            ));
        let popup_open = ui.ctx().memory(|memory| memory.any_popup_open());
        if !action_fired && !popup_open && super::activated(ui, &response) {
            if downloading {
                // Clicking an in-flight card cancels its download.
                self.cancel_download(&item.id);
            } else {
                self.download_remote(item.clone(), true);
            }
        }
    }
}

/// Prominent accent pill with a chevron-down icon for loading the next page.
/// Supports hover/pressed feedback, keyboard focus and Enter/Space activation
/// through `super::activated`.
fn load_more_button(ui: &mut egui::Ui, label: &str, accent: Color32) -> egui::Response {
    let font = FontId::proportional(12.5);
    let icon_font = FontId::new(11.0, egui::FontFamily::Name("icons".into()));
    let text_w = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE)
        .size()
        .x;
    let icon_w = 12.0;
    let gap = 7.0;
    let width = (16.0 + icon_w + gap + text_w + 16.0).max(148.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let focused = response.has_focus();
    let fill = if pressed {
        accent.gamma_multiply(0.82)
    } else if hovered {
        accent
    } else {
        accent.gamma_multiply(0.92)
    };
    let fg = theme::contrast_on(accent);
    let painter = ui.painter();
    painter.rect_filled(rect, 9, fill);
    if hovered || pressed {
        painter.rect_stroke(
            rect,
            9,
            Stroke::new(1.0_f32, fg.gamma_multiply(0.35)),
            StrokeKind::Inside,
        );
    }
    if focused {
        painter.rect_stroke(
            rect.expand(1.5),
            10,
            Stroke::new(1.5_f32, theme::text()),
            StrokeKind::Outside,
        );
    }
    let content_w = icon_w + gap + text_w;
    let start_x = rect.center().x - content_w / 2.0;
    painter.text(
        egui::pos2(start_x, rect.center().y),
        Align2::LEFT_CENTER,
        theme::ICON_CHEVRON_DOWN,
        icon_font,
        fg,
    );
    painter.text(
        egui::pos2(start_x + icon_w + gap, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );
    response
}
