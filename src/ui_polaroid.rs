//! Tab Cetak Polaroid: bingkai polaroid, tata letak lembar, pratinjau,
//! ekspor PDF, dan cetak langsung.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::{CetakinApp, JobResult, JobTag};
use crate::convert;
use crate::image_utils;
use crate::layout::SheetLayout;
use crate::model::{CutStyle, ImageFit, MarginPreset, PageOrientation, PaperPreset};
use crate::polaroid::{self, FrameColor, PolaroidPreset, PolaroidSettings};
use crate::theme;
use crate::ui_common::{card_title, cover_uv, drag_cm, margin_editor};
use crate::util::{safe_slug, temp_pdf};

pub struct PolaroidState {
    pub settings: PolaroidSettings,
    pub preview_page: usize,
    pub zoom: f32,
    pub pan: Vec2,
}

impl Default for PolaroidState {
    fn default() -> Self {
        Self {
            settings: PolaroidSettings::default(),
            preview_page: 0,
            zoom: 1.0,
            pan: Vec2::ZERO,
        }
    }
}

impl CetakinApp {
    // -------------------------------------------------------------- layout

    pub fn polaroid_tab(&mut self, ui: &mut egui::Ui) {
        let layout = polaroid::compute_layout(&self.polaroid.settings);
        let page_count = polaroid::page_count(&self.photos, &layout);
        if self.polaroid.preview_page >= page_count {
            self.polaroid.preview_page = page_count.saturating_sub(1);
        }

        egui::Panel::left("cetakin-polaroid-settings")
            .exact_size(362.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 0,
                        right: 16,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("polaroid-settings-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.polaroid_settings_panel(ui, &layout);
                        ui.add_space(8.0);
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT))
            .show(ui, |ui| {
                self.polaroid_preview_panel(ui, &layout, page_count)
            });
    }

    fn polaroid_settings_panel(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        self.polaroid_frame_card(ui);
        ui.add_space(12.0);
        self.polaroid_paper_card(ui, layout);
        ui.add_space(12.0);
        self.polaroid_margin_card(ui);
        ui.add_space(12.0);
        self.polaroid_quality_card(ui);
    }

    fn polaroid_frame_card(&mut self, ui: &mut egui::Ui) {
        let settings = &mut self.polaroid.settings;
        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Photo, "Bingkai Polaroid");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Ukuran").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("polaroid-preset")
                        .width(222.0)
                        .selected_text(settings.preset.label())
                        .show_ui(ui, |ui| {
                            for preset in PolaroidPreset::ALL {
                                if preset == PolaroidPreset::Mini {
                                    ui.separator();
                                }
                                ui.selectable_value(&mut settings.preset, preset, preset.label());
                            }
                        });
                });
            });

            if settings.preset == PolaroidPreset::Custom {
                ui.add_space(8.0);
                egui::Grid::new("polaroid-custom-size")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Lebar").size(11.5).color(theme::muted()));
                        drag_cm(ui, &mut settings.custom_w_mm, 70.0);
                        ui.end_row();
                        ui.label(RichText::new("Tinggi").size(11.5).color(theme::muted()));
                        drag_cm(ui, &mut settings.custom_h_mm, 70.0);
                        ui.end_row();
                        ui.label(RichText::new("Bingkai").size(11.5).color(theme::muted()));
                        drag_cm(ui, &mut settings.border_mm, 70.0);
                        ui.end_row();
                        if settings.bottom_band {
                            ui.label(RichText::new("Pita teks").size(11.5).color(theme::muted()));
                            drag_cm(ui, &mut settings.bottom_mm, 70.0);
                            ui.end_row();
                        }
                    });
            }

            ui.add_space(9.0);
            let frame = settings.frame();
            ui.horizontal_wrapped(|ui| {
                theme::badge(
                    ui,
                    &format!("{:.1} × {:.1} cm", frame.w_mm / 10.0, frame.h_mm / 10.0),
                    theme::accent(),
                );
                theme::badge(
                    ui,
                    &format!(
                        "Foto {:.1} × {:.1} cm",
                        frame.image_w_mm / 10.0,
                        frame.image_h_mm / 10.0
                    ),
                    theme::muted(),
                );
            });

            ui.add_space(9.0);
            ui.checkbox(
                &mut settings.bottom_band,
                RichText::new("Sisakan pita bawah (gaya polaroid)").size(12.0),
            )
            .on_hover_text(
                "Matikan agar foto mengisi bingkai sampai bawah tanpa ruang kosong. \
                 Teks pita bawah tidak akan dicetak.",
            );

            ui.add_space(9.0);
            ui.label(
                RichText::new("Warna bingkai")
                    .size(11.5)
                    .color(theme::muted()),
            );
            ui.add_space(4.0);
            let mut color_idx = match settings.frame_color {
                FrameColor::White => 0,
                FrameColor::Black => 1,
                FrameColor::Cream => 2,
            };
            let color_labels: Vec<&str> = FrameColor::ALL.iter().map(|c| c.label()).collect();
            theme::segmented(ui, &mut color_idx, &color_labels);
            settings.frame_color = match color_idx {
                1 => FrameColor::Black,
                2 => FrameColor::Cream,
                _ => FrameColor::White,
            };

            ui.add_space(9.0);
            ui.label(
                RichText::new("Penyesuaian foto")
                    .size(11.5)
                    .color(theme::muted()),
            );
            ui.add_space(4.0);
            let mut fit_idx = match settings.fit {
                ImageFit::Cover => 0,
                ImageFit::Contain => 1,
            };
            theme::segmented(ui, &mut fit_idx, &["Penuhi bingkai", "Utuh"]);
            settings.fit = if fit_idx == 1 {
                ImageFit::Contain
            } else {
                ImageFit::Cover
            };
        });
    }

    fn polaroid_paper_card(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        let settings = &mut self.polaroid.settings;
        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Page, "Kertas & Orientasi");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Kertas").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("polaroid-paper")
                        .width(224.0)
                        .selected_text(settings.paper.label())
                        .show_ui(ui, |ui| {
                            for preset in PaperPreset::ALL {
                                ui.selectable_value(&mut settings.paper, preset, preset.label());
                            }
                        });
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Orientasi").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut idx = match settings.orientation {
                        PageOrientation::Portrait => 0,
                        PageOrientation::Landscape => 1,
                        PageOrientation::Auto => 2,
                    };
                    theme::segmented_rtl(ui, &mut idx, &["Potret", "Mendatar", "Otomatis"]);
                    settings.orientation = match idx {
                        1 => PageOrientation::Landscape,
                        2 => PageOrientation::Auto,
                        _ => PageOrientation::Portrait,
                    };
                });
            });

            if settings.paper == PaperPreset::Custom {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Lebar").size(12.0).color(theme::muted()));
                    drag_cm(ui, &mut settings.custom_paper_w_mm, 72.0);
                    ui.label(RichText::new("Tinggi").size(12.0).color(theme::muted()));
                    drag_cm(ui, &mut settings.custom_paper_h_mm, 72.0);
                });
            }

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                theme::badge(
                    ui,
                    &format!(
                        "{:.1} × {:.1} cm",
                        layout.page_w_mm / 10.0,
                        layout.page_h_mm / 10.0
                    ),
                    theme::accent(),
                );
                theme::badge(
                    ui,
                    &format!("{} polaroid / lembar", layout.cells.len()),
                    theme::muted(),
                );
            });
        });
    }

    fn polaroid_margin_card(&mut self, ui: &mut egui::Ui) {
        let settings = &mut self.polaroid.settings;
        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Tools, "Margin & Potong");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Margin").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("polaroid-margin")
                        .width(220.0)
                        .selected_text(settings.margin_preset.label())
                        .show_ui(ui, |ui| {
                            for preset in MarginPreset::ALL {
                                ui.selectable_value(
                                    &mut settings.margin_preset,
                                    preset,
                                    preset.label(),
                                );
                            }
                        });
                });
            });

            // Margin kertas: cepat untuk semua sisi, lalu bisa diatur per sisi.
            let base_margins = settings.sheet_settings().base_margins();
            if let Some(edit) = margin_editor(ui, base_margins, "polaroid-margin-editor") {
                settings.margin_preset = if edit.is_full_bleed {
                    MarginPreset::None
                } else {
                    MarginPreset::Custom
                };
                settings.custom_margins = edit.margins;
            }

            ui.add_space(8.0);
            let current_margins = settings.sheet_settings().base_margins();
            let full_bleed =
                current_margins.horizontal() <= 0.001 && current_margins.vertical() <= 0.001;
            ui.add_enabled_ui(!full_bleed, |ui| {
                ui.checkbox(
                    &mut settings.auto_center,
                    RichText::new("Pusatkan grid otomatis").size(12.0),
                )
                .on_disabled_hover_text(
                    "Tanpa margin: grid selalu dimulai dari pojok kiri-atas agar sisa kertas tetap utuh.",
                );
            });
            ui.add_space(4.0);
            ui.checkbox(
                &mut settings.justify,
                RichText::new("Regangkan ke seluruh kertas (tidak ada sisa)").size(12.0),
            )
            .on_hover_text(
                "Sebarkan jarak antar polaroid secara merata agar mengisi penuh \
                 area cetak tanpa menyisakan kertas putih di kanan atau bawah. \
                 Sangat berguna untuk digital printing agar tidak rugi kertas.",
            );

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Jarak antar polaroid")
                        .size(12.0)
                        .color(theme::muted()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::DragValue::new(&mut settings.gap_mm)
                            .speed(0.1)
                            .range(0.0..=30.0)
                            .fixed_decimals(1)
                            .suffix(" mm"),
                    );
                });
            });
            ui.add(egui::Slider::new(&mut settings.gap_mm, 0.0..=30.0).show_value(false));

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Garis potong")
                        .size(12.0)
                        .color(theme::muted()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("polaroid-cut")
                        .width(200.0)
                        .selected_text(settings.cut_style.label())
                        .show_ui(ui, |ui| {
                            for style in [CutStyle::None, CutStyle::Frame, CutStyle::Guillotine] {
                                ui.selectable_value(&mut settings.cut_style, style, style.label());
                            }
                        });
                });
            });
            ui.label(
                RichText::new("Garis bingkai membantu memotong polaroid putih di kertas putih.")
                    .size(10.5)
                    .color(theme::dim()),
            );
        });
    }

    fn polaroid_quality_card(&mut self, ui: &mut egui::Ui) {
        let settings = &mut self.polaroid.settings;
        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Print, "Kualitas & Teks");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Resolusi").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut idx = match settings.dpi {
                        0..=199 => 0,
                        200..=449 => 1,
                        _ => 2,
                    };
                    theme::segmented_rtl(ui, &mut idx, &["150", "300", "600"]);
                    settings.dpi = match idx {
                        0 => 150,
                        2 => 600,
                        _ => 300,
                    };
                });
            });
            ui.label(
                RichText::new("DPI lebih tinggi menghasilkan PDF lebih besar tetapi lebih tajam.")
                    .size(10.5)
                    .color(theme::dim()),
            );

            ui.add_space(10.0);
            ui.add_enabled_ui(settings.bottom_band, |ui| {
                ui.checkbox(
                    &mut settings.caption_enabled,
                    RichText::new("Teks bawaan di pita bawah").size(12.0),
                );
                ui.add_space(4.0);
                ui.add_enabled(
                    settings.caption_enabled,
                    egui::TextEdit::singleline(&mut settings.caption)
                        .hint_text("Contoh: Cetakin Studio · 2026")
                        .desired_width(f32::INFINITY),
                );
                ui.label(
                    RichText::new(
                        "Teks per foto (di bawah daftar foto) akan didahulukan. Teks ini hanya cadangan.",
                    )
                    .size(10.5)
                    .color(theme::dim()),
                );
            });
            if !settings.bottom_band {
                ui.label(
                    RichText::new(
                        "Pita bawah dimatikan — teks tidak dicetak dan foto mengisi bingkai.",
                    )
                    .size(10.5)
                    .color(theme::dim()),
                );
            }
        });
    }

    // -------------------------------------------------------------- preview

    fn polaroid_preview_panel(
        &mut self,
        ui: &mut egui::Ui,
        layout: &SheetLayout,
        page_count: usize,
    ) {
        theme::card().show(ui, |ui| {
            let viewport_h = ui.available_height();
            egui::ScrollArea::vertical()
                .id_salt("polaroid-preview-scroll")
                .auto_shrink([false, false])
                .max_height(viewport_h)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Pratinjau")
                                .size(14.0)
                                .strong()
                                .color(theme::text()),
                        );

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Fit").size(11.5))
                                        .min_size(Vec2::new(34.0, 26.0))
                                        .corner_radius(CornerRadius::same(7)),
                                )
                                .clicked()
                            {
                                self.polaroid.zoom = 1.0;
                                self.polaroid.pan = Vec2::ZERO;
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("+").size(14.0))
                                        .min_size(Vec2::new(26.0, 26.0))
                                        .corner_radius(CornerRadius::same(7)),
                                )
                                .clicked()
                            {
                                self.polaroid.zoom = (self.polaroid.zoom * 1.15).min(3.0);
                            }
                            ui.label(
                                RichText::new(format!("{:.0}%", self.polaroid.zoom * 100.0))
                                    .size(11.0)
                                    .color(theme::muted()),
                            );
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("−").size(14.0))
                                        .min_size(Vec2::new(26.0, 26.0))
                                        .corner_radius(CornerRadius::same(7)),
                                )
                                .clicked()
                            {
                                self.polaroid.zoom = (self.polaroid.zoom / 1.15).max(0.6);
                                if self.polaroid.zoom <= 1.0 {
                                    self.polaroid.pan = Vec2::ZERO;
                                }
                            }
                            ui.checkbox(&mut self.show_guides, RichText::new("Garis").size(11.5));
                        });
                    });

                    ui.add_space(9.0);
                    let canvas_h = (viewport_h - 224.0).clamp(120.0, 520.0);
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), canvas_h),
                        Sense::click_and_drag(),
                    );
                    self.draw_polaroid_canvas(ui, rect, response, layout);

                    ui.add_space(9.0);
                    self.polaroid_stats_strip(ui, layout, page_count);
                    ui.add_space(8.0);
                    self.polaroid_photo_strip(ui, layout, page_count);
                    ui.add_space(4.0);
                });
        });
    }

    fn draw_polaroid_canvas(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: egui::Response,
        layout: &SheetLayout,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(14), theme::canvas());

        let dot_color = if theme::is_dark() {
            Color32::from_rgba_unmultiplied(255, 255, 255, 10)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 14)
        };
        let step = 22.0;
        let mut y = rect.top() + step;
        while y < rect.bottom() {
            let mut x = rect.left() + step;
            while x < rect.right() {
                painter.circle_filled(egui::pos2(x, y), 1.0, dot_color);
                x += step;
            }
            y += step;
        }

        if response.dragged() && self.polaroid.zoom > 1.01 {
            self.polaroid.pan += response.drag_delta();
        }
        if response.hovered() {
            let (scroll, zoom_mod) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.modifiers.ctrl || i.modifiers.command,
                )
            });
            if zoom_mod && scroll.abs() > 0.5 {
                let old = self.polaroid.zoom;
                self.polaroid.zoom = (self.polaroid.zoom * (1.0 + scroll * 0.0015)).clamp(0.6, 3.0);
                if self.polaroid.zoom <= 1.0 || old <= 1.0 {
                    self.polaroid.pan = Vec2::ZERO;
                }
            }
        }

        let pw = layout.page_w_mm;
        let ph = layout.page_h_mm;
        let fit = ((rect.width() - 72.0) / pw)
            .min((rect.height() - 66.0) / ph)
            .max(0.3);
        let scale = fit * self.polaroid.zoom;
        let page_size = Vec2::new(pw * scale, ph * scale);
        let pan = if self.polaroid.zoom > 1.01 {
            self.polaroid.pan
        } else {
            Vec2::ZERO
        };
        let page = egui::Rect::from_center_size(rect.center() + pan, page_size);
        let painter = painter.with_clip_rect(rect);

        painter.rect_filled(
            page.translate(Vec2::new(0.0, 9.0)).expand(3.0),
            CornerRadius::same(3),
            Color32::from_black_alpha(if theme::is_dark() { 110 } else { 52 }),
        );
        painter.rect_filled(page, CornerRadius::same(2), Color32::WHITE);

        let label = format!(
            "Polaroid {} · {:.1} × {:.1} cm",
            self.polaroid.settings.preset.short_label(),
            pw / 10.0,
            ph / 10.0
        );
        painter.text(
            page.left_top() + Vec2::new(0.0, -7.0),
            Align2::LEFT_BOTTOM,
            label,
            FontId::proportional(10.5),
            theme::muted(),
        );
        let page_count = polaroid::page_count(&self.photos, layout);
        if !self.photos.is_empty() && page_count > 1 {
            painter.text(
                page.right_top() + Vec2::new(0.0, -7.0),
                Align2::RIGHT_BOTTOM,
                format!(
                    "Halaman {} / {}",
                    self.polaroid.preview_page + 1,
                    page_count
                ),
                FontId::proportional(10.5),
                theme::accent(),
            );
        }

        let mm = |x: f32, y: f32| egui::pos2(page.left() + x * scale, page.top() + y * scale);

        let margins = self.polaroid.settings.sheet_settings().base_margins();
        if margins.horizontal() < pw && margins.vertical() < ph {
            let guide = egui::Rect::from_min_max(
                mm(margins.left_mm, margins.top_mm),
                mm(pw - margins.right_mm, ph - margins.bottom_mm),
            );
            crate::ui_common::dashed_rect(
                &painter,
                guide,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 128, 140, 150)),
            );
        }

        let settings = self.polaroid.settings.clone();
        let frame = settings.frame();
        let frame_color = settings.frame_color.egui_color();
        let text_color = settings.frame_color.egui_text_color();
        let border_color = match settings.frame_color {
            FrameColor::White => Color32::from_rgb(224, 226, 230),
            FrameColor::Black => Color32::from_rgb(40, 40, 44),
            FrameColor::Cream => Color32::from_rgb(226, 218, 198),
        };
        let captions: HashMap<PathBuf, String> = self
            .photos
            .iter()
            .map(|p| (p.path.clone(), p.caption.clone()))
            .collect();
        let slots = polaroid::slots_for_page(&self.photos, layout, self.polaroid.preview_page);
        let filled: Vec<bool> = layout
            .cells
            .iter()
            .enumerate()
            .map(|(i, _)| slots.get(i).and_then(|p| p.as_ref()).is_some())
            .collect();
        let ctx = ui.ctx().clone();
        let has_photos = !self.photos.is_empty();

        for (i, cell) in layout.cells.iter().enumerate() {
            // Halaman terakhir boleh berisi lebih sedikit polaroid.
            if has_photos && i >= slots.len() {
                break;
            }
            let frame_rect = egui::Rect::from_min_max(
                mm(cell.x_mm, cell.y_mm),
                mm(cell.x_mm + cell.w_mm, cell.y_mm + cell.h_mm),
            )
            .shrink(0.2);
            painter.rect_filled(frame_rect, CornerRadius::same(1), frame_color);
            painter.rect_stroke(
                frame_rect,
                CornerRadius::same(1),
                Stroke::new(0.6, border_color),
                StrokeKind::Inside,
            );

            let image_rect = egui::Rect::from_min_max(
                mm(cell.x_mm + frame.image_x_mm, cell.y_mm + frame.image_y_mm),
                mm(
                    cell.x_mm + frame.image_x_mm + frame.image_w_mm,
                    cell.y_mm + frame.image_y_mm + frame.image_h_mm,
                ),
            );

            let photo = slots.get(i).and_then(|p| p.as_ref());
            match photo.and_then(|p| self.texture_for_rotated(&ctx, &p.path, p.rotation)) {
                Some(tex) => {
                    crate::ui_common::paint_photo(&painter, image_rect, &tex, settings.fit);
                }
                None => {
                    painter.rect_filled(
                        image_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgb(240, 242, 245),
                    );
                    if image_rect.width() > 44.0 && image_rect.height() > 34.0 {
                        theme::icon(
                            &painter,
                            egui::Rect::from_center_size(image_rect.center(), Vec2::splat(16.0)),
                            theme::Icon::Photo,
                            Color32::from_rgb(170, 176, 186),
                            1.3,
                        );
                    }
                }
            }

            if let Some(photo) = photo {
                if settings.bottom_band {
                    if let Some(text) = polaroid::resolved_caption(&settings, &captions, photo) {
                        let max_w = (image_rect.width() - 2.0).max(4.0);
                        let mut size = (frame.bottom_mm() * 0.42 * scale).clamp(4.0, 22.0);
                        let mut galley = painter.layout_no_wrap(
                            text.to_string(),
                            FontId::proportional(size),
                            text_color,
                        );
                        if galley.size().x > max_w {
                            size *= (max_w / galley.size().x).clamp(0.2, 1.0);
                            galley = painter.layout_no_wrap(
                                text.to_string(),
                                FontId::proportional(size.max(4.0)),
                                text_color,
                            );
                        }
                        let center = egui::pos2(
                            image_rect.center().x,
                            frame_rect.bottom() - frame.bottom_mm() * scale / 2.0,
                        );
                        painter.galley(center - galley.size() / 2.0, galley, text_color);
                    }
                }
            }
        }

        if self.show_guides {
            let accent = theme::accent();
            for (x0, y0, x1, y1) in crate::layout::cut_segments_filtered(
                layout,
                self.polaroid.settings.cut_style,
                Some(&filled),
            ) {
                painter.extend(egui::Shape::dashed_line(
                    &[mm(x0, y0), mm(x1, y1)],
                    Stroke::new(1.0, accent),
                    4.0,
                    4.0,
                ));
            }
        }

        if self.photos.is_empty() {
            let box_rect = egui::Rect::from_center_size(page.center(), Vec2::new(250.0, 94.0));
            painter.rect_filled(
                box_rect,
                CornerRadius::same(12),
                Color32::from_rgba_unmultiplied(255, 255, 255, 242),
            );
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(12),
                Stroke::new(1.0, theme::accent()),
                StrokeKind::Inside,
            );
            painter.text(
                box_rect.center() - Vec2::new(0.0, 15.0),
                Align2::CENTER_CENTER,
                "Impor foto untuk mulai",
                FontId::proportional(14.0),
                Color32::from_rgb(0x24, 0x1f, 0x36),
            );
            painter.text(
                box_rect.center() + Vec2::new(0.0, 10.0),
                Align2::CENTER_CENTER,
                "atau jatuhkan file ke jendela ini",
                FontId::proportional(11.0),
                Color32::from_rgb(0x6b, 0x64, 0x86),
            );
        }
    }

    fn polaroid_stats_strip(&mut self, ui: &mut egui::Ui, layout: &SheetLayout, page_count: usize) {
        let frame = self.polaroid.settings.frame();
        let total = self.auto_total_pieces();
        let capacity = layout.cells.len();
        let start = self.polaroid.preview_page.saturating_mul(capacity.max(1));
        let filled = total.saturating_sub(start).min(capacity);
        let margin_label = self
            .polaroid
            .settings
            .sheet_settings()
            .base_margins()
            .label();

        egui::Frame::new()
            .fill(theme::input())
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    stat_text(
                        ui,
                        &format!("{filled} / {capacity} polaroid"),
                        theme::accent(),
                        true,
                    );
                    stat_sep(ui);
                    stat_text(ui, &margin_label, theme::muted(), false);
                    stat_sep(ui);
                    stat_text(
                        ui,
                        &format!(
                            "Area {:.1} × {:.1} cm",
                            layout.used_w_mm / 10.0,
                            layout.used_h_mm / 10.0
                        ),
                        theme::muted(),
                        false,
                    );
                    stat_sep(ui);
                    stat_text(
                        ui,
                        &format!(
                            "Halaman {} / {}",
                            self.polaroid.preview_page + 1,
                            page_count
                        ),
                        theme::muted(),
                        false,
                    );
                    if let Some(dpi) = self.polaroid_min_dpi(layout) {
                        let (label, level) = image_utils::dpi_quality(dpi);
                        let color = match level {
                            0 => theme::accent(),
                            1 => theme::yellow(),
                            2 => theme::orange(),
                            _ => theme::red(),
                        };
                        stat_sep(ui);
                        stat_text(ui, &format!("{dpi:.0} DPI · {label}"), color, false);
                    }
                    if layout.overflow > 0 {
                        stat_sep(ui);
                        stat_text(
                            ui,
                            &format!("{} tidak muat", layout.overflow),
                            theme::red(),
                            false,
                        );
                    }
                });
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "Bingkai {:.1} × {:.1} cm · area foto {:.1} × {:.1} cm · {} total biji",
                        frame.w_mm / 10.0,
                        frame.h_mm / 10.0,
                        frame.image_w_mm / 10.0,
                        frame.image_h_mm / 10.0,
                        total
                    ))
                    .size(10.5)
                    .color(theme::dim()),
                );
                if let Some(warning) = layout.warnings.first() {
                    ui.label(RichText::new(warning).size(10.5).color(theme::orange()));
                }
            });
    }

    fn polaroid_min_dpi(&self, layout: &SheetLayout) -> Option<f32> {
        let frame = self.polaroid.settings.frame();
        let slots = polaroid::slots_for_page(&self.photos, layout, self.polaroid.preview_page);
        slots
            .iter()
            .filter_map(|photo| {
                let photo = photo.as_ref()?;
                let item = self.photos.iter().find(|p| p.path == photo.path)?;
                let (w, h) = item.oriented_dims();
                Some(image_utils::estimate_dpi(
                    w,
                    h,
                    frame.image_w_mm,
                    frame.image_h_mm,
                    self.polaroid.settings.fit,
                ))
            })
            .reduce(f32::min)
    }

    fn polaroid_photo_strip(&mut self, ui: &mut egui::Ui, layout: &SheetLayout, page_count: usize) {
        let mut page_changed = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("FOTO")
                    .size(10.5)
                    .strong()
                    .color(theme::dim()),
            );
            theme::badge(ui, &format!("{}", self.photos.len()), theme::muted());
            let selected_count = self.selected_photos.len();
            let delete_label = if selected_count > 1 {
                format!("Hapus {selected_count}")
            } else {
                "Hapus aktif".to_string()
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::secondary_button(ui, "+ Impor").clicked() {
                    self.import_photos_dialog();
                }
                if !self.photos.is_empty() && theme::danger_button(ui, &delete_label).clicked() {
                    self.remove_selected_photos();
                }
                if page_count > 1 {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("›").size(16.0))
                                .min_size(Vec2::new(26.0, 26.0)),
                        )
                        .clicked()
                    {
                        self.polaroid.preview_page =
                            (self.polaroid.preview_page + 1).min(page_count - 1);
                        page_changed = true;
                    }
                    ui.label(
                        RichText::new(format!(
                            "Halaman {} / {}",
                            self.polaroid.preview_page + 1,
                            page_count
                        ))
                        .size(11.0)
                        .color(theme::muted()),
                    );
                    if ui
                        .add(
                            egui::Button::new(RichText::new("‹").size(16.0))
                                .min_size(Vec2::new(26.0, 26.0)),
                        )
                        .clicked()
                    {
                        self.polaroid.preview_page = self.polaroid.preview_page.saturating_sub(1);
                        page_changed = true;
                    }
                }
            });
        });

        if page_changed {
            let capacity = layout.cells.len().max(1);
            let start = self.polaroid.preview_page * capacity;
            let mut seen = 0usize;
            let mut target = None;
            for (i, photo) in self.photos.iter().enumerate() {
                seen += photo.copies.max(1) as usize;
                if start < seen {
                    target = Some(i);
                    break;
                }
            }
            if let Some(i) = target {
                self.select_only_photo(i);
            }
        }

        if self.photos.is_empty() {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 62.0), Sense::click());
            let painter = ui.painter();
            let stroke = Stroke::new(1.0, theme::border());
            crate::ui_common::dashed_rect(painter, rect.shrink(1.0), stroke);
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Jatuhkan foto di sini  ·  JPG, PNG, WEBP, TIFF",
                FontId::proportional(11.0),
                theme::dim(),
            );
            if response.clicked() {
                self.import_photos_dialog();
            }
            return;
        }

        ui.add_space(6.0);
        let items: Vec<(PathBuf, String, u32, u32, u64, u16)> = self
            .photos
            .iter()
            .map(|p| {
                (
                    p.path.clone(),
                    p.name(),
                    p.dims.0,
                    p.dims.1,
                    p.bytes,
                    p.rotation,
                )
            })
            .collect();
        let mut select = None;
        let mut toggle = None;
        let mut extend = None;
        let mut remove = None;
        let modifiers = ui.input(|i| i.modifiers);

        ScrollArea::horizontal()
            .id_salt("polaroid-photo-strip")
            .max_height(84.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, (path, name, w, h, bytes, rotation)) in items.iter().enumerate() {
                        let tex = self.texture_for_rotated(ui.ctx(), path, *rotation);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(72.0), Sense::click());
                        let active = i == self.active_photo;
                        let selected = self.is_photo_selected(i);
                        let border = if active || selected {
                            Stroke::new(2.0, theme::accent())
                        } else if response.hovered() {
                            Stroke::new(1.0, theme::dim())
                        } else {
                            Stroke::new(1.0, theme::border())
                        };
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(8), theme::input());
                        if let Some(tex) = &tex {
                            let inner = rect.shrink(2.0);
                            let uv = cover_uv(tex.size_vec2(), 1.0);
                            ui.painter().image(tex.id(), inner, uv, Color32::WHITE);
                        } else {
                            theme::icon(
                                ui.painter(),
                                rect.shrink(22.0),
                                theme::Icon::Photo,
                                theme::dim(),
                                1.3,
                            );
                        }
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(8),
                            border,
                            StrokeKind::Inside,
                        );
                        if selected {
                            let badge = egui::Rect::from_min_size(
                                rect.right_top() + Vec2::new(-20.0, 4.0),
                                Vec2::splat(15.0),
                            );
                            ui.painter()
                                .circle_filled(badge.center(), 7.0, theme::accent());
                            theme::icon(
                                ui.painter(),
                                badge,
                                theme::Icon::Check,
                                theme::on_accent(),
                                1.6,
                            );
                        }
                        if active {
                            let dot = rect.left_top() + Vec2::new(8.0, 8.0);
                            ui.painter()
                                .circle_filled(dot, 3.5, theme::accent());
                            ui.painter().circle_stroke(
                                dot,
                                3.5,
                                Stroke::new(1.0, Color32::WHITE),
                            );
                        }
                        if *rotation != 0 {
                            let badge = egui::Rect::from_min_size(
                                rect.left_bottom() + Vec2::new(4.0, -19.0),
                                Vec2::new(32.0, 15.0),
                            );
                            ui.painter().rect_filled(
                                badge,
                                CornerRadius::same(4),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 175),
                            );
                            ui.painter().text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                format!("{rotation}°"),
                                FontId::proportional(9.0),
                                Color32::WHITE,
                            );
                        }
                        let mut tooltip = format!(
                            "{name}\n{w} × {h} px · {}\nKlik untuk memilih · Ctrl/Shift+klik untuk pilih banyak · klik kanan untuk menghapus",
                            image_utils::format_bytes(*bytes)
                        );
                        let copies = self
                            .photos
                            .get(i)
                            .map(|p| p.copies.max(1))
                            .unwrap_or(1);
                        if copies > 1 {
                            tooltip.push_str(&format!("\n{copies} biji"));
                        }
                        let response = response.on_hover_text(tooltip);
                        if response.clicked() {
                            if modifiers.shift {
                                extend = Some(i);
                            } else if modifiers.command {
                                toggle = Some(i);
                            } else {
                                select = Some(i);
                            }
                        }
                        if response.secondary_clicked() {
                            remove = Some(i);
                        }
                    }

                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(72.0), Sense::click());
                    crate::ui_common::dashed_rect(
                        ui.painter(),
                        rect.shrink(1.0),
                        Stroke::new(1.0, theme::border()),
                    );
                    theme::icon(
                        ui.painter(),
                        egui::Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
                        theme::Icon::Add,
                        theme::muted(),
                        1.5,
                    );
                    if response.clicked() {
                        self.import_photos_dialog();
                    }
                });
            });

        let capacity = layout.cells.len().max(1);
        if let Some(i) = select {
            self.select_only_photo(i);
            self.polaroid.preview_page = self.auto_first_piece(i) / capacity;
        }
        if let Some(i) = toggle {
            self.toggle_photo_selection(i);
            self.polaroid.preview_page = self.auto_first_piece(i) / capacity;
        }
        if let Some(i) = extend {
            self.extend_photo_selection(i);
            self.polaroid.preview_page = self.auto_first_piece(i) / capacity;
        }
        if let Some(i) = remove {
            self.remove_photo(i);
            return;
        }

        if self.photos.len() > 1 {
            ui.horizontal(|ui| {
                let selected_count = self.selected_photos.len();
                if selected_count > 1 {
                    ui.label(
                        RichText::new(format!("{selected_count} foto dipilih"))
                            .size(10.0)
                            .color(theme::accent()),
                    );
                } else {
                    ui.label(
                        RichText::new("Ctrl/Shift+klik untuk memilih beberapa foto")
                            .size(10.0)
                            .color(theme::dim()),
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let all_selected =
                        !self.photos.is_empty() && selected_count == self.photos.len();
                    let label = if all_selected {
                        "Batalkan"
                    } else {
                        "Pilih semua"
                    };
                    if compact_button(ui, label) {
                        if all_selected {
                            self.clear_photo_selection();
                        } else {
                            self.select_all_photos();
                        }
                    }
                });
            });
        }

        if !self.photos.is_empty() {
            let targets = self.action_indices();
            let target_count = targets.len();
            let current_rotation = self
                .photos
                .get(self.active_photo)
                .map(|p| p.rotation)
                .unwrap_or(0);
            let mut rotate_by = 0;
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                let label = if target_count > 1 {
                    format!("Rotasi {target_count} foto")
                } else {
                    "Rotasi".to_string()
                };
                ui.label(RichText::new(label).size(10.5).color(theme::muted()));
                if compact_button(ui, "-90°") {
                    rotate_by = -90;
                }
                if compact_button(ui, "+90°") {
                    rotate_by = 90;
                }
                theme::badge(ui, &format!("{current_rotation}°"), theme::muted());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let first = targets.first().copied();
                    let mixed = first.is_some_and(|f| {
                        targets
                            .iter()
                            .any(|&i| self.photos[i].copies != self.photos[f].copies)
                    });
                    let mut value = first.map(|f| self.photos[f].copies.max(1)).unwrap_or(1);
                    let response = ui.add(
                        egui::DragValue::new(&mut value)
                            .speed(0.2)
                            .range(1..=100)
                            .suffix(" biji"),
                    );
                    if response.changed() {
                        self.set_selected_copies(value);
                    }
                    if mixed {
                        ui.label(RichText::new("campur").size(9.5).color(theme::dim()));
                    }
                    ui.label(RichText::new("Jumlah").size(10.5).color(theme::muted()));
                });
            });
            if rotate_by != 0 {
                self.rotate_selected(rotate_by);
            }
            if let Some(photo) = self.photos.get_mut(self.active_photo) {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Teks bawah").size(10.5).color(theme::muted()));
                    ui.add(
                        egui::TextEdit::singleline(&mut photo.caption)
                            .hint_text("Kosongkan untuk memakai teks bawaan")
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.label(
                    RichText::new(
                        "Naikkan \"Jumlah\" untuk mencetak foto yang sama berulang — tidak perlu foto berbeda.",
                    )
                    .size(10.0)
                    .color(theme::dim()),
                );
            }
        }
    }

    // -------------------------------------------------------------- actions

    pub fn polaroid_export_pdf_dialog(&mut self) {
        if self.photos.is_empty() {
            self.toast_error(
                "Belum ada foto",
                "Impor foto terlebih dahulu sebelum menyimpan PDF polaroid.",
            );
            return;
        }
        let layout = polaroid::compute_layout(&self.polaroid.settings);
        if layout.cells.is_empty() {
            self.toast_error(
                "Tidak ada yang bisa dicetak",
                "Periksa ukuran polaroid, margin, dan ukuran kertas.",
            );
            return;
        }
        let paper = self
            .polaroid
            .settings
            .paper
            .label()
            .split("  (")
            .next()
            .unwrap_or("kertas");
        let default_name = format!(
            "cetakin-polaroid-{}-{}.pdf",
            safe_slug(self.polaroid.settings.preset.short_label()),
            safe_slug(paper)
        );
        let mut dialog = rfd::FileDialog::new()
            .set_title("Simpan lembar polaroid sebagai PDF")
            .set_file_name(&default_name)
            .add_filter("PDF", &["pdf"]);
        if let Some(dir) = self
            .active_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
        {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            self.export_polaroid_to(path);
        }
    }

    pub fn polaroid_print_now(&mut self) {
        if self.photos.is_empty() {
            self.toast_error("Belum ada foto", "Impor foto terlebih dahulu.");
            return;
        }
        let settings = self.polaroid.settings.clone();
        let layout = polaroid::compute_layout(&settings);
        if layout.cells.is_empty() {
            self.toast_error(
                "Tidak ada yang bisa dicetak",
                "Periksa ukuran polaroid dan margin.",
            );
            return;
        }
        let pages = polaroid::pages(&self.photos, &layout);
        let captions = self.polaroid_captions();
        let path = temp_pdf("polaroid");
        let tools = self.tools.clone();
        let print_path = path.clone();
        let page_count = pages.len();
        self.start_job("Menyiapkan cetak polaroid", JobTag::Print, move |ctx| {
            let mut cb = {
                let ctx = ctx.clone();
                move |p: f32, m: &str| ctx.progress(p, m)
            };
            polaroid::export_pdf(&print_path, &settings, &layout, &pages, &captions, &mut cb)?;
            ctx.progress(0.96, "Mengirim ke printer…");
            let note = convert::print_pdf(&print_path, &tools)?;
            Ok(JobResult {
                title: "Polaroid siap dicetak".to_string(),
                note: format!("{page_count} halaman. {note}"),
                files: vec![print_path],
            })
        });
    }

    fn export_polaroid_to(&mut self, path: PathBuf) {
        let settings = self.polaroid.settings.clone();
        let layout = polaroid::compute_layout(&settings);
        let pages = polaroid::pages(&self.photos, &layout);
        let captions = self.polaroid_captions();
        let page_count = pages.len();
        let output = path.clone();
        self.start_job("Menyimpan PDF polaroid", JobTag::Sheet, move |ctx| {
            let mut cb = {
                let ctx = ctx.clone();
                move |p: f32, m: &str| ctx.progress(p, m)
            };
            polaroid::export_pdf(&output, &settings, &layout, &pages, &captions, &mut cb)?;
            Ok(JobResult {
                title: "PDF polaroid berhasil disimpan".to_string(),
                note: format!(
                    "{page_count} halaman · {:.1} MB",
                    std::fs::metadata(&output)
                        .map(|m| m.len() as f64 / 1_048_576.0)
                        .unwrap_or(0.0)
                ),
                files: vec![output],
            })
        });
    }

    fn polaroid_captions(&self) -> HashMap<PathBuf, String> {
        self.photos
            .iter()
            .map(|p| (p.path.clone(), p.caption.clone()))
            .collect()
    }
}

fn stat_text(ui: &mut egui::Ui, text: &str, color: Color32, strong: bool) {
    let mut rich = RichText::new(text).size(11.0).color(color);
    if strong {
        rich = rich.strong();
    }
    ui.label(rich);
}

fn stat_sep(ui: &mut egui::Ui) {
    ui.label(RichText::new("·").size(11.0).color(theme::dim()));
}

fn compact_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(11.0).color(theme::text()))
            .fill(theme::input())
            .stroke(Stroke::new(1.0, theme::border()))
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 26.0)),
    )
    .clicked()
}
