use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::{CetakinApp, JobResult, JobTag};
use crate::convert;
use crate::image_utils;
use crate::layout::{self, SheetLayout};
use crate::model::{
    CutStyle, ImageFit, MarginPreset, PageOrientation, PaperPreset, PhotoPreset, PhotoSize,
    SheetMode,
};
use crate::pdf_export;
use crate::theme;
use crate::ui_common::{card_title, cover_uv, drag_cm, label_value, margin_editor};
use crate::util::{safe_slug, temp_pdf};

enum PacketRowAction {
    Remove(usize),
    Duplicate(usize),
}

impl CetakinApp {
    // -------------------------------------------------------------- layout

    pub fn sheet_tab(&mut self, ui: &mut egui::Ui) {
        let layout = layout::compute(&self.settings);
        if self.preview_page >= self.page_count() {
            self.preview_page = self.page_count().saturating_sub(1);
        }
        egui::Panel::left("cetakin-sheet-settings")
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
                    .id_salt("sheet-settings-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.settings_panel(ui, &layout);
                        ui.add_space(8.0);
                    });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::TRANSPARENT))
            .show(ui, |ui| self.preview_panel(ui, &layout));
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        let before = self.settings.clone();

        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Page, "Kertas & Orientasi");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Kertas").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("paper-preset")
                        .width(224.0)
                        .selected_text(self.settings.paper.label())
                        .show_ui(ui, |ui| {
                            for preset in PaperPreset::ALL {
                                ui.selectable_value(
                                    &mut self.settings.paper,
                                    preset,
                                    preset.label(),
                                );
                            }
                        });
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Orientasi").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut sel = match self.settings.orientation {
                        PageOrientation::Portrait => 0,
                        PageOrientation::Landscape => 1,
                        PageOrientation::Auto => 2,
                    };
                    theme::segmented_rtl(ui, &mut sel, &["Potret", "Mendatar", "Otomatis"]);
                    if sel
                        != match self.settings.orientation {
                            PageOrientation::Portrait => 0,
                            PageOrientation::Landscape => 1,
                            PageOrientation::Auto => 2,
                        }
                    {
                        self.settings.orientation = match sel {
                            1 => PageOrientation::Landscape,
                            2 => PageOrientation::Auto,
                            _ => PageOrientation::Portrait,
                        };
                    }
                });
            });

            if self.settings.paper == PaperPreset::Custom {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Lebar").size(12.0).color(theme::muted()));
                    drag_cm(ui, &mut self.settings.custom_paper_w_mm, 72.0);
                    ui.label(RichText::new("Tinggi").size(12.0).color(theme::muted()));
                    drag_cm(ui, &mut self.settings.custom_paper_h_mm, 72.0);
                });
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                theme::badge(
                    ui,
                    &format!(
                        "{:.1} × {:.1} cm",
                        layout.page_w_mm / 10.0,
                        layout.page_h_mm / 10.0
                    ),
                    theme::accent(),
                );
                if self.settings.orientation == PageOrientation::Auto {
                    theme::badge(ui, "Orientasi dipilih otomatis", theme::blue());
                }
            });
        });

        ui.add_space(12.0);

        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Photo, "Ukuran Foto");
            ui.add_space(10.0);

            let mut mode = match self.settings.mode {
                SheetMode::Single => 0,
                SheetMode::Auto => 1,
                SheetMode::Packet => 2,
            };
            theme::segmented(ui, &mut mode, &["Satuan", "Otomatis", "Manual"]);
            self.settings.mode = match mode {
                0 => SheetMode::Single,
                1 => SheetMode::Auto,
                _ => SheetMode::Packet,
            };

            ui.add_space(10.0);
            match self.settings.mode {
                SheetMode::Single => self.single_photo_controls(ui, layout),
                SheetMode::Auto => self.auto_photo_controls(ui, layout),
                SheetMode::Packet => self.packet_controls(ui, layout),
            }
        });

        ui.add_space(12.0);

        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Tools, "Margin & Potong");
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Margin").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("margin-preset")
                        .width(220.0)
                        .selected_text(self.settings.margin_preset.label())
                        .show_ui(ui, |ui| {
                            for preset in MarginPreset::ALL {
                                ui.selectable_value(
                                    &mut self.settings.margin_preset,
                                    preset,
                                    preset.label(),
                                );
                            }
                        });
                });
            });

            let base_margins = self.settings.base_margins();
            if let Some(edit) = margin_editor(ui, base_margins, "sheet-margin-editor") {
                self.settings.margin_preset = if edit.is_full_bleed {
                    MarginPreset::None
                } else {
                    MarginPreset::Custom
                };
                self.settings.custom_margins = edit.margins;
            }

            ui.add_space(8.0);
            let current_margins = self.settings.base_margins();
            let full_bleed =
                current_margins.horizontal() <= 0.001 && current_margins.vertical() <= 0.001;
            ui.add_enabled_ui(!full_bleed, |ui| {
                ui.checkbox(
                    &mut self.settings.auto_center,
                    RichText::new("Pusatkan grid otomatis (seperti Word)").size(12.0),
                )
                .on_disabled_hover_text(
                    "Tanpa margin: grid selalu dimulai dari pojok kiri-atas agar sisa kertas tetap utuh.",
                );
            });
            ui.add_space(4.0);
            ui.checkbox(
                &mut self.settings.justify,
                RichText::new("Regangkan ke seluruh kertas (tidak ada sisa)").size(12.0),
            )
            .on_hover_text(
                "Sebarkan jarak antar foto secara merata agar foto mengisi penuh \
                 area cetak tanpa menyisakan kertas kosong di kanan atau bawah. \
                 Sangat berguna untuk percetakan agar tidak rugi kertas.",
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Jarak antar foto")
                        .size(12.0)
                        .color(theme::muted()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.settings.gap_mm)
                            .speed(0.1)
                            .range(0.0..=15.0)
                            .fixed_decimals(1)
                            .suffix(" mm"),
                    )
                    .on_hover_text("Klik lalu ketik angka untuk mengisi jarak secara presisi.");
                });
            });
            ui.add(egui::Slider::new(&mut self.settings.gap_mm, 0.0..=15.0).show_value(false));
            ui.label(
                RichText::new("Ruang kosong antar sel foto. 0 mm berarti foto saling menempel.")
                    .size(10.5)
                    .color(theme::dim()),
            );

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Garis potong")
                        .size(12.0)
                        .color(theme::muted()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("cut-style")
                        .width(200.0)
                        .selected_text(self.settings.cut_style.label())
                        .show_ui(ui, |ui| {
                            for style in [CutStyle::None, CutStyle::Frame, CutStyle::Guillotine] {
                                ui.selectable_value(
                                    &mut self.settings.cut_style,
                                    style,
                                    style.label(),
                                );
                            }
                        });
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Resolusi").size(12.0).color(theme::muted()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("dpi")
                        .width(110.0)
                        .selected_text(format!("{} DPI", self.settings.dpi))
                        .show_ui(ui, |ui| {
                            for dpi in [150u32, 300, 600] {
                                ui.selectable_value(
                                    &mut self.settings.dpi,
                                    dpi,
                                    format!("{dpi} DPI"),
                                );
                            }
                        });
                });
            });

            ui.add_space(8.0);
            ui.checkbox(
                &mut self.settings.footer_enabled,
                RichText::new("Tulis footer / nama studio").size(12.0),
            );
            if self.settings.footer_enabled {
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings.footer)
                        .hint_text("Contoh: Studio Cahaya · 0812xxxx")
                        .desired_width(f32::INFINITY),
                );
            }

            ui.add_space(10.0);
            ui.label(
                RichText::new(format!(
                    "Margin efektif (termasuk pergeseran pusat otomatis): {}",
                    layout.margin_label()
                ))
                .size(10.5)
                .color(theme::dim()),
            );
        });

        ui.add_space(12.0);

        theme::card().show(ui, |ui| {
            card_title(ui, theme::Icon::Check, "Ringkasan Lembar");
            ui.add_space(9.0);
            let photos_in_page = if self.settings.mode == SheetMode::Auto {
                let capacity = layout.cells.len();
                self.auto_total_pieces()
                    .saturating_sub(self.preview_page.saturating_mul(capacity))
                    .min(capacity)
            } else {
                layout.cells.len()
            };
            label_value(ui, "Foto di halaman", &photos_in_page.to_string());
            label_value(
                ui,
                "Kapasitas maksimum",
                &layout.capacity.max(layout.cells.len()).to_string(),
            );
            label_value(ui, "Halaman PDF", &self.page_count().to_string());
            if layout.overflow > 0 {
                ui.add_space(4.0);
                theme::badge(
                    ui,
                    &format!("{} foto tidak muat", layout.overflow),
                    theme::red(),
                );
            }
            if let Some(dpi) = self.min_dpi(layout) {
                ui.add_space(6.0);
                let (label, level) = image_utils::dpi_quality(dpi);
                let color = match level {
                    0 => theme::accent(),
                    1 => theme::yellow(),
                    2 => theme::orange(),
                    _ => theme::red(),
                };
                ui.horizontal(|ui| {
                    theme::badge(ui, &format!("Min. {:.0} DPI · {label}", dpi), color);
                });
            }
            ui.add_space(8.0);
            if self.photos.is_empty() {
                ui.label(
                    RichText::new("Belum ada foto. Impor foto atau jatuhkan ke jendela.")
                        .size(11.0)
                        .color(theme::muted()),
                );
            } else if self.confirm_clear {
                ui.label(
                    RichText::new("Hapus semua foto dari daftar?")
                        .size(11.5)
                        .color(theme::red()),
                );
                ui.horizontal(|ui| {
                    if theme::danger_button(ui, "Ya, hapus").clicked() {
                        self.clear_photos();
                    }
                    if theme::secondary_button(ui, "Batal").clicked() {
                        self.confirm_clear = false;
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    if theme::secondary_button(ui, "Bersihkan daftar").clicked() {
                        self.confirm_clear = true;
                    }
                    if theme::secondary_button(ui, "Impor foto").clicked() {
                        self.import_photos_dialog();
                    }
                });
            }
        });

        if self.settings != before {
            self.prefs_dirty = true;
        }
    }

    /// Pemilih satu ukuran foto, termasuk ukuran kustom, orientasi, dan badge DPI.
    fn photo_size_picker(&mut self, ui: &mut egui::Ui, layout: &SheetLayout, hint: &str) {
        ui.label(RichText::new(hint).size(12.0).color(theme::muted()));
        ui.add_space(5.0);
        let current = self.settings.photo.preset;
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for preset in PhotoPreset::ALL {
                if preset_chip(ui, preset.short_label(), current == preset) {
                    chosen = Some(preset);
                }
            }
        });
        if let Some(preset) = chosen {
            self.settings.photo = PhotoSize::from_preset(preset);
        }

        if self.settings.photo.preset == PhotoPreset::Custom {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Lebar").size(11.5).color(theme::muted()));
                drag_cm(ui, &mut self.settings.photo.custom_w_mm, 68.0);
                ui.label(RichText::new("Tinggi").size(11.5).color(theme::muted()));
                drag_cm(ui, &mut self.settings.photo.custom_h_mm, 68.0);
            });
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.settings.photo.landscape,
                RichText::new("Mendatar (tukar lebar × tinggi)").size(11.5),
            );
            if let Some(dpi) = self.min_dpi(layout) {
                let (label, level) = image_utils::dpi_quality(dpi);
                let color = match level {
                    0 => theme::accent(),
                    1 => theme::yellow(),
                    2 => theme::orange(),
                    _ => theme::red(),
                };
                theme::badge(ui, &format!("{dpi:.0} DPI · {label}"), color);
            }
        });
    }

    fn fit_picker(&mut self, ui: &mut egui::Ui) {
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Isi bingkai")
                    .size(12.0)
                    .color(theme::muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::ComboBox::from_id_salt("fit-mode")
                    .width(170.0)
                    .selected_text(self.settings.fit.label())
                    .show_ui(ui, |ui| {
                        for fit in [ImageFit::Cover, ImageFit::Contain] {
                            ui.selectable_value(&mut self.settings.fit, fit, fit.label());
                        }
                    });
            });
        });
    }

    fn single_photo_controls(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        self.photo_size_picker(ui, layout, "Pilih ukuran");
        ui.add_space(9.0);
        let mut fill = self.settings.quantity == 0;
        if ui
            .checkbox(
                &mut fill,
                RichText::new("Penuhi halaman otomatis").size(12.0),
            )
            .changed()
        {
            self.settings.quantity = if fill { 0 } else { 4 };
        }
        if self.settings.quantity > 0 {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Jumlah foto")
                        .size(11.5)
                        .color(theme::muted()),
                );
                ui.add(
                    egui::DragValue::new(&mut self.settings.quantity)
                        .speed(0.2)
                        .range(1..=999)
                        .suffix(" lembar"),
                );
            });
        }
        if layout.overflow > 0 {
            ui.label(
                RichText::new(format!(
                    "{} foto melebihi kapasitas halaman.",
                    layout.overflow
                ))
                .size(11.0)
                .color(theme::red()),
            );
        }

        ui.add_space(6.0);
        ui.checkbox(
            &mut self.settings.batch_per_photo,
            RichText::new("Satu halaman per foto (batch)").size(12.0),
        );
        ui.label(
            RichText::new("Cocok untuk mencetak banyak pelanggan sekaligus.")
                .size(10.5)
                .color(theme::dim()),
        );

        self.fit_picker(ui);
    }

    /// Mode otomatis: satu ukuran untuk seluruh lembar, jumlah mengikuti kapasitas.
    fn auto_photo_controls(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        self.photo_size_picker(ui, layout, "Pilih satu ukuran untuk seluruh lembar");

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            theme::badge(
                ui,
                &format!("{} foto per lembar", layout.cells.len()),
                theme::accent(),
            );
            if !self.photos.is_empty() {
                theme::badge(
                    ui,
                    &format!("{} biji", self.auto_total_pieces()),
                    theme::blue(),
                );
                if self.page_count() > 1 {
                    theme::badge(ui, &format!("{} halaman", self.page_count()), theme::blue());
                }
            }
        });
        ui.label(
            RichText::new("Semua foto yang diimpor ikut dicetak. Atur berapa biji tiap foto.")
                .size(10.5)
                .color(theme::dim()),
        );
        ui.label(
            RichText::new("Untuk mencampur beberapa ukuran, gunakan mode Manual.")
                .size(10.5)
                .color(theme::dim()),
        );

        if !self.photos.is_empty() {
            ui.add_space(9.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Jumlah biji per foto")
                        .size(11.0)
                        .color(theme::muted()),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::secondary_button(ui, "Semua 1 biji").clicked() {
                        for photo in &mut self.photos {
                            photo.copies = 1;
                        }
                    }
                });
            });
            ui.add_space(3.0);
            ui.label(
                RichText::new(
                    "1 biji = satu foto dicetak sekali. Biji diatur otomatis ke halaman.",
                )
                .size(10.0)
                .color(theme::dim()),
            );
            let names: Vec<String> = self.photos.iter().map(|p| p.name()).collect();
            ScrollArea::vertical()
                .id_salt("auto-copies")
                .max_height(148.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        ui.horizontal(|ui| {
                            theme::badge(ui, &format!("{}", i + 1), theme::muted());
                            ui.label(
                                RichText::new(short_name(name, 18))
                                    .size(10.5)
                                    .color(theme::text()),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add(
                                    egui::DragValue::new(&mut self.photos[i].copies)
                                        .speed(0.2)
                                        .range(1..=100)
                                        .suffix(" biji"),
                                );
                            });
                        });
                    }
                });
        }

        self.fit_picker(ui);
    }

    fn packet_controls(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        ui.label(
            RichText::new("Gabungkan beberapa ukuran dalam satu lembar.")
                .size(11.0)
                .color(theme::dim()),
        );
        ui.add_space(7.0);

        ui.checkbox(
            &mut self.settings.packet_auto_fill,
            RichText::new("Isi sisa halaman otomatis").size(12.0),
        );
        ui.label(
            RichText::new(
                "Jumlah di bawah menjadi minimum; sisa kertas diisi otomatis tanpa melebihi halaman.",
            )
            .size(10.5)
            .color(theme::dim()),
        );
        ui.add_space(8.0);

        let photo_names: Vec<String> = self
            .photos
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}  ·  {}", i + 1, p.name()))
            .collect();
        let mut action: Option<PacketRowAction> = None;
        let auto = self.settings.packet_auto_fill;
        let count = self.settings.packet.len();
        for i in 0..count {
            let effective = layout.packet_qty.get(i).copied().unwrap_or(0);
            egui::Frame::new()
                .fill(theme::input())
                .corner_radius(CornerRadius::same(10))
                .stroke(Stroke::new(1.0, theme::border_soft()))
                .inner_margin(Margin::symmetric(10, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let item = &mut self.settings.packet[i];
                        egui::ComboBox::from_id_salt(("packet-size", i))
                            .width(132.0)
                            .selected_text(item.size.preset.short_label())
                            .show_ui(ui, |ui| {
                                for preset in PhotoPreset::ALL {
                                    ui.selectable_value(
                                        &mut item.size.preset,
                                        preset,
                                        preset.label(),
                                    );
                                }
                            });
                        ui.add(
                            egui::DragValue::new(&mut item.qty)
                                .speed(0.2)
                                .range(1..=200)
                                .suffix("×"),
                        );
                        if auto {
                            let base = item.qty as usize;
                            let color = if effective > base {
                                theme::accent()
                            } else {
                                theme::muted()
                            };
                            ui.label(
                                RichText::new(format!("→ {effective}×"))
                                    .size(10.5)
                                    .strong()
                                    .color(color),
                            )
                            .on_hover_text(if effective > base {
                                format!("{base}× dasar + {}× tambahan otomatis", effective - base)
                            } else {
                                "Jumlah mengikuti isi halaman otomatis".to_string()
                            });
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::icon_button(ui, theme::Icon::Trash, "Hapus ukuran").clicked()
                            {
                                action = Some(PacketRowAction::Remove(i));
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Foto").size(10.5).color(theme::muted()));
                        egui::ComboBox::from_id_salt(("packet-photo", i))
                            .width((ui.available_width() - 38.0).max(80.0))
                            .selected_text(
                                self.settings.packet[i]
                                    .photo
                                    .and_then(|p| photo_names.get(p))
                                    .cloned()
                                    .unwrap_or_else(|| "Ikuti foto aktif".to_string()),
                            )
                            .show_ui(ui, |ui| {
                                let item = &mut self.settings.packet[i];
                                ui.selectable_value(&mut item.photo, None, "Ikuti foto aktif");
                                for (pi, name) in photo_names.iter().enumerate() {
                                    ui.selectable_value(&mut item.photo, Some(pi), name);
                                }
                            });
                        if theme::icon_button(ui, theme::Icon::Add, "Duplikat ukuran").clicked() {
                            action = Some(PacketRowAction::Duplicate(i));
                        }
                    });
                });
            ui.add_space(6.0);
        }

        match action {
            Some(PacketRowAction::Remove(index)) => {
                self.settings.packet.remove(index);
            }
            Some(PacketRowAction::Duplicate(index)) => {
                if let Some(item) = self.settings.packet.get(index).cloned() {
                    self.settings.packet.insert(index + 1, item);
                }
            }
            None => {}
        }

        ui.label(
            RichText::new("Tambah cepat")
                .size(10.5)
                .color(theme::muted()),
        );
        ui.add_space(3.0);
        let mut quick_add: Option<PhotoPreset> = None;
        ui.horizontal_wrapped(|ui| {
            for preset in [
                PhotoPreset::Cm2x3,
                PhotoPreset::Cm3x4,
                PhotoPreset::Cm4x6,
                PhotoPreset::R2,
                PhotoPreset::R3,
                PhotoPreset::R4,
                PhotoPreset::Passport,
            ] {
                if preset_chip(ui, preset.short_label(), false) {
                    quick_add = Some(preset);
                }
            }
        });
        if let Some(preset) = quick_add {
            self.settings.packet.push(crate::model::PacketItem {
                size: PhotoSize::from_preset(preset),
                qty: 2,
                photo: None,
            });
        }

        ui.add_space(5.0);
        ui.horizontal(|ui| {
            if theme::secondary_button(ui, "+ Tambah ukuran").clicked() {
                self.settings.packet.push(crate::model::PacketItem {
                    size: PhotoSize::from_preset(PhotoPreset::Cm3x4),
                    qty: 2,
                    photo: None,
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                label_value(
                    ui,
                    "Terpasang",
                    &format!("{} / {}", layout.cells.len(), layout.capacity),
                );
            });
        });
        if layout.overflow > 0 {
            theme::badge(ui, &format!("{} tidak muat", layout.overflow), theme::red());
        }
    }

    // -------------------------------------------------------------- preview

    fn preview_panel(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        theme::card().show(ui, |ui| {
            let viewport_h = ui.available_height();
            egui::ScrollArea::vertical()
                .id_salt("preview-scroll")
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
                                self.preview_zoom = 1.0;
                                self.preview_pan = Vec2::ZERO;
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("+").size(14.0))
                                        .min_size(Vec2::new(26.0, 26.0))
                                        .corner_radius(CornerRadius::same(7)),
                                )
                                .clicked()
                            {
                                self.preview_zoom = (self.preview_zoom * 1.15).min(3.0);
                            }
                            ui.label(
                                RichText::new(format!("{:.0}%", self.preview_zoom * 100.0))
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
                                self.preview_zoom = (self.preview_zoom / 1.15).max(0.6);
                                if self.preview_zoom <= 1.0 {
                                    self.preview_pan = Vec2::ZERO;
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
                    self.draw_canvas(ui, rect, response, layout);

                    ui.add_space(9.0);
                    self.stats_strip(ui, layout);
                    ui.add_space(8.0);
                    self.photo_strip(ui, layout);
                    ui.add_space(4.0);
                });
        });
    }

    fn draw_canvas(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: egui::Response,
        layout: &SheetLayout,
    ) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::same(14), theme::canvas());

        // Pola titik halus sebagai latar meja kerja.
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

        if response.dragged() && self.preview_zoom > 1.01 {
            self.preview_pan += response.drag_delta();
        }
        if response.hovered() {
            let (scroll, zoom_mod) = ui.input(|i| {
                (
                    i.smooth_scroll_delta.y,
                    i.modifiers.ctrl || i.modifiers.command,
                )
            });
            if zoom_mod && scroll.abs() > 0.5 {
                let old = self.preview_zoom;
                self.preview_zoom = (self.preview_zoom * (1.0 + scroll * 0.0015)).clamp(0.6, 3.0);
                if self.preview_zoom <= 1.0 {
                    self.preview_pan = Vec2::ZERO;
                } else if old <= 1.0 {
                    self.preview_pan = Vec2::ZERO;
                }
            }
        }

        let pw = layout.page_w_mm;
        let ph = layout.page_h_mm;
        let fit = ((rect.width() - 72.0) / pw)
            .min((rect.height() - 66.0) / ph)
            .max(0.3);
        let scale = fit * self.preview_zoom;
        let page_size = Vec2::new(pw * scale, ph * scale);
        let pan = if self.preview_zoom > 1.01 {
            self.preview_pan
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

        // Label ukuran & halaman di atas kertas.
        let label = format!(
            "{} · {:.1} × {:.1} cm",
            self.settings
                .paper
                .label()
                .split("  ")
                .next()
                .unwrap_or("Kertas"),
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
        let show_page_label = !self.photos.is_empty()
            && (self.settings.mode == SheetMode::Auto || self.page_count() > 1);
        if show_page_label {
            let label = if self.settings.mode == SheetMode::Auto {
                let capacity = layout.cells.len().max(1);
                let total = self.auto_total_pieces();
                let start = self.preview_page.saturating_mul(capacity);
                let filled = total.saturating_sub(start).min(capacity);
                format!(
                    "Halaman {} / {} · {} foto",
                    self.preview_page + 1,
                    self.page_count(),
                    filled
                )
            } else {
                format!(
                    "Halaman {} / {} · {}",
                    self.active_photo + 1,
                    self.page_count(),
                    self.photos
                        .get(self.active_photo)
                        .map(|p| p.name())
                        .unwrap_or_default()
                )
            };
            painter.text(
                page.right_top() + Vec2::new(0.0, -7.0),
                Align2::RIGHT_BOTTOM,
                label,
                FontId::proportional(10.5),
                theme::accent(),
            );
        }

        let mm = |x: f32, y: f32| egui::pos2(page.left() + x * scale, page.top() + y * scale);

        // Panduan margin yang bisa dicetak.
        let margins = self.settings.base_margins();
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

        let slots = self.preview_slots(layout);
        let filled: Vec<bool> = layout
            .cells
            .iter()
            .enumerate()
            .map(|(i, _)| slots.get(i).and_then(|p| p.as_ref()).is_some())
            .collect();
        let ctx = ui.ctx().clone();
        for (i, cell) in layout.cells.iter().enumerate() {
            let target = egui::Rect::from_min_max(
                mm(cell.x_mm, cell.y_mm),
                mm(cell.x_mm + cell.w_mm, cell.y_mm + cell.h_mm),
            )
            .shrink(0.4);
            let photo = slots.get(i).and_then(|p| p.as_ref());
            // Slot sisa di halaman terakhir mode Otomatis dibiarkan putih.
            if photo.is_none() && self.settings.mode == SheetMode::Auto {
                continue;
            }
            let texture = photo.and_then(|p| self.texture_for_rotated(&ctx, &p.path, p.rotation));
            match texture {
                Some(tex) => {
                    crate::ui_common::paint_photo(&painter, target, &tex, self.settings.fit);
                }
                None => {
                    painter.rect_filled(
                        target,
                        CornerRadius::ZERO,
                        Color32::from_rgb(240, 242, 245),
                    );
                    if target.width() > 48.0 && target.height() > 42.0 {
                        let icon_rect = egui::Rect::from_center_size(
                            target.center() - Vec2::new(0.0, 9.0),
                            Vec2::splat(18.0),
                        );
                        theme::icon(
                            &painter,
                            icon_rect,
                            theme::Icon::Photo,
                            Color32::from_rgb(170, 176, 186),
                            1.4,
                        );
                        painter.text(
                            target.center() + Vec2::new(0.0, 14.0),
                            Align2::CENTER_CENTER,
                            "Belum ada foto",
                            FontId::proportional(9.0),
                            Color32::from_rgb(150, 156, 166),
                        );
                    }
                }
            }
        }

        if self.show_guides {
            let accent = theme::accent();
            for (x0, y0, x1, y1) in
                layout::cut_segments_filtered(layout, self.settings.cut_style, Some(&filled))
            {
                let a = mm(x0, y0);
                let b = mm(x1, y1);
                if (x0 - x1).abs() < 0.01 {
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(1.0, accent),
                        4.0,
                        4.0,
                    ));
                } else {
                    painter.extend(egui::Shape::dashed_line(
                        &[a, b],
                        Stroke::new(1.0, accent),
                        4.0,
                        4.0,
                    ));
                }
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

    fn stats_strip(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
        egui::Frame::new()
            .fill(theme::input())
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                let photo_stat = if self.settings.mode == SheetMode::Auto {
                    let capacity = layout.cells.len();
                    let start = self.preview_page.saturating_mul(capacity);
                    let filled = self.auto_total_pieces().saturating_sub(start).min(capacity);
                    if filled < capacity {
                        format!("{filled} / {capacity} foto")
                    } else {
                        format!("{filled} foto")
                    }
                } else {
                    format!("{} foto", layout.cells.len())
                };
                ui.horizontal_wrapped(|ui| {
                    stat_text(ui, &photo_stat, theme::accent(), true);
                    stat_sep(ui);
                    stat_text(
                        ui,
                        &self.settings.base_margins().label(),
                        theme::muted(),
                        false,
                    );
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
                    if let Some(dpi) = self.min_dpi(layout) {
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
                    if self.settings.paper == PaperPreset::Custom {
                        stat_sep(ui);
                        stat_text(ui, "Kertas kustom", theme::blue(), false);
                    }
                });
                if let Some(warning) = layout.warnings.first() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(warning).size(10.5).color(theme::orange()));
                }
            });
    }

    fn photo_strip(&mut self, ui: &mut egui::Ui, layout: &SheetLayout) {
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
                let auto = self.settings.mode == SheetMode::Auto;
                let show_pager = if auto {
                    self.photos.len() > 1 && self.page_count() > 1
                } else {
                    self.settings.mode == SheetMode::Single
                        && self.settings.batch_per_photo
                        && self.photos.len() > 1
                };
                if show_pager {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("›").size(16.0))
                                .min_size(Vec2::new(26.0, 26.0)),
                        )
                        .clicked()
                    {
                        if auto {
                            self.preview_page = (self.preview_page + 1).min(self.page_count() - 1);
                            page_changed = true;
                        } else {
                            let idx = (self.active_photo + 1).min(self.photos.len() - 1);
                            self.select_only_photo(idx);
                        }
                    }
                    if auto {
                        ui.label(
                            RichText::new(format!(
                                "Halaman {} / {}",
                                self.preview_page + 1,
                                self.page_count()
                            ))
                            .size(11.0)
                            .color(theme::muted()),
                        );
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                self.active_photo + 1,
                                self.photos.len()
                            ))
                            .size(11.0)
                            .color(theme::muted()),
                        );
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("‹").size(16.0))
                                .min_size(Vec2::new(26.0, 26.0)),
                        )
                        .clicked()
                    {
                        if auto {
                            self.preview_page = self.preview_page.saturating_sub(1);
                            page_changed = true;
                        } else {
                            let idx = self.active_photo.saturating_sub(1);
                            self.select_only_photo(idx);
                        }
                    }
                }
            });
        });

        if page_changed {
            let capacity = layout.cells.len().max(1);
            if let Some(idx) = self.auto_photo_index_at(self.preview_page * capacity) {
                self.select_only_photo(idx);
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
        let target_count = self.action_indices().len();
        let current_rotation = self.active_rotation();
        let mut rotate_by = 0;
        ui.horizontal(|ui| {
            let label = if target_count > 1 {
                format!("Rotasi {target_count} foto")
            } else {
                "Rotasi foto aktif".to_string()
            };
            ui.label(RichText::new(label).size(10.5).color(theme::muted()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if compact_button(ui, "+90°") {
                    rotate_by = 90;
                }
                if compact_button(ui, "-90°") {
                    rotate_by = -90;
                }
                theme::badge(ui, &format!("{current_rotation}°"), theme::muted());
            });
        });
        if rotate_by != 0 {
            self.rotate_selected(rotate_by);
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
            .id_salt("photo-strip")
            .max_height(88.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, (path, name, w, h, bytes, rotation)) in items.iter().enumerate() {
                        let tex = self.texture_for_rotated(ui.ctx(), path, *rotation);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(76.0), Sense::click());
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
                                rect.shrink(24.0),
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
                            ui.painter().circle_filled(dot, 3.5, theme::accent());
                            ui.painter()
                                .circle_stroke(dot, 3.5, Stroke::new(1.0, Color32::WHITE));
                        }
                        if *rotation != 0 {
                            let badge = egui::Rect::from_min_size(
                                rect.left_bottom() + Vec2::new(4.0, -20.0),
                                Vec2::new(34.0, 16.0),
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
                                FontId::proportional(9.5),
                                Color32::WHITE,
                            );
                        }
                        if self.settings.mode == SheetMode::Auto {
                            if let Some(copies) = self.photos.get(i).map(|p| p.copies.max(1)) {
                                let badge = egui::Rect::from_min_size(
                                    rect.right_bottom() + Vec2::new(-48.0, -20.0),
                                    Vec2::new(44.0, 16.0),
                                );
                                ui.painter().rect_filled(
                                    badge,
                                    CornerRadius::same(4),
                                    if copies > 1 {
                                        theme::accent()
                                    } else {
                                        Color32::from_rgba_unmultiplied(0, 0, 0, 175)
                                    },
                                );
                                ui.painter().text(
                                    badge.center(),
                                    Align2::CENTER_CENTER,
                                    format!("{copies} biji"),
                                    FontId::proportional(9.0),
                                    if copies > 1 {
                                        theme::on_accent()
                                    } else {
                                        Color32::WHITE
                                    },
                                );
                            }
                        }
                        let mut tooltip = format!(
                            "{name}\n{w} × {h} px · {}\nKlik untuk memilih · Ctrl/Shift+klik untuk pilih banyak · klik kanan untuk menghapus",
                            crate::image_utils::format_bytes(*bytes)
                        );
                        if *rotation != 0 {
                            tooltip.push_str(&format!("\nRotasi {}°", rotation));
                        }
                        if self.settings.mode == SheetMode::Auto {
                            let copies = self
                                .photos
                                .get(i)
                                .map(|p| p.copies.max(1))
                                .unwrap_or(1);
                            tooltip.push_str(&format!("\n{copies} biji di mode Otomatis"));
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
                        if response.hovered() && i == self.active_photo {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                    }
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(76.0), Sense::click());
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

        if let Some(i) = select {
            self.select_only_photo(i);
            if self.settings.mode == SheetMode::Auto {
                let capacity = layout.cells.len().max(1);
                self.preview_page = self.auto_first_piece(i) / capacity;
            }
        }
        if let Some(i) = toggle {
            self.toggle_photo_selection(i);
            if self.settings.mode == SheetMode::Auto {
                let capacity = layout.cells.len().max(1);
                self.preview_page = self.auto_first_piece(i) / capacity;
            }
        }
        if let Some(i) = extend {
            self.extend_photo_selection(i);
            if self.settings.mode == SheetMode::Auto {
                let capacity = layout.cells.len().max(1);
                self.preview_page = self.auto_first_piece(i) / capacity;
            }
        }
        if let Some(i) = remove {
            self.remove_photo(i);
        }
    }

    // -------------------------------------------------------------- actions

    pub fn export_pdf_dialog(&mut self) {
        if self.photos.is_empty() {
            self.toast_error(
                "Belum ada foto",
                "Impor foto terlebih dahulu sebelum menyimpan PDF.",
            );
            return;
        }
        let layout = layout::compute(&self.settings);
        if layout.cells.is_empty() {
            self.toast_error(
                "Tidak ada yang bisa dicetak",
                "Periksa ukuran foto, margin, dan ukuran kertas.",
            );
            return;
        }
        let default_name = format!(
            "cetakin-{}-{}.pdf",
            safe_slug(
                self.settings
                    .paper
                    .label()
                    .split("  ")
                    .next()
                    .unwrap_or("kertas")
            ),
            safe_slug(&self.settings.photo.short_label().to_string())
        );
        let mut dialog = rfd::FileDialog::new()
            .set_title("Simpan lembar foto sebagai PDF")
            .set_file_name(&default_name)
            .add_filter("PDF", &["pdf"]);
        if let Some(dir) = self
            .active_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
        {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            self.export_sheet_to(path, JobTag::Sheet);
        }
    }

    pub fn print_now(&mut self) {
        if self.photos.is_empty() {
            self.toast_error("Belum ada foto", "Impor foto terlebih dahulu.");
            return;
        }
        let layout = layout::compute(&self.settings);
        if layout.cells.is_empty() {
            self.toast_error(
                "Tidak ada yang bisa dicetak",
                "Periksa ukuran foto dan margin.",
            );
            return;
        }
        let path = temp_pdf("cetak");
        let settings = self.settings.clone();
        let pages = self.build_pages(&layout);
        let tools = self.tools.clone();
        let print_path = path.clone();
        let page_count = pages.len();
        self.start_job("Menyiapkan cetak", JobTag::Print, move |ctx| {
            let mut cb = {
                let ctx = ctx.clone();
                move |p: f32, m: &str| ctx.progress(p, m)
            };
            pdf_export::export_sheet_pdf(&print_path, &settings, &layout, &pages, &mut cb)?;
            ctx.progress(0.96, "Mengirim ke printer…");
            let note = convert::print_pdf(&print_path, &tools)?;
            Ok(JobResult {
                title: "Lembar siap dicetak".to_string(),
                note: format!("{page_count} halaman. {note}"),
                files: vec![print_path],
            })
        });
    }

    fn export_sheet_to(&mut self, path: PathBuf, tag: JobTag) {
        let layout = layout::compute(&self.settings);
        let pages = self.build_pages(&layout);
        let settings = self.settings.clone();
        let page_count = pages.len();
        let output = path.clone();
        self.start_job("Menyimpan PDF", tag, move |ctx| {
            let mut cb = {
                let ctx = ctx.clone();
                move |p: f32, m: &str| ctx.progress(p, m)
            };
            pdf_export::export_sheet_pdf(&output, &settings, &layout, &pages, &mut cb)?;
            Ok(JobResult {
                title: "PDF berhasil disimpan".to_string(),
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

/// Nama file ringkas agar muat di panel sempit.
fn short_name(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        name.to_string()
    } else {
        format!("{}…", name.chars().take(max).collect::<String>())
    }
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

fn preset_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).color(if selected {
            theme::on_accent()
        } else {
            theme::text()
        }))
        .fill(if selected {
            theme::accent()
        } else {
            theme::input()
        })
        .stroke(if selected {
            Stroke::new(1.0, theme::accent())
        } else {
            Stroke::new(1.0, theme::border_soft())
        })
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(57.0, 30.0)),
    )
    .clicked()
}
