//! Cetak polaroid: bingkai khas dengan area foto dan pita teks di bawah.
//!
//! Modul ini menyusun polaroid di atas kertas memakai mesin tata letak yang
//! sama dengan lembar pas foto, lalu merender bingkai, foto, teks, dan garis
//! potong ke PDF.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use image::DynamicImage;
use printpdf::path::{PaintMode, WindingOrder};
use printpdf::{
    BuiltinFont, Color, Image, ImageTransform, Line, Mm, PdfDocument, PdfDocumentReference,
    PdfLayerReference, Point, Polygon, Rgb,
};
use serde::{Deserialize, Serialize};

use crate::image_utils::{load_image, prepare_for_cell_rotated};
use crate::layout::{cut_segments_filtered, SheetLayout};
use crate::model::{
    cut_style_uses_guides, CutStyle, ImageFit, MarginPreset, Margins, PageOrientation, PaperPreset,
    PhotoPreset, PhotoRef, PhotoSize, SheetMode, SheetSettings,
};
use crate::pdf_export::sanitize_text;
use crate::photos::PhotoItem;

// ---------------------------------------------------------------------------
// Preset & warna bingkai
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolaroidPreset {
    /// Bingkai ukuran pas foto 2 × 3 cm.
    Cm2x3,
    /// Bingkai ukuran pas foto 3 × 4 cm.
    Cm3x4,
    /// Bingkai ukuran pas foto 4 × 6 cm.
    Cm4x6,
    /// Bingkai ukuran 2R (2,5 × 3,5 in).
    R2,
    /// Bingkai ukuran 3R (3,5 × 5 in).
    R3,
    /// Bingkai ukuran 4R (4 × 6 in).
    R4,
    /// Bingkai ukuran 5R (5 × 7 in).
    R5,
    /// Bingkai ukuran 6R (6 × 8 in).
    R6,
    /// Bingkai ukuran paspor (3,5 × 4,5 cm).
    Passport,
    /// Film instax mini: 54 × 86 mm.
    Mini,
    /// Polaroid klasik: 88 × 107 mm.
    Classic,
    /// Film instax wide: 108 × 86 mm.
    Wide,
    Custom,
}

impl PolaroidPreset {
    pub const ALL: [PolaroidPreset; 13] = [
        PolaroidPreset::Cm2x3,
        PolaroidPreset::Cm3x4,
        PolaroidPreset::Cm4x6,
        PolaroidPreset::R2,
        PolaroidPreset::R3,
        PolaroidPreset::R4,
        PolaroidPreset::R5,
        PolaroidPreset::R6,
        PolaroidPreset::Passport,
        PolaroidPreset::Mini,
        PolaroidPreset::Classic,
        PolaroidPreset::Wide,
        PolaroidPreset::Custom,
    ];

    /// Preset ukuran foto yang bisa dipakai sebagai ukuran bingkai.
    pub fn photo_preset(self) -> Option<PhotoPreset> {
        match self {
            PolaroidPreset::Cm2x3 => Some(PhotoPreset::Cm2x3),
            PolaroidPreset::Cm3x4 => Some(PhotoPreset::Cm3x4),
            PolaroidPreset::Cm4x6 => Some(PhotoPreset::Cm4x6),
            PolaroidPreset::R2 => Some(PhotoPreset::R2),
            PolaroidPreset::R3 => Some(PhotoPreset::R3),
            PolaroidPreset::R4 => Some(PhotoPreset::R4),
            PolaroidPreset::R5 => Some(PhotoPreset::R5),
            PolaroidPreset::R6 => Some(PhotoPreset::R6),
            PolaroidPreset::Passport => Some(PhotoPreset::Passport),
            PolaroidPreset::Mini
            | PolaroidPreset::Classic
            | PolaroidPreset::Wide
            | PolaroidPreset::Custom => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PolaroidPreset::Cm2x3 => "2 × 3 cm",
            PolaroidPreset::Cm3x4 => "3 × 4 cm",
            PolaroidPreset::Cm4x6 => "4 × 6 cm",
            PolaroidPreset::R2 => "2R  ·  2,5 × 3,5 in",
            PolaroidPreset::R3 => "3R  ·  3,5 × 5 in",
            PolaroidPreset::R4 => "4R  ·  4 × 6 in",
            PolaroidPreset::R5 => "5R  ·  5 × 7 in",
            PolaroidPreset::R6 => "6R  ·  6 × 8 in",
            PolaroidPreset::Passport => "Paspor  ·  3,5 × 4,5 cm",
            PolaroidPreset::Mini => "Mini  ·  54 × 86 mm",
            PolaroidPreset::Classic => "Klasik  ·  88 × 107 mm",
            PolaroidPreset::Wide => "Wide  ·  108 × 86 mm",
            PolaroidPreset::Custom => "Ukuran khusus",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PolaroidPreset::Cm2x3 => "2×3",
            PolaroidPreset::Cm3x4 => "3×4",
            PolaroidPreset::Cm4x6 => "4×6",
            PolaroidPreset::R2 => "2R",
            PolaroidPreset::R3 => "3R",
            PolaroidPreset::R4 => "4R",
            PolaroidPreset::R5 => "5R",
            PolaroidPreset::R6 => "6R",
            PolaroidPreset::Passport => "PASPOR",
            PolaroidPreset::Mini => "Mini",
            PolaroidPreset::Classic => "Klasik",
            PolaroidPreset::Wide => "Wide",
            PolaroidPreset::Custom => "Kustom",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameColor {
    White,
    Black,
    Cream,
}

impl FrameColor {
    pub const ALL: [FrameColor; 3] = [FrameColor::White, FrameColor::Black, FrameColor::Cream];

    pub fn label(self) -> &'static str {
        match self {
            FrameColor::White => "Putih",
            FrameColor::Black => "Hitam",
            FrameColor::Cream => "Krem",
        }
    }

    /// Warna bingkai dalam rentang 0..1 untuk PDF.
    pub fn rgb(self) -> (f32, f32, f32) {
        match self {
            FrameColor::White => (1.0, 1.0, 1.0),
            FrameColor::Black => (0.09, 0.09, 0.10),
            FrameColor::Cream => (0.97, 0.94, 0.86),
        }
    }

    /// Warna teks pada pita bawah.
    pub fn text_rgb(self) -> (f32, f32, f32) {
        match self {
            FrameColor::Black => (0.96, 0.96, 0.96),
            _ => (0.20, 0.20, 0.22),
        }
    }

    pub fn egui_color(self) -> eframe::egui::Color32 {
        let (r, g, b) = self.rgb();
        eframe::egui::Color32::from_rgb(
            (r * 255.0).round() as u8,
            (g * 255.0).round() as u8,
            (b * 255.0).round() as u8,
        )
    }

    pub fn egui_text_color(self) -> eframe::egui::Color32 {
        let (r, g, b) = self.text_rgb();
        eframe::egui::Color32::from_rgb(
            (r * 255.0).round() as u8,
            (g * 255.0).round() as u8,
            (b * 255.0).round() as u8,
        )
    }
}

// ---------------------------------------------------------------------------
// Pengaturan
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PolaroidSettings {
    pub preset: PolaroidPreset,
    pub custom_w_mm: f32,
    pub custom_h_mm: f32,
    /// Tebal bingkai kiri/atas/kanan untuk ukuran khusus.
    pub border_mm: f32,
    /// Tinggi pita teks bawah untuk ukuran khusus.
    pub bottom_mm: f32,
    pub frame_color: FrameColor,
    pub fit: ImageFit,
    /// Sisakan pita putih di bawah foto (gaya polaroid). Bila dimatikan,
    /// foto mengisi bingkai sampai batas bawah sehingga tidak ada ruang kosong.
    pub bottom_band: bool,

    pub paper: PaperPreset,
    pub orientation: PageOrientation,
    pub custom_paper_w_mm: f32,
    pub custom_paper_h_mm: f32,
    pub margin_preset: MarginPreset,
    pub custom_margins: Margins,
    pub gap_mm: f32,
    pub auto_center: bool,
    /// Sebarkan jarak antar polaroid secara merata agar mengisi penuh area cetak.
    pub justify: bool,
    pub cut_style: CutStyle,
    pub dpi: u32,

    pub caption_enabled: bool,
    pub caption: String,
}

impl Default for PolaroidSettings {
    fn default() -> Self {
        Self {
            preset: PolaroidPreset::Mini,
            custom_w_mm: 60.0,
            custom_h_mm: 90.0,
            border_mm: 5.0,
            bottom_mm: 20.0,
            frame_color: FrameColor::White,
            fit: ImageFit::Cover,
            bottom_band: true,
            paper: PaperPreset::A4,
            orientation: PageOrientation::Portrait,
            custom_paper_w_mm: 210.0,
            custom_paper_h_mm: 297.0,
            margin_preset: MarginPreset::Narrow,
            custom_margins: Margins::all(12.7),
            gap_mm: 4.0,
            auto_center: true,
            justify: false,
            cut_style: CutStyle::Frame,
            dpi: 300,
            caption_enabled: false,
            caption: String::new(),
        }
    }
}

/// Geometri satu bingkai polaroid dalam milimeter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolaroidFrame {
    pub w_mm: f32,
    pub h_mm: f32,
    pub image_x_mm: f32,
    pub image_y_mm: f32,
    pub image_w_mm: f32,
    pub image_h_mm: f32,
}

impl PolaroidFrame {
    /// Bingkai polaroid dengan ukuran luar mengikuti ukuran foto standar.
    /// Tebal bingkai dan pita bawah diskalakan dari proporsi film Mini.
    fn from_photo(preset: PhotoPreset) -> Self {
        let (w_mm, h_mm) = preset.base_mm();
        let border = (w_mm * 0.06).clamp(1.0, 6.0);
        let bottom = (h_mm * 0.20).max(border * 1.5);
        Self {
            w_mm,
            h_mm,
            image_x_mm: border,
            image_y_mm: border,
            image_w_mm: (w_mm - border * 2.0).max(1.0),
            image_h_mm: (h_mm - border - bottom).max(1.0),
        }
    }

    fn from_preset(preset: PolaroidPreset) -> Self {
        if let Some(photo) = preset.photo_preset() {
            return Self::from_photo(photo);
        }
        match preset {
            PolaroidPreset::Mini => Self {
                w_mm: 54.0,
                h_mm: 86.0,
                image_x_mm: 4.0,
                image_y_mm: 4.0,
                image_w_mm: 46.0,
                image_h_mm: 62.0,
            },
            PolaroidPreset::Classic => Self {
                w_mm: 88.0,
                h_mm: 107.0,
                image_x_mm: 4.5,
                image_y_mm: 4.5,
                image_w_mm: 79.0,
                image_h_mm: 79.0,
            },
            PolaroidPreset::Wide => Self {
                w_mm: 108.0,
                h_mm: 86.0,
                image_x_mm: 4.5,
                image_y_mm: 4.5,
                image_w_mm: 99.0,
                image_h_mm: 62.0,
            },
            PolaroidPreset::Custom => Self {
                w_mm: 60.0,
                h_mm: 90.0,
                image_x_mm: 5.0,
                image_y_mm: 5.0,
                image_w_mm: 50.0,
                image_h_mm: 65.0,
            },
            // Semua preset ukuran foto sudah ditangani di atas.
            other => Self::from_photo(other.photo_preset().unwrap_or(PhotoPreset::Cm4x6)),
        }
    }
}

impl PolaroidSettings {
    pub fn frame(&self) -> PolaroidFrame {
        let mut frame = if self.preset != PolaroidPreset::Custom {
            PolaroidFrame::from_preset(self.preset)
        } else {
            let w = self.custom_w_mm.clamp(20.0, 400.0);
            let h = self.custom_h_mm.clamp(20.0, 600.0);
            let border = self.border_mm.clamp(0.0, (w / 2.0 - 1.0).max(0.0));
            let bottom = self.bottom_mm.clamp(0.0, (h - border - 1.0).max(0.0));
            PolaroidFrame {
                w_mm: w,
                h_mm: h,
                image_x_mm: border,
                image_y_mm: border,
                image_w_mm: (w - border * 2.0).max(1.0),
                image_h_mm: (h - border - bottom).max(1.0),
            }
        };
        if !self.bottom_band {
            // Tanpa pita bawah: foto mengisi sampai border bawah yang sama
            // tebalnya dengan border kiri/atas/kanan.
            let border = frame.image_x_mm.max(0.0);
            frame.image_h_mm = (frame.h_mm - frame.image_y_mm - border).max(1.0);
        }
        frame
    }

    pub fn outer_mm(&self) -> (f32, f32) {
        let frame = self.frame();
        (frame.w_mm, frame.h_mm)
    }

    /// Susun [`SheetSettings`] agar mesin tata letak yang sudah ada bisa dipakai.
    pub fn sheet_settings(&self) -> SheetSettings {
        let (fw, fh) = self.outer_mm();
        SheetSettings {
            paper: self.paper,
            orientation: self.orientation,
            custom_paper_w_mm: self.custom_paper_w_mm,
            custom_paper_h_mm: self.custom_paper_h_mm,
            mode: SheetMode::Auto,
            photo: PhotoSize {
                preset: PhotoPreset::Custom,
                custom_w_mm: fw.min(fh),
                custom_h_mm: fw.max(fh),
                landscape: fw > fh,
            },
            quantity: 0,
            batch_per_photo: false,
            fit: self.fit,
            packet: Vec::new(),
            packet_auto_fill: false,
            margin_preset: self.margin_preset,
            custom_margins: self.custom_margins,
            auto_center: self.auto_center,
            gap_mm: self.gap_mm,
            justify: self.justify,
            cut_style: self.cut_style,
            dpi: self.dpi,
            footer_enabled: false,
            footer: String::new(),
        }
    }
}

pub fn compute_layout(settings: &PolaroidSettings) -> SheetLayout {
    crate::layout::compute(&settings.sheet_settings())
}

/// Teks yang tampil di pita bawah: teks foto lebih dulu, lalu teks global.
pub fn resolved_caption<'a>(
    settings: &'a PolaroidSettings,
    captions: &'a HashMap<PathBuf, String>,
    photo: &PhotoRef,
) -> Option<&'a str> {
    if !settings.bottom_band {
        return None;
    }
    if let Some(text) = captions.get(&photo.path) {
        let text = text.trim();
        if !text.is_empty() {
            return Some(text);
        }
    }
    if settings.caption_enabled {
        let text = settings.caption.trim();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Halaman
// ---------------------------------------------------------------------------

pub fn page_count(photos: &[PhotoItem], layout: &SheetLayout) -> usize {
    if layout.cells.is_empty() {
        return 1;
    }
    let total: usize = photos.iter().map(|p| p.copies.max(1) as usize).sum();
    total.div_ceil(layout.cells.len()).max(1)
}

pub fn slots_for_page(
    photos: &[PhotoItem],
    layout: &SheetLayout,
    page: usize,
) -> Vec<Option<PhotoRef>> {
    let capacity = layout.cells.len();
    if capacity == 0 {
        return Vec::new();
    }
    photos
        .iter()
        .flat_map(|photo| {
            std::iter::repeat_with(|| Some(photo.photo_ref())).take(photo.copies.max(1) as usize)
        })
        .skip(page.saturating_mul(capacity))
        .take(capacity)
        .collect()
}

pub fn pages(photos: &[PhotoItem], layout: &SheetLayout) -> Vec<Vec<Option<PhotoRef>>> {
    (0..page_count(photos, layout))
        .map(|page| slots_for_page(photos, layout, page))
        .collect()
}

// ---------------------------------------------------------------------------
// PDF
// ---------------------------------------------------------------------------

fn fill_rect(
    layer: &PdfLayerReference,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    page_h: f32,
    rgb: (f32, f32, f32),
) {
    layer.set_fill_color(Color::Rgb(Rgb::new(rgb.0, rgb.1, rgb.2, None)));
    layer.add_polygon(Polygon {
        rings: vec![vec![
            (Point::new(Mm(x), Mm(page_h - y)), false),
            (Point::new(Mm(x + w), Mm(page_h - y)), false),
            (Point::new(Mm(x + w), Mm(page_h - y - h)), false),
            (Point::new(Mm(x), Mm(page_h - y - h)), false),
        ]],
        mode: PaintMode::Fill,
        winding_order: WindingOrder::NonZero,
    });
}

fn draw_cut_guides(
    layer: &PdfLayerReference,
    layout: &SheetLayout,
    settings: &PolaroidSettings,
    filled: &[bool],
) {
    if !cut_style_uses_guides(settings.cut_style) {
        return;
    }
    layer.set_outline_color(Color::Rgb(Rgb::new(0.62, 0.64, 0.68, None)));
    layer.set_outline_thickness(0.35);
    for (x0, y0, x1, y1) in cut_segments_filtered(layout, settings.cut_style, Some(filled)) {
        let line = Line {
            points: vec![
                (Point::new(Mm(x0), Mm(layout.page_h_mm - y0)), false),
                (Point::new(Mm(x1), Mm(layout.page_h_mm - y1)), false),
            ],
            is_closed: false,
        };
        layer.add_line(line);
    }
}

fn estimate_text_width_mm(text: &str, size_pt: f32) -> f32 {
    text.chars().count() as f32 * size_pt * 0.3528 * 0.52
}

fn caption_size(text: &str, max_w_mm: f32, band_h_mm: f32) -> f32 {
    let mut size = (band_h_mm * 0.42).clamp(5.5, 18.0);
    while size > 4.0 && estimate_text_width_mm(text, size) > max_w_mm {
        size *= 0.94;
    }
    size
}

#[allow(clippy::too_many_arguments)]
fn draw_caption(
    layer: &PdfLayerReference,
    font: Option<&printpdf::IndirectFontRef>,
    settings: &PolaroidSettings,
    captions: &HashMap<PathBuf, String>,
    photo: &PhotoRef,
    cell_x: f32,
    cell_y: f32,
    frame: &PolaroidFrame,
    page_h: f32,
) {
    let Some(font) = font else {
        return;
    };
    let Some(text) = resolved_caption(settings, captions, photo) else {
        return;
    };
    let max_w = (frame.w_mm - 4.0).max(4.0);
    let size = caption_size(text, max_w, frame.bottom_mm());
    let width = estimate_text_width_mm(text, size).min(max_w);
    let x = cell_x + (frame.w_mm - width) / 2.0;
    let center_y = cell_y + frame.image_y_mm + frame.image_h_mm + frame.bottom_mm() / 2.0;
    let baseline = center_y + size * 0.3528 * 0.34;
    let (r, g, b) = settings.frame_color.text_rgb();
    layer.set_fill_color(Color::Rgb(Rgb::new(r, g, b, None)));
    layer.use_text(
        sanitize_text(text),
        size,
        Mm(x.max(cell_x)),
        Mm((page_h - baseline).max(1.0)),
        font,
    );
}

impl PolaroidFrame {
    pub fn bottom_mm(&self) -> f32 {
        (self.h_mm - self.image_y_mm - self.image_h_mm).max(0.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn render_page(
    doc: &PdfDocumentReference,
    page_idx: printpdf::PdfPageIndex,
    layer_idx: printpdf::PdfLayerIndex,
    layout: &SheetLayout,
    slots: &[Option<PhotoRef>],
    settings: &PolaroidSettings,
    captions: &HashMap<PathBuf, String>,
    image_cache: &mut HashMap<PathBuf, Rc<DynamicImage>>,
    prepared_cache: &mut HashMap<(PathBuf, i32, i32, u8, u16), Rc<DynamicImage>>,
    font: Option<&printpdf::IndirectFontRef>,
) -> Result<(), String> {
    let layer = doc.get_page(page_idx).get_layer(layer_idx);
    let frame = settings.frame();
    let dpi = settings.dpi.clamp(72, 1200);
    let (fr, fg, fb) = settings.frame_color.rgb();
    let filled: Vec<bool> = layout
        .cells
        .iter()
        .enumerate()
        .map(|(i, _)| slots.get(i).and_then(|p| p.as_ref()).is_some())
        .collect();

    for (idx, cell) in layout.cells.iter().enumerate() {
        // Halaman terakhir boleh berisi lebih sedikit polaroid.
        if idx >= slots.len() {
            break;
        }
        // Slot kosong dibiarkan putih agar sisa kertas tidak ikut tercetak.
        let photo = slots.get(idx).and_then(|p| p.as_ref());
        let Some(photo) = photo else {
            continue;
        };

        fill_rect(
            &layer,
            cell.x_mm,
            cell.y_mm,
            cell.w_mm,
            cell.h_mm,
            layout.page_h_mm,
            (fr, fg, fb),
        );

        let path = &photo.path;
        let rotation = photo.rotation % 360;
        let key = (
            path.clone(),
            (frame.image_w_mm * 10.0).round() as i32,
            (frame.image_h_mm * 10.0).round() as i32,
            if settings.fit == ImageFit::Cover {
                0
            } else {
                1
            },
            rotation,
        );
        let prepared = if let Some(img) = prepared_cache.get(&key) {
            img.clone()
        } else {
            let source = if let Some(img) = image_cache.get(path) {
                img.clone()
            } else {
                let img = Rc::new(load_image(path)?);
                image_cache.insert(path.clone(), img.clone());
                img
            };
            let img = Rc::new(prepare_for_cell_rotated(
                &source,
                frame.image_w_mm,
                frame.image_h_mm,
                dpi,
                settings.fit,
                rotation,
            ));
            prepared_cache.insert(key, img.clone());
            img
        };

        let image = Image::from_dynamic_image(&prepared);
        image.add_to_layer(
            layer.clone(),
            ImageTransform {
                translate_x: Some(Mm(cell.x_mm + frame.image_x_mm)),
                translate_y: Some(Mm(layout.page_h_mm
                    - cell.y_mm
                    - frame.image_y_mm
                    - frame.image_h_mm)),
                dpi: Some(dpi as f32),
                ..Default::default()
            },
        );

        draw_caption(
            &layer,
            font,
            settings,
            captions,
            photo,
            cell.x_mm,
            cell.y_mm,
            &frame,
            layout.page_h_mm,
        );
    }

    draw_cut_guides(&layer, layout, settings, &filled);
    Ok(())
}

/// Ekspor lembar polaroid ke PDF.
pub fn export_pdf(
    output: &Path,
    settings: &PolaroidSettings,
    layout: &SheetLayout,
    pages: &[Vec<Option<PhotoRef>>],
    captions: &HashMap<PathBuf, String>,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<(), String> {
    if pages.is_empty() {
        return Err("Tidak ada polaroid untuk dicetak.".into());
    }
    let (pw, ph) = (layout.page_w_mm, layout.page_h_mm);
    let (doc, first_page, first_layer) =
        PdfDocument::new("Cetakin - Cetak Polaroid", Mm(pw), Mm(ph), "Polaroid");

    let has_caption = settings.caption_enabled && !settings.caption.trim().is_empty()
        || captions.values().any(|c| !c.trim().is_empty());
    let font = if has_caption {
        doc.add_builtin_font(BuiltinFont::Helvetica).ok()
    } else {
        None
    };

    let mut image_cache: HashMap<PathBuf, Rc<DynamicImage>> = HashMap::new();
    let mut prepared_cache: HashMap<(PathBuf, i32, i32, u8, u16), Rc<DynamicImage>> =
        HashMap::new();

    for (page_no, slots) in pages.iter().enumerate() {
        let (page_idx, layer_idx) = if page_no == 0 {
            (first_page, first_layer)
        } else {
            doc.add_page(Mm(pw), Mm(ph), "Polaroid")
        };
        render_page(
            &doc,
            page_idx,
            layer_idx,
            layout,
            slots,
            settings,
            captions,
            &mut image_cache,
            &mut prepared_cache,
            font.as_ref(),
        )?;
        progress(
            (page_no + 1) as f32 / pages.len() as f32,
            &format!("Merender halaman {} dari {}", page_no + 1, pages.len()),
        );
    }

    crate::pdf_export::save_pdf(doc, output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MarginPreset;

    #[test]
    fn preset_geometry_matches_film() {
        let mini = PolaroidSettings {
            preset: PolaroidPreset::Mini,
            ..Default::default()
        };
        let f = mini.frame();
        assert_eq!((f.w_mm, f.h_mm), (54.0, 86.0));
        assert_eq!((f.image_w_mm, f.image_h_mm), (46.0, 62.0));
        assert!((f.bottom_mm() - 20.0).abs() < 0.001);

        let classic = PolaroidSettings {
            preset: PolaroidPreset::Classic,
            ..Default::default()
        };
        let f = classic.frame();
        assert_eq!((f.w_mm, f.h_mm), (88.0, 107.0));
        assert_eq!((f.image_w_mm, f.image_h_mm), (79.0, 79.0));
        assert!((f.bottom_mm() - 23.5).abs() < 0.001);
    }

    #[test]
    fn photo_size_presets_become_frame_sizes() {
        for preset in [
            PolaroidPreset::Cm2x3,
            PolaroidPreset::Cm3x4,
            PolaroidPreset::Cm4x6,
            PolaroidPreset::R2,
            PolaroidPreset::R3,
            PolaroidPreset::R4,
            PolaroidPreset::R5,
            PolaroidPreset::R6,
            PolaroidPreset::Passport,
        ] {
            let s = PolaroidSettings {
                preset,
                ..Default::default()
            };
            let f = s.frame();
            let (w, h) = preset.photo_preset().unwrap().base_mm();
            assert_eq!((f.w_mm, f.h_mm), (w, h), "{:?}", preset);
            assert!(f.image_w_mm < f.w_mm, "{:?}", preset);
            assert!(f.image_h_mm < f.h_mm, "{:?}", preset);
            assert!(f.bottom_mm() > 0.0, "{:?}", preset);
        }
    }

    #[test]
    fn custom_frame_has_requested_image_area() {
        let s = PolaroidSettings {
            preset: PolaroidPreset::Custom,
            custom_w_mm: 70.0,
            custom_h_mm: 100.0,
            border_mm: 5.0,
            bottom_mm: 25.0,
            ..Default::default()
        };
        let f = s.frame();
        assert_eq!(f.w_mm, 70.0);
        assert_eq!(f.h_mm, 100.0);
        assert_eq!(f.image_w_mm, 60.0);
        assert_eq!(f.image_h_mm, 70.0);
        assert!((f.bottom_mm() - 25.0).abs() < 0.001);
    }

    #[test]
    fn bottom_band_can_be_removed() {
        let mut s = PolaroidSettings {
            preset: PolaroidPreset::Passport,
            ..Default::default()
        };
        let with_band = s.frame();
        assert!(with_band.bottom_mm() > 5.0);

        s.bottom_band = false;
        let without = s.frame();
        assert_eq!(without.w_mm, with_band.w_mm);
        assert_eq!(without.h_mm, with_band.h_mm);
        assert!(without.image_h_mm > with_band.image_h_mm);
        // Sisa bawah hanya setebal border biasa, bukan pita teks.
        assert!((without.bottom_mm() - without.image_x_mm).abs() < 0.001);
    }

    #[test]
    fn a4_fits_polaroid_mini() {
        let s = PolaroidSettings {
            preset: PolaroidPreset::Mini,
            margin_preset: MarginPreset::Narrow,
            gap_mm: 4.0,
            ..Default::default()
        };
        let layout = compute_layout(&s);
        assert_eq!(layout.page_w_mm, 210.0);
        assert_eq!(layout.page_h_mm, 297.0);
        assert!(!layout.cells.is_empty());
        for cell in &layout.cells {
            assert!((cell.w_mm - 54.0).abs() < 0.01);
            assert!((cell.h_mm - 86.0).abs() < 0.01);
        }
    }

    #[test]
    fn landscape_frame_keeps_orientation() {
        let s = PolaroidSettings {
            preset: PolaroidPreset::Wide,
            ..Default::default()
        };
        let layout = compute_layout(&s);
        assert!(!layout.cells.is_empty());
        assert!(layout.cells[0].w_mm > layout.cells[0].h_mm);
    }

    #[test]
    fn caption_falls_back_to_global_text() {
        let s = PolaroidSettings {
            caption_enabled: true,
            caption: "Studio Cantik".to_string(),
            ..Default::default()
        };
        let photo = PhotoRef::new(PathBuf::from("a.jpg"), 0);
        let mut captions = HashMap::new();
        assert_eq!(
            resolved_caption(&s, &captions, &photo),
            Some("Studio Cantik")
        );
        captions.insert(photo.path.clone(), "  Ulang tahun  ".to_string());
        assert_eq!(resolved_caption(&s, &captions, &photo), Some("Ulang tahun"));
    }

    #[test]
    fn pieces_paginate_by_sheet_capacity() {
        let s = PolaroidSettings {
            preset: PolaroidPreset::Mini,
            margin_preset: MarginPreset::Narrow,
            gap_mm: 4.0,
            ..Default::default()
        };
        let layout = compute_layout(&s);
        let capacity = layout.cells.len();
        assert!(capacity > 0);

        let photo = |name: &str, copies: u32| PhotoItem {
            path: PathBuf::from(name),
            dims: (600, 900),
            bytes: 0,
            rotation: 0,
            copies,
            caption: String::new(),
        };
        let photos = vec![photo("a.jpg", 2), photo("b.jpg", 1)];
        let expected_pages = (3usize).div_ceil(capacity);
        assert_eq!(page_count(&photos, &layout), expected_pages);

        let first = slots_for_page(&photos, &layout, 0);
        assert_eq!(first.len(), 3.min(capacity));
        assert_eq!(
            first
                .iter()
                .filter(|p| p
                    .as_ref()
                    .map(|p| p.path.to_string_lossy() == "a.jpg")
                    .unwrap_or(false))
                .count(),
            2.min(capacity)
        );
    }

    #[test]
    fn exports_polaroid_pdf() {
        let dir = std::env::temp_dir().join(format!(
            "cetakin-polaroid-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let photo_path = dir.join("foto.png");
        let img = image::RgbImage::from_fn(240, 320, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 140])
        });
        img.save(&photo_path).unwrap();

        let settings = PolaroidSettings {
            preset: PolaroidPreset::Mini,
            margin_preset: MarginPreset::Narrow,
            dpi: 150,
            caption_enabled: true,
            caption: "Cetakin".to_string(),
            ..Default::default()
        };
        let layout = compute_layout(&settings);
        assert!(!layout.cells.is_empty());
        let photo = PhotoRef::new(photo_path.clone(), 90);
        let pages = vec![vec![Some(photo); layout.cells.len()]];
        let mut captions = HashMap::new();
        captions.insert(photo_path, "Halo".to_string());

        let output = dir.join("polaroid.pdf");
        export_pdf(
            &output,
            &settings,
            &layout,
            &pages,
            &captions,
            &mut |_, _| {},
        )
        .unwrap();
        let bytes = std::fs::read(&output).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.len() > 2_000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
