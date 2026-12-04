//! Vorher/Nachher-Ansicht: Original und Ergebnis an derselben Stelle,
//! pixelgenau (100/200/400 %), nebeneinander, zum Umschalten oder als
//! verstärktes Differenzbild. Die Übersicht oben links wählt die Stelle;
//! in den Ausschnitten verschiebt Ziehen die Stelle.
//!
//! Beide Bilder werden in einem Hintergrund-Thread dekodiert, das Fenster
//! bleibt bedienbar. Es wird immer nur der sichtbare Ausschnitt als Textur
//! hochgeladen (große Fotos überschreiten sonst die Texturgrenzen der GPU).

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, RichText};
use tiu_compressed_jpg_core::Image8;

use crate::i18n::Lang;
use crate::theme;

/// Höchste Breite der Übersicht in Punkten.
const OVERVIEW: f32 = 260.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    SideBySide,
    Toggle,
    Difference,
}

type Loaded = Result<(Image8, Image8), String>;

pub struct Compare {
    pub open: bool,
    title: String,
    rx: Option<Receiver<Loaded>>,
    imgs: Option<(Image8, Image8)>,
    error: Option<String>,
    overview: Option<egui::TextureHandle>,
    /// Mittelpunkt des Ausschnitts in Bildpixeln.
    center: (f32, f32),
    zoom: u32,
    pub mode: Mode,
    show_result: bool,
    /// Texturen der Ausschnitte und wofür sie erzeugt wurden.
    tex: Vec<egui::TextureHandle>,
    tex_key: Option<(i64, i64, u32, Mode, bool, u32)>,
}

impl Default for Compare {
    fn default() -> Self {
        Compare {
            open: false,
            title: String::new(),
            rx: None,
            imgs: None,
            error: None,
            overview: None,
            center: (0.0, 0.0),
            zoom: 1,
            mode: Mode::SideBySide,
            show_result: true,
            tex: Vec::new(),
            tex_key: None,
        }
    }
}

/// RGB-Ausschnitt als egui-Bild; außerhalb des Bildes grau.
fn crop_color(img: &Image8, x0: i64, y0: i64, side: usize) -> egui::ColorImage {
    let mut px = Vec::with_capacity(side * side);
    for y in 0..side as i64 {
        for x in 0..side as i64 {
            let (ix, iy) = (x0 + x, y0 + y);
            if ix < 0 || iy < 0 || ix >= img.width as i64 || iy >= img.height as i64 {
                px.push(egui::Color32::from_gray(200));
            } else {
                let i = (iy as usize * img.width + ix as usize) * 3;
                px.push(egui::Color32::from_rgb(
                    img.data[i],
                    img.data[i + 1],
                    img.data[i + 2],
                ));
            }
        }
    }
    egui::ColorImage::new([side, side], px)
}

/// |Ergebnis − Original| (größter Kanal) ×8, als Graubild.
fn crop_diff(a: &Image8, b: &Image8, x0: i64, y0: i64, side: usize) -> egui::ColorImage {
    let mut px = Vec::with_capacity(side * side);
    for y in 0..side as i64 {
        for x in 0..side as i64 {
            let (ix, iy) = (x0 + x, y0 + y);
            if ix < 0 || iy < 0 || ix >= a.width as i64 || iy >= a.height as i64 {
                px.push(egui::Color32::from_gray(60));
            } else {
                let i = (iy as usize * a.width + ix as usize) * 3;
                let d = (0..3)
                    .map(|k| (a.data[i + k] as i32 - b.data[i + k] as i32).unsigned_abs())
                    .max()
                    .unwrap_or(0);
                px.push(egui::Color32::from_gray((d * 8).min(255) as u8));
            }
        }
    }
    egui::ColorImage::new([side, side], px)
}

/// Verkleinerte Übersicht (Mittelwert je Block), Breite `w` Pixel.
fn overview_image(img: &Image8, w: usize) -> egui::ColorImage {
    let w = w.min(img.width).max(1);
    let step = img.width as f32 / w as f32;
    let h = ((img.height as f32 / step) as usize).max(1);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = ((x as f32 * step) as usize, (y as f32 * step) as usize);
            let i = (sy.min(img.height - 1) * img.width + sx.min(img.width - 1)) * 3;
            px.push(egui::Color32::from_rgb(
                img.data[i],
                img.data[i + 1],
                img.data[i + 2],
            ));
        }
    }
    egui::ColorImage::new([w, h], px)
}

impl Compare {
    /// Öffnet den Vergleich und lädt beide Bilder im Hintergrund.
    pub fn open(&mut self, ctx: &egui::Context, input: PathBuf, output: PathBuf) {
        *self = Compare {
            open: true,
            title: input
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            mode: self.mode,
            zoom: self.zoom.max(1),
            ..Compare::default()
        };
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let load = |p: &PathBuf| {
                tiu_compressed_jpg_io::load(p)
                    .map(|l| l.image.to_rgb())
                    .map_err(|e| format!("{}: {e}", p.display()))
            };
            let r = load(&input).and_then(|a| {
                let b = load(&output)?;
                if (a.width, a.height) != (b.width, b.height) {
                    return Err("pixel size differs".to_string());
                }
                Ok((a, b))
            });
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }

    pub fn show(&mut self, ctx: &egui::Context, l: Lang) {
        if !self.open {
            return;
        }
        if let Some(rx) = &self.rx
            && let Ok(r) = rx.try_recv()
        {
            self.rx = None;
            match r {
                Ok((a, b)) => {
                    self.center = (a.width as f32 / 2.0, a.height as f32 / 2.0);
                    self.imgs = Some((a, b));
                }
                Err(e) => self.error = Some(e),
            }
        }
        let mut open = self.open;
        egui::Window::new(format!("{} – {}", l.t("Vergleich", "Compare"), self.title))
            .open(&mut open)
            .default_size(ctx.content_rect().size() * 0.94)
            .constrain(true)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| self.contents(ui, l));
        self.open = open;
        if !self.open {
            // Speicher freigeben
            self.imgs = None;
            self.tex.clear();
            self.overview = None;
        }
    }

    fn contents(&mut self, ui: &mut egui::Ui, l: Lang) {
        if let Some(e) = &self.error {
            ui.colored_label(theme::ERROR, e);
            return;
        }
        if self.imgs.is_none() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(l.t("Bilder werden geladen …", "Loading images …"));
            });
            return;
        }
        let ppp = ui.ctx().pixels_per_point();
        let Some((a, b)) = &self.imgs else { return };
        let (w, h) = (a.width as f32, a.height as f32);
        let avail_w = ui.available_width();
        let ov_w = OVERVIEW.min(avail_w * 0.4).max(120.0);
        let ov_size = egui::vec2(ov_w, ov_w * h / w);

        // Oben: Übersicht links, Bedienelemente rechts
        let mut clicked_at: Option<(f32, f32)> = None;
        let mut ov_rect = egui::Rect::NOTHING;
        ui.horizontal_top(|ui| {
            let ov = self.overview.get_or_insert_with(|| {
                ui.ctx().load_texture(
                    "compare_overview",
                    overview_image(a, (OVERVIEW * ppp) as usize),
                    egui::TextureOptions::LINEAR,
                )
            });
            let resp = ui
                .add(
                    egui::Image::new(&*ov)
                        .fit_to_exact_size(ov_size)
                        .sense(egui::Sense::click_and_drag()),
                )
                .on_hover_cursor(egui::CursorIcon::Crosshair)
                .on_hover_text(l.t(
                    "Klicken oder ziehen: Stelle für den Vergleich wählen",
                    "Click or drag: choose the spot to compare",
                ));
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Image, true, l.t("Übersicht", "Overview"))
            });
            ov_rect = resp.rect;
            if (resp.clicked() || resp.dragged())
                && let Some(p) = resp.interact_pointer_pos()
            {
                let rel = (p - resp.rect.min) / ov_size;
                clicked_at = Some((rel.x.clamp(0.0, 1.0) * w, rel.y.clamp(0.0, 1.0) * h));
            }
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(l.t("Zoom", "Zoom"));
                    for z in [1u32, 2, 4] {
                        if ui
                            .add(egui::Button::selectable(
                                self.zoom == z,
                                format!("{} %", z * 100),
                            ))
                            .clicked()
                        {
                            self.zoom = z;
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (m, de, en) in [
                        (Mode::SideBySide, "Nebeneinander", "Side by side"),
                        (Mode::Toggle, "Umschalten", "Toggle"),
                        (Mode::Difference, "Differenz ×8", "Difference ×8"),
                    ] {
                        if ui
                            .add(egui::Button::selectable(self.mode == m, l.t(de, en)))
                            .clicked()
                        {
                            self.mode = m;
                        }
                    }
                });
                if self.mode == Mode::Toggle {
                    let label = if self.show_result {
                        l.t("Original zeigen", "Show original")
                    } else {
                        l.t("Ergebnis zeigen", "Show result")
                    };
                    if ui.button(label).clicked() || ui.input(|i| i.key_pressed(egui::Key::Space)) {
                        self.show_result = !self.show_result;
                    }
                    ui.weak(l.t(
                        "(auch Leertaste oder Klick ins Bild)",
                        "(or space bar or click the image)",
                    ));
                }
                ui.add_space(4.0);
                ui.weak(l.t(
                    "Ausschnitt ziehen zum Verschieben. 100 % = ein Bildpixel je Bildschirmpixel.",
                    "Drag a view to move it. 100 % = one image pixel per screen pixel.",
                ));
            });
        });
        if let Some(c) = clicked_at {
            self.center = c;
        }
        ui.add_space(6.0);

        // Ausschnitte füllen den restlichen Platz
        let n = if self.mode == Mode::Toggle { 1.0 } else { 2.0 };
        let avail = ui.available_size();
        let panel = ((avail.x - 12.0 * (n - 1.0)) / n)
            .min(avail.y - 28.0)
            .clamp(120.0, 900.0);
        // Bildpixel je Ausschnitt: 100 % = ein Bildpixel je Bildschirmpixel
        let side = ((panel * ppp) / self.zoom as f32).round().max(8.0) as usize;
        let half = side as f32 / 2.0;
        self.center.0 = self
            .center
            .0
            .clamp(half.min(w / 2.0), (w - half).max(w / 2.0));
        self.center.1 = self
            .center
            .1
            .clamp(half.min(h / 2.0), (h - half).max(h / 2.0));
        let x0 = (self.center.0 - half).round() as i64;
        let y0 = (self.center.1 - half).round() as i64;
        // Rahmen des Ausschnitts in der Übersicht
        let r = egui::Rect::from_min_size(
            ov_rect.min + egui::vec2(x0 as f32 / w * ov_size.x, y0 as f32 / h * ov_size.y),
            egui::vec2(side as f32 / w * ov_size.x, side as f32 / h * ov_size.y),
        );
        ui.painter().rect_stroke(
            r.intersect(ov_rect),
            0.0,
            egui::Stroke::new(2.0, theme::ACCENT),
            egui::StrokeKind::Outside,
        );

        // Texturen nur bei Änderung neu erzeugen
        let key = (x0, y0, self.zoom, self.mode, self.show_result, side as u32);
        if self.tex_key != Some(key) {
            let ctx = ui.ctx().clone();
            let opts = egui::TextureOptions::NEAREST;
            let mk = |name: &str, img: egui::ColorImage| ctx.load_texture(name, img, opts);
            self.tex = match self.mode {
                Mode::SideBySide => vec![
                    mk("cmp_a", crop_color(a, x0, y0, side)),
                    mk("cmp_b", crop_color(b, x0, y0, side)),
                ],
                Mode::Toggle => vec![mk(
                    "cmp_t",
                    crop_color(if self.show_result { b } else { a }, x0, y0, side),
                )],
                Mode::Difference => vec![
                    mk("cmp_b", crop_color(b, x0, y0, side)),
                    mk("cmp_d", crop_diff(a, b, x0, y0, side)),
                ],
            };
            self.tex_key = Some(key);
        }
        let labels: Vec<&str> = match self.mode {
            Mode::SideBySide => vec![l.t("Original", "Original"), l.t("Ergebnis", "Result")],
            Mode::Toggle => vec![if self.show_result {
                l.t("Ergebnis", "Result")
            } else {
                l.t("Original", "Original")
            }],
            Mode::Difference => vec![
                l.t("Ergebnis", "Result"),
                l.t(
                    "Differenz ×8 (hell = Abweichung)",
                    "Difference ×8 (bright = deviation)",
                ),
            ],
        };
        let mut drag = egui::Vec2::ZERO;
        let mut toggle = false;
        ui.horizontal_top(|ui| {
            for (t, label) in self.tex.iter().zip(&labels) {
                ui.vertical(|ui| {
                    ui.label(RichText::new(*label).strong());
                    let resp = ui
                        .add(
                            egui::Image::new(t)
                                .fit_to_exact_size(egui::vec2(panel, panel))
                                .sense(egui::Sense::click_and_drag()),
                        )
                        .on_hover_cursor(egui::CursorIcon::Grab);
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, *label));
                    if resp.dragged() {
                        drag = resp.drag_delta() * (side as f32 / panel);
                    }
                    toggle |= resp.clicked();
                });
            }
        });
        if self.mode == Mode::Toggle && toggle {
            self.show_result = !self.show_result;
        }
        self.center.0 -= drag.x;
        self.center.1 -= drag.y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_handle_borders_and_difference() {
        let a = Image8::new(4, 4, 3, vec![100; 48]).unwrap();
        let mut b = a.clone();
        b.data[0] = 110; // Pixel (0,0), Rot +10
        let c = crop_color(&a, -1, -1, 3);
        assert_eq!(c.pixels[0], egui::Color32::from_gray(200));
        assert_eq!(c.pixels[4], egui::Color32::from_rgb(100, 100, 100));
        let d = crop_diff(&a, &b, 0, 0, 2);
        assert_eq!(d.pixels[0], egui::Color32::from_gray(80));
        assert_eq!(d.pixels[1], egui::Color32::from_gray(0));
        let o = overview_image(&a, 2);
        assert_eq!(o.size, [2, 2]);
    }
}
