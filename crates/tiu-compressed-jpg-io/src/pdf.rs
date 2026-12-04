//! PDF-Seiten als Bilder rendern (hayro, reines Rust). Jede Seite wird in der
//! Auflösung des Originals gerastert: Besteht sie aus eingebetteten Bildern
//! (Scan, Foto), bestimmt deren Auflösung die Pixelmaße. Seiten mit sichtbarem
//! Text mindestens und Seiten ohne große Bilder genau [`DEFAULT_DPI`] –
//! Vektorgrafik hat keine eigene Auflösung.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_syntax::object::{Dict, Stream};
use hayro::hayro_interpret::hayro_syntax::page::Page;
use hayro::hayro_interpret::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, InterpreterWarning, SoftMask, interpret_page,
};
use hayro::kurbo::{BezPath, Rect};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use tiu_compressed_jpg_core::{AppSegment, Error, Image8, Metadata};

use crate::Loaded;

/// Auflösung für Seiten, die selbst keine vorgeben (Text, Vektorgrafik).
pub const DEFAULT_DPI: f64 = 300.0;
/// Grenzen für aus Bildern abgeleitete Auflösungen.
const MIN_DPI: f64 = 36.0;
const MAX_DPI: f64 = 2400.0;
/// Größte Seite in Pixeln (Speicherschutz) und größte Kantenlänge des Renderers.
const MAX_PIXELS: f64 = 100e6;
const MAX_SIDE: f64 = 65_000.0;
/// Bilder unter diesem Flächenanteil (Logos, Stempel) bestimmen nichts.
const MIN_IMAGE_SHARE: f64 = 0.02;
/// Ab diesem Anteil gilt die Seite als Bildseite.
const IMAGE_PAGE_SHARE: f64 = 0.5;

/// Eine gerenderte Seite.
pub struct RenderedPage {
    /// Nummer ab 1.
    pub number: usize,
    pub count: usize,
    /// Verwendete Auflösung.
    pub dpi: f64,
    /// Bild samt Auflösungsangabe (JFIF) in den Metadaten.
    pub loaded: Loaded,
}

fn unsupported(msg: impl Into<String>) -> Error {
    Error::Unsupported(msg.into())
}

/// Was auf einer Seite liegt – nur das, was die Auflösung bestimmt.
#[derive(Default)]
struct Survey {
    page_area: f64,
    /// Summe der Flächenanteile großer Bilder.
    image_share: f64,
    /// Höchste Bildauflösung (Pixel je Punkt).
    image_ppp: f64,
    visible_text: bool,
    /// Pixelmaße (wie auf der Seite ausgerichtet) eines seitenfüllenden Bilds.
    full_page: Option<(u32, u32)>,
}

/// Ab diesem Anteil füllt ein Bild die Seite.
const FULL_PAGE_SHARE: f64 = 0.98;

impl Survey {
    fn dpi(&self) -> f64 {
        if self.image_share < IMAGE_PAGE_SHARE {
            return DEFAULT_DPI;
        }
        let native = (self.image_ppp * 72.0).clamp(MIN_DPI, MAX_DPI);
        if self.visible_text {
            native.max(DEFAULT_DPI)
        } else {
            native
        }
    }
}

/// Maße eines Masken-Stroms (`/Mask` oder `/SMask`), falls vorhanden.
fn mask_size(dict: &Dict<'_>, key: &[u8]) -> Option<(u32, u32)> {
    let mask = dict.get::<Stream<'_>>(key)?;
    let d = mask.dict();
    Some((d.get::<u32>(b"Width")?, d.get::<u32>(b"Height")?))
}

impl<'a> Device<'a> for Survey {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, mode: &DrawMode) {
        // Unsichtbarer Text (OCR-Ebene eines Scans) zählt nicht.
        self.visible_text |= !matches!(mode, DrawMode::Invisible);
    }
    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let (w, h) = (f64::from(image.width()), f64::from(image.height()));
        // Abbildung Bildpixel → Punkte
        let [a, b, c, d, _, _] = props.transform.as_coeffs();
        let area = (a * d - b * c).abs() * w * h;
        if self.page_area <= 0.0 || area <= 0.0 || !area.is_finite() {
            return;
        }
        let share = (area / self.page_area).min(1.0);
        if share < MIN_IMAGE_SHARE {
            return;
        }
        // Eine feinere Maske (MRC-Scans) hebt die Auflösung an.
        let mut factor: f64 = 1.0;
        if let Image::Raster(r) = &image {
            for key in [&b"Mask"[..], b"SMask"] {
                if let Some((mw, mh)) = mask_size(r.stream().dict(), key) {
                    factor = factor.max(f64::from(mw) / w).max(f64::from(mh) / h);
                }
            }
        }
        let ppp = factor / a.hypot(b).min(c.hypot(d));
        if ppp.is_finite() {
            self.image_share += share;
            if share >= FULL_PAGE_SHARE && factor == 1.0 && ppp >= self.image_ppp {
                let (w, h) = (image.width(), image.height());
                // um 90° gedreht liegende Bilder: Seiten tauschen
                self.full_page = Some(if a.abs() >= b.abs() { (w, h) } else { (h, w) });
            }
            self.image_ppp = self.image_ppp.max(ppp);
        }
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// Seiteninhalt für die Wahl der Auflösung untersuchen.
fn survey<'a>(page: &Page<'a>, cache: &InterpreterCache<'a>) -> Survey {
    let (w, h) = page.render_dimensions();
    let (w, h) = (f64::from(w), f64::from(h));
    let mut survey = Survey {
        page_area: w * h,
        ..Survey::default()
    };
    let mut context = Context::new(
        page.initial_transform(true).to_kurbo(),
        Rect::new(0.0, 0.0, w, h),
        cache,
        page.xref(),
        InterpreterSettings::default(),
    );
    interpret_page(page, &mut context, &mut survey);
    survey
}

/// Weichen die berechneten Maße nur durch gerundete Seitenmaße vom
/// seitenfüllenden Bild ab, gelten genau dessen Pixelmaße.
fn snap(size: (u32, u32), full_page: Option<(u32, u32)>) -> (u32, u32) {
    let close = |a: u32, b: u32| a.abs_diff(b) <= (b / 200).max(1);
    match full_page {
        Some(f) if close(size.0, f.0) && close(size.1, f.1) => f,
        _ => size,
    }
}

/// Pixelmaße einer Seite bei `dpi`, gegebenenfalls auf die Grenzen verkleinert.
/// Rückgabe: Breite, Höhe, tatsächliche Auflösung.
fn pixel_size(width_pt: f64, height_pt: f64, dpi: f64) -> (u32, u32, f64) {
    let mut s = dpi / 72.0;
    s = s.min((MAX_PIXELS / (width_pt * height_pt)).sqrt());
    s = s.min(MAX_SIDE / width_pt.max(height_pt));
    let px = |pt: f64| (pt * s).round().max(1.0) as u32;
    (px(width_pt), px(height_pt), s * 72.0)
}

/// JFIF-Kopf mit Auflösung in dpi, damit die Druckgröße der Seite stimmt.
fn jfif(dpi: f64) -> AppSegment {
    let d = (dpi.round().clamp(1.0, 65_535.0) as u16).to_be_bytes();
    let mut data = b"JFIF\0\x01\x02\x01".to_vec();
    data.extend_from_slice(&[d[0], d[1], d[0], d[1], 0, 0]);
    AppSegment { marker: 0xE0, data }
}

fn render_page<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    survey_cache: &InterpreterCache<'a>,
) -> Result<(Image8, f64, Vec<String>), Error> {
    let found: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let sink = found.clone();
    let settings = InterpreterSettings {
        warning_sink: Arc::new(move |w| {
            let text = match w {
                InterpreterWarning::UnsupportedFont => "a font could not be loaded",
                InterpreterWarning::ImageDecodeFailure => "an image could not be decoded",
                _ => "part of the page could not be drawn",
            };
            if let Ok(mut f) = sink.lock()
                && !f.contains(&text)
            {
                f.push(text);
            }
        }),
        ..InterpreterSettings::default()
    };
    let (wp, hp) = page.render_dimensions();
    let (wp, hp) = (f64::from(wp), f64::from(hp));
    if !(wp > 0.0 && hp > 0.0 && wp.is_finite() && hp.is_finite()) {
        return Err(unsupported("PDF page without a valid size"));
    }
    let found_on_page = survey(page, survey_cache);
    let wanted = found_on_page.dpi();
    let (w, h, dpi) = pixel_size(wp, hp, wanted);
    let (w, h) = snap((w, h), found_on_page.full_page);
    // Der Renderer schneidet ab: ein Hundertstelpixel Zugabe trifft die Maße.
    let scale = |px: u32, pt: f64| ((f64::from(px) + 0.01) / pt) as f32;
    let pixmap = render(
        page,
        cache,
        &settings,
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale(w, wp),
            y_scale: scale(h, hp),
            bg_color: WHITE,
        },
    );
    let (w, h) = (usize::from(pixmap.width()), usize::from(pixmap.height()));
    // Hintergrund ist deckend weiß, Alpha also überall 255.
    let rgb: Vec<u8> = pixmap
        .data_as_u8_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let image =
        Image8::new(w, h, 3, rgb).ok_or_else(|| unsupported("PDF: unexpected page size"))?;
    let mut warnings: Vec<String> = found
        .lock()
        .map(|f| f.iter().map(|s| s.to_string()).collect())
        .unwrap_or_default();
    if dpi + 0.5 < wanted {
        warnings.push(format!(
            "page too large for {wanted:.0} dpi, rendered at {dpi:.0} dpi"
        ));
    }
    Ok((image, dpi, warnings))
}

/// Alle Seiten nacheinander rendern und an `each` übergeben (immer nur eine
/// Seite im Speicher). Ein Fehler – auch aus `each` – beendet den Durchlauf.
pub fn for_each_page(
    mut data: Vec<u8>,
    mut each: impl FnMut(RenderedPage) -> Result<(), Error>,
) -> Result<(), Error> {
    let damaged = || unsupported("PDF: damaged or unsupported file");
    let broken = crate::pdf_jpeg::repair(&mut data);
    let pdf = catch_unwind(AssertUnwindSafe(|| Pdf::new(data)))
        .map_err(|_| damaged())?
        .map_err(|e| match e {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
                unsupported("password-protected PDF is not supported")
            }
            LoadPdfError::Decryption(_) => unsupported("PDF encryption is not supported"),
            LoadPdfError::Invalid => damaged(),
        })?;
    let pages = pdf.pages();
    let count = pages.len();
    if count == 0 {
        return Err(unsupported("PDF without pages"));
    }
    let cache = RenderCache::new();
    let survey_cache = InterpreterCache::new();
    for (index, page) in pages.iter().enumerate() {
        let number = index + 1;
        // Absturz im Renderer bei kaputten Dateien: nur diese PDF schlägt fehl.
        let (image, dpi, mut warnings) = catch_unwind(AssertUnwindSafe(|| {
            render_page(page, &cache, &survey_cache)
        }))
        .map_err(|_| unsupported(format!("PDF: page {number} could not be rendered")))??;
        if broken > 0 && number == 1 {
            warnings.push(format!(
                "{broken} embedded JPEG image(s) may be shown with wrong colors – please check"
            ));
        }
        each(RenderedPage {
            number,
            count,
            dpi,
            loaded: Loaded {
                image,
                meta: Metadata {
                    segments: vec![jfif(dpi)],
                    ..Metadata::default()
                },
                jpeg: None,
                input_bytes: 0,
                warnings,
            },
        })?;
    }
    Ok(())
}

/// Kleine synthetische PDFs für Tests (auch anderer Crates).
#[doc(hidden)]
pub mod testing {
    /// Seite für [`pdf`]: Größe in Punkten, Zeichenbefehle und optional ein
    /// Graubild (Breite, Höhe, Pixel), das als `/Im` angesprochen wird.
    #[derive(Clone)]
    pub struct TestPage {
        pub width: u32,
        pub height: u32,
        pub content: String,
        pub image: Option<(u32, u32, Vec<u8>)>,
    }

    /// Eine Seite, die ein JPEG in Originalgröße (72 dpi) zeigt.
    pub fn jpeg_pdf(jpeg: &[u8], width: u32, height: u32) -> Vec<u8> {
        let content = format!("q {width} 0 0 {height} 0 0 cm /Im Do Q");
        let image = format!(
            "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"
        );
        build(
            &[TestPage {
                width,
                height,
                content,
                image: None,
            }],
            Some((image, jpeg)),
        )
    }

    pub fn pdf(pages: &[TestPage]) -> Vec<u8> {
        build(pages, None)
    }

    fn build(pages: &[TestPage], jpeg: Option<(String, &[u8])>) -> Vec<u8> {
        // Objekte: 1 Katalog, 2 Seitenbaum, 3 Schrift, je Seite Seite/Inhalt/Bild
        let kids: Vec<String> = (0..pages.len())
            .map(|i| format!("{} 0 R", 4 + 3 * i))
            .collect();
        let mut objects: Vec<Vec<u8>> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {} >>",
                kids.join(" "),
                pages.len()
            )
            .into_bytes(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ];
        let stream = |dict: String, data: &[u8]| {
            let mut o = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
            o.extend_from_slice(data);
            o.extend_from_slice(b"\nendstream");
            o
        };
        for (i, p) in pages.iter().enumerate() {
            let base = 4 + 3 * i;
            let xobject = if p.image.is_some() || jpeg.is_some() {
                format!("/XObject << /Im {} 0 R >>", base + 2)
            } else {
                String::new()
            };
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R \
                     /Resources << /Font << /F 3 0 R >> {xobject} >> >>",
                    p.width,
                    p.height,
                    base + 1
                )
                .into_bytes(),
            );
            objects.push(stream(String::new(), p.content.as_bytes()));
            if let Some((dict, data)) = &jpeg {
                objects.push(stream(dict.clone(), data));
                continue;
            }
            objects.push(match &p.image {
                Some((w, h, px)) => stream(
                    format!(
                        "/Type /XObject /Subtype /Image /Width {w} /Height {h} \
                         /ColorSpace /DeviceGray /BitsPerComponent 8"
                    ),
                    px,
                ),
                None => b"null".to_vec(),
            });
        }
        let mut out = b"%PDF-1.5\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for o in offsets {
            out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{TestPage, pdf};
    use super::*;

    fn pages(data: Vec<u8>) -> Vec<RenderedPage> {
        let mut out = Vec::new();
        for_each_page(data, |p| {
            out.push(p);
            Ok(())
        })
        .unwrap();
        out
    }

    fn checker(w: u32, h: u32) -> Vec<u8> {
        (0..w * h)
            .map(|i| {
                if (i % w / 8 + i / w / 8).is_multiple_of(2) {
                    20
                } else {
                    230
                }
            })
            .collect()
    }

    /// Seitenfüllendes Bild: gerendert in genau dessen Pixelmaßen.
    #[test]
    fn scan_page_keeps_image_resolution() {
        // 200 × 100 Punkte mit 417 × 208 Pixeln (≈ 150 dpi)
        let got = pages(pdf(&[TestPage {
            width: 200,
            height: 100,
            content: "q 200 0 0 100 0 0 cm /Im Do Q".into(),
            image: Some((417, 208, checker(417, 208))),
        }]));
        let img = &got[0].loaded.image;
        assert_eq!((img.width, img.height), (417, 208));
        assert!((got[0].dpi - 150.0).abs() < 1.0, "{}", got[0].dpi);
        // Pixel stimmen (Schachbrett, links oben dunkel)
        assert!(img.data[0] < 40);
        assert!(img.data[8 * 3] > 200);
    }

    /// Text hat keine eigene Auflösung: 300 dpi, mehrere Seiten in Reihenfolge.
    #[test]
    fn text_pages_use_default_resolution() {
        let page = |t: &str| TestPage {
            width: 144,
            height: 72,
            content: format!("BT /F 24 Tf 10 30 Td ({t}) Tj ET"),
            image: None,
        };
        let got = pages(pdf(&[page("eins"), page("zwei")]));
        assert_eq!(got.len(), 2);
        assert_eq!((got[1].number, got[1].count), (2, 2));
        let img = &got[0].loaded.image;
        assert_eq!((img.width, img.height), (600, 300));
        assert!(img.data.iter().any(|&v| v < 80), "text not drawn");
        assert_eq!(&img.data[..3], &[255, 255, 255]);
    }

    /// Kleines hochauflösendes Logo bestimmt die Seite nicht.
    #[test]
    fn small_image_does_not_set_resolution() {
        let got = pages(pdf(&[TestPage {
            width: 144,
            height: 72,
            content: "q 20 0 0 20 0 0 cm /Im Do Q".into(),
            image: Some((800, 800, checker(800, 800))),
        }]));
        assert_eq!(got[0].dpi.round(), DEFAULT_DPI);
    }

    #[test]
    fn huge_pages_are_limited() {
        let (w, h, dpi) = pixel_size(14_400.0, 14_400.0, 300.0);
        assert!(f64::from(w) * f64::from(h) <= MAX_PIXELS * 1.001);
        assert!(dpi < 300.0);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(for_each_page(b"%PDF-1.7 nonsense".to_vec(), |_| Ok(())).is_err());
    }
}
