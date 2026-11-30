//! Kopfzeile der App (FRAMEWORK.md §6): Icon, Name, Untertitel, Website, Sprache.
//! Herkunft: Compressed PDF, `crates/compressed-pdf-gui/src/app.rs`, Panel "top" (MIT OR Apache-2.0).
//!
//! Einbau: Felder `logo: Option<(f32, egui::TextureHandle)>` und
//! `flags: Option<(f32, [egui::TextureHandle; 2])>` im `App`-Struct, dann in `ui()`
//! vor dem `CentralPanel` aufrufen: `header(ui, &mut self.lang, &mut self.logo, &mut self.flags);`
//! Untertitel und Erklärung (DE, EN) projektspezifisch anpassen.

use eframe::egui::{self, RichText};

use crate::app::{APP_NAME, WEBSITE};
use crate::i18n::Lang;
use crate::theme;

pub fn header(
    ui: &mut egui::Ui,
    lang: &mut Lang,
    logo: &mut Option<(f32, egui::TextureHandle)>,
    flags: &mut Option<(f32, [egui::TextureHandle; 2])>,
) {
    let l = *lang;
    egui::Panel::top("top").show(ui, |ui| {
        ui.horizontal(|ui| {
            // 1. App-Icon
            // Größer als in den Geschwisterprojekten (Wunsch des Inhabers):
            // Icon 56 pt, Titel 28 pt, Untertitel in eigener Zeile darunter.
            // Das 1024-px-Original wird einmal exakt auf die Bildschirmpixel
            // verkleinert und 1:1 mit „nächstes Pixel“ angezeigt – weder
            // GPU-Skalierung noch Mipmaps; linear gefiltert verwischte eine
            // Bruchteil-Position das Icon.
            const ICON_PT: f32 = 56.0;
            let ppp = ui.ctx().pixels_per_point();
            if logo.as_ref().is_none_or(|(p, _)| *p != ppp) {
                let px = (ICON_PT * ppp).round().max(1.0) as usize;
                let img = icon_image(px);
                *logo = Some((ppp, ui.ctx().load_texture("app-icon", img, egui::TextureOptions::NEAREST)));
            }
            if let Some((_, tex)) = logo.as_ref() {
                ui.add(egui::Image::new(tex).fit_to_exact_size(tex.size_vec2() / ppp));
            }
            ui.add_space(4.0);

            // 2. Name (mit Version), 3. Untertitel darunter, Erklärung beim Darüberfahren
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    bold_text(ui, APP_NAME, 28.0, theme::ACCENT);
                    // Programmversion, klein neben dem Namen
                    ui.label(RichText::new(format!("v{}", crate::app::VERSION)).small().weak())
                        .on_hover_text(l.t("Programmversion", "Program version"));
                });
                ui.label(
                    RichText::new(l.t(
                        "Intelligente JPEG-Optimierung",
                        "Smart Perceptual JPEG Optimization",
                    ))
                    .size(15.0)
                    .strong()
                    .color(theme::ACCENT2),
                )
                .on_hover_text(l.t(
                    "Jedes Bild wird mehrfach als JPEG kodiert. Ein Wahrnehmungsmaß vergleicht jedes Ergebnis \
                     Kachel für Kachel mit dem Original; gespeichert wird die kleinste Datei ohne sichtbaren \
                     Unterschied. Pixelmaße, Farbprofil und Metadaten bleiben erhalten.",
                    "Each image is encoded as JPEG several times. A perceptual metric compares every result \
                     with the original, tile by tile; the smallest file without a visible difference is kept. \
                     Pixel size, color profile and metadata are preserved.",
                ));
            });

            // 4. Rechts: Sprachumschaltung mit Flaggen, Trenner, Website-Link
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Flaggen pixelgenau in der Auflösung des Bildschirms zeichnen
                // (12 pt hoch); bei anderer Bildschirmdichte neu erzeugen.
                let ppp = ui.ctx().pixels_per_point();
                if flags.as_ref().is_none_or(|(p, _)| *p != ppp) {
                    let h_px = (12.0 * ppp).round().max(1.0) as usize;
                    // 1:1 angezeigt: „nächstes Pixel“, sonst verwischt eine
                    // Bruchteil-Position jedes Pixel über zwei Bildschirmpixel.
                    let opts = egui::TextureOptions::NEAREST;
                    *flags = Some((
                        ppp,
                        [
                            ui.ctx().load_texture("flag-de", crate::flags::image(Lang::De, h_px), opts),
                            ui.ctx().load_texture("flag-en", crate::flags::image(Lang::En, h_px), opts),
                        ],
                    ));
                }
                let Some((_, flags)) = flags.as_ref() else { return };
                for (lg, label, tip, tex) in
                    [(Lang::De, "DE", "Deutsch", &flags[0]), (Lang::En, "EN", "English", &flags[1])]
                {
                    // Anzeigegröße = Texturgröße in Bildschirmpixeln → 1:1, keine Skalierung
                    let size = tex.size_vec2() / ppp;
                    let img = egui::Image::new(tex).fit_to_exact_size(size).corner_radius(2.0);
                    if ui.add(egui::Button::selectable(*lang == lg, (img, label))).on_hover_text(tip).clicked() {
                        *lang = lg;
                    }
                }
                ui.separator();
                // Deutsche Seite unter /de/, englische unter der Wurzel.
                let url = match *lang {
                    Lang::De => format!("{WEBSITE}de/"),
                    Lang::En => WEBSITE.to_string(),
                };
                ui.hyperlink_to(RichText::new("Website").color(theme::ACCENT), &url).on_hover_text(&url);
            });
        });
    });
}

/// Fetter Text. Die eingebaute egui-Schrift gibt es nur als „Ubuntu Light“;
/// statt eine weitere Schrift einzubetten, wird der Text mit kleinem
/// waagerechtem Versatz mehrfach gezeichnet (künstliches Fett).
fn bold_text(ui: &mut egui::Ui, text: &str, size: f32, color: egui::Color32) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_string(), egui::FontId::proportional(size), color);
    let extra = size * 0.06;
    let (rect, resp) =
        ui.allocate_exact_size(galley.size() + egui::vec2(extra, 0.0), egui::Sense::hover());
    let steps = 4;
    for k in 0..=steps {
        let dx = extra * k as f32 / steps as f32;
        ui.painter()
            .galley(rect.min + egui::vec2(dx, 0.0), galley.clone(), color);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// Programm-Icon in exakt `px` × `px` Pixeln: flächengewichtete Verkleinerung
/// des 1024-px-Originals (jedes Quellpixel zählt mit seinem Flächenanteil),
/// mit vormultipliziertem Alpha, damit an den Rändern keine dunklen Säume entstehen.
pub fn icon_image(px: usize) -> egui::ColorImage {
    let Ok(d) = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
    else {
        return egui::ColorImage::new([1, 1], vec![egui::Color32::TRANSPARENT]);
    };
    let (sw, sh) = (d.width as usize, d.height as usize);
    // vormultipliziert, als Gleitkomma
    let src: Vec<[f32; 4]> = d
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let a = p[3] as f32 / 255.0;
            [
                p[0] as f32 * a,
                p[1] as f32 * a,
                p[2] as f32 * a,
                p[3] as f32,
            ]
        })
        .collect();
    // Gewichte je Zielpixel einer Achse: (Quellindex, Anteil)
    let weights = |n_src: usize, n_dst: usize| -> Vec<Vec<(usize, f32)>> {
        let scale = n_src as f32 / n_dst as f32;
        (0..n_dst)
            .map(|i| {
                let (a, b) = (i as f32 * scale, (i + 1) as f32 * scale);
                let mut v = Vec::new();
                let mut k = a.floor() as usize;
                while (k as f32) < b && k < n_src {
                    let w = (b.min(k as f32 + 1.0) - a.max(k as f32)) / scale;
                    if w > 0.0 {
                        v.push((k, w));
                    }
                    k += 1;
                }
                v
            })
            .collect()
    };
    let (wx, wy) = (weights(sw, px), weights(sh, px));
    // erst waagerecht, dann senkrecht
    let mut tmp = vec![[0f32; 4]; px * sh];
    for y in 0..sh {
        for (x, ws) in wx.iter().enumerate() {
            let mut acc = [0f32; 4];
            for &(k, w) in ws {
                let s = src[y * sw + k];
                for c in 0..4 {
                    acc[c] += s[c] * w;
                }
            }
            tmp[y * px + x] = acc;
        }
    }
    let mut out = Vec::with_capacity(px * px);
    for ws in &wy {
        for x in 0..px {
            let mut acc = [0f32; 4];
            for &(k, w) in ws {
                let s = tmp[k * px + x];
                for c in 0..4 {
                    acc[c] += s[c] * w;
                }
            }
            let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
            out.push(egui::Color32::from_rgba_premultiplied(
                q(acc[0]),
                q(acc[1]),
                q(acc[2]),
                q(acc[3]),
            ));
        }
    }
    egui::ColorImage::new([px, px], out)
}
