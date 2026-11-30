use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Vec2};

use crate::model::{ImageFit, Margins};
use crate::theme;

// ---------------------------------------------------------------------------

pub fn card_title(ui: &mut egui::Ui, icon: theme::Icon, title: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), egui::Sense::hover());
        theme::icon(ui.painter(), rect, icon, theme::accent(), 1.5);
        ui.label(
            RichText::new(title)
                .size(13.5)
                .strong()
                .color(theme::text()),
        );
    });
}

pub fn drag_cm(ui: &mut egui::Ui, value_mm: &mut f32, width: f32) -> egui::Response {
    let mut cm = *value_mm / 10.0;
    let response = ui.add_sized(
        [width, 28.0],
        egui::DragValue::new(&mut cm)
            .speed(0.02)
            .range(0.0..=50.0)
            .fixed_decimals(2)
            .suffix(" cm"),
    );
    if response.changed() {
        *value_mm = cm * 10.0;
    }
    response
}

/// Hasil dari [`margin_editor`]: margin baru dan apakah tombol Full Bleed yang ditekan.
pub struct MarginEdit {
    pub margins: Margins,
    /// `true` jika tombol **Full Bleed** (margin 0) yang memicu perubahan ini.
    pub is_full_bleed: bool,
}

/// Editor margin kertas: satu nilai untuk semua sisi, plus opsi per sisi,
/// plus tombol Full Bleed untuk mencetak tanpa margin (penuh ke tepi kertas).
/// Mengembalikan `Some(MarginEdit)` bila ada perubahan, `None` bila tidak.
pub fn margin_editor(ui: &mut egui::Ui, base: Margins, id_salt: &str) -> Option<MarginEdit> {
    let mut margins = base;
    let mut changed = false;
    let mut is_full_bleed = false;

    ui.add_space(8.0);

    // Baris: label "Margin kertas" + drag semua sisi + tombol Full Bleed
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Margin kertas")
                .size(12.0)
                .color(theme::muted()),
        )
        .on_hover_text("Jarak dari tepi kertas ke area cetak, berlaku untuk semua sisi.");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Tombol Full Bleed — set semua margin ke 0
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Full Bleed")
                            .size(11.0)
                            .color(theme::accent()),
                    )
                    .min_size(Vec2::new(74.0, 26.0))
                    .corner_radius(egui::CornerRadius::same(6)),
                )
                .on_hover_text(
                    "Set semua margin ke 0 mm — foto akan memenuhi seluruh kertas tanpa batas putih. \
                     Percetakan tidak rugi kertas.",
                )
                .clicked()
            {
                margins = Margins::all(0.0);
                changed = true;
                is_full_bleed = true;
            }
            ui.add_space(6.0);
            // Drag satu nilai untuk semua sisi
            let mut cm = base.uniform_mm().unwrap_or(base.left_mm) / 10.0;
            let response = ui.add_sized(
                [90.0, 28.0],
                egui::DragValue::new(&mut cm)
                    .speed(0.01)
                    .range(0.0..=15.0)
                    .fixed_decimals(2)
                    .suffix(" cm"),
            )
            .on_hover_text("Klik lalu ketik angka untuk mengisi margin secara presisi (semua sisi).");
            if response.changed() {
                margins = Margins::all(cm * 10.0);
                changed = true;
            }
        });
    });

    // Slider untuk semua sisi sekaligus
    let mut slider_cm = margins.uniform_mm().unwrap_or(margins.left_mm) / 10.0;
    if ui
        .add(egui::Slider::new(&mut slider_cm, 0.0..=15.0).show_value(false))
        .on_hover_text("Geser untuk mengatur margin kertas yang sama di semua sisi (0 = Full Bleed).")
        .changed()
    {
        margins = Margins::all(slider_cm * 10.0);
        changed = true;
    }

    if margins.uniform_mm().is_none() {
        ui.label(
            RichText::new(
                "Margin tiap sisi berbeda — ubah drag di atas untuk menyamakan semua sisi.",
            )
            .size(10.5)
            .color(theme::dim()),
        );
    }

    // Grid per sisi: Kiri/Atas/Kanan/Bawah
    ui.add_space(5.0);
    ui.label(
        RichText::new("Atur per sisi (Atas / Bawah / Kiri / Kanan)")
            .size(10.5)
            .color(theme::dim()),
    );
    egui::Grid::new(format!("{id_salt}-sides"))
        .num_columns(4)
        .spacing([8.0, 6.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Atas").size(11.5).color(theme::muted()));
            changed |= drag_cm(ui, &mut margins.top_mm, 64.0).changed();
            ui.label(RichText::new("Bawah").size(11.5).color(theme::muted()));
            changed |= drag_cm(ui, &mut margins.bottom_mm, 64.0).changed();
            ui.end_row();
            ui.label(RichText::new("Kiri").size(11.5).color(theme::muted()));
            changed |= drag_cm(ui, &mut margins.left_mm, 64.0).changed();
            ui.label(RichText::new("Kanan").size(11.5).color(theme::muted()));
            changed |= drag_cm(ui, &mut margins.right_mm, 64.0).changed();
            ui.end_row();
        });

    changed.then_some(MarginEdit { margins, is_full_bleed })
}

pub fn label_value(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(theme::muted()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(11.5).color(theme::text()));
        });
    });
}

pub fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, stroke: Stroke) {
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    painter.extend(egui::Shape::dashed_line(&points, stroke, 5.0, 4.0));
}

pub fn cover_uv(texture_size: Vec2, target_aspect: f32) -> egui::Rect {
    let tex_aspect = (texture_size.x / texture_size.y.max(1.0)).max(0.01);
    if tex_aspect > target_aspect {
        let u = (target_aspect / tex_aspect).clamp(0.0, 1.0);
        egui::Rect::from_min_max(
            egui::pos2((1.0 - u) / 2.0, 0.0),
            egui::pos2((1.0 + u) / 2.0, 1.0),
        )
    } else {
        let v = (tex_aspect / target_aspect.max(0.01)).clamp(0.0, 1.0);
        egui::Rect::from_min_max(
            egui::pos2(0.0, (1.0 - v) / 2.0),
            egui::pos2(1.0, (1.0 + v) / 2.0),
        )
    }
}

pub fn paint_photo(
    painter: &egui::Painter,
    rect: egui::Rect,
    tex: &egui::TextureHandle,
    fit: ImageFit,
) {
    match fit {
        ImageFit::Cover => {
            let uv = cover_uv(tex.size_vec2(), rect.width() / rect.height().max(1.0));
            painter.image(tex.id(), rect, uv, Color32::WHITE);
        }
        ImageFit::Contain => {
            painter.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
            let tex_size = tex.size_vec2();
            let scale =
                (rect.width() / tex_size.x.max(1.0)).min(rect.height() / tex_size.y.max(1.0));
            let size = tex_size * scale;
            let target = egui::Rect::from_center_size(rect.center(), size);
            painter.image(
                tex.id(),
                target,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }
}
