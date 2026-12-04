//! Wahrnehmungsmaß: SSIMULACRA2 (0–100, ab ≈ 90 „visuell verlustfrei“)
//! zwischen Original und Kandidat, je Kachel. Entscheidend ist nicht nur der
//! Mittelwert, sondern das 5-%-Perzentil der schlechtesten Kacheln: Ein
//! einzelner Himmel mit Blockartefakten soll eine Stufe verbieten, auch wenn
//! der Rest des Bildes gut aussieht.
//!
//! Die Kacheln werden parallel bewertet, die Ergebnisse aber in fester
//! Reihenfolge eingesammelt – das Ergebnis ist deterministisch.

use std::sync::OnceLock;

pub mod color;
pub mod ssim2;
pub use color::{ColorDiff, block_de, color_diff, quantile};

use rayon::prelude::*;
use ssimulacra2::{LinearRgb, compute_frame_ssimulacra2};
use tiu_compressed_jpg_core::Image8;

/// Rechteck (x, y, Breite, Höhe) in Pixeln.
pub type Rect = (usize, usize, usize, usize);

/// Kleinste Kachelkante, die SSIMULACRA2 noch sinnvoll bewertet.
pub const MIN_TILE: usize = 32;

/// Urteil über einen Kandidaten.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    /// Mittelwert über die Kacheln.
    pub mean: f64,
    /// 5-%-Perzentil (die schlechtesten 5 % der Kacheln liegen darunter).
    pub p5: f64,
    /// Schlechteste Kachel.
    pub min: f64,
}

impl Verdict {
    pub fn from_scores(scores: &[f64]) -> Verdict {
        if scores.is_empty() {
            return Verdict {
                mean: 100.0,
                p5: 100.0,
                min: 100.0,
            };
        }
        let mut s = scores.to_vec();
        s.sort_by(|a, b| a.total_cmp(b));
        let idx = ((s.len() - 1) as f64 * 0.05).floor() as usize;
        Verdict {
            mean: s.iter().sum::<f64>() / s.len() as f64,
            p5: s[idx],
            min: s[0],
        }
    }
}

/// Kachelraster über das ganze Bild. Randstreifen schmaler als `size / 2`
/// werden der vorherigen Kachel zugeschlagen, damit keine winzigen Kacheln entstehen.
pub fn tile_grid(width: usize, height: usize, size: usize) -> Vec<Rect> {
    let size = size.max(MIN_TILE);
    let cuts = |len: usize| -> Vec<(usize, usize)> {
        if len <= size {
            return vec![(0, len)];
        }
        let mut v = Vec::new();
        let mut p = 0;
        while p < len {
            let rest = len - p;
            let l = if rest < size + size / 2 { rest } else { size };
            v.push((p, l));
            p += l;
        }
        v
    };
    let xs = cuts(width);
    let ys = cuts(height);
    ys.iter()
        .flat_map(|&(y, h)| xs.iter().map(move |&(x, w)| (x, y, w, h)))
        .collect()
}

/// Helligkeits-Streuung einer Kachel (Standardabweichung der Luma, 0–255).
pub fn activity(img: &Image8, r: Rect) -> f64 {
    let (x0, y0, w, h) = r;
    let c = img.channels;
    let (mut sum, mut sq, mut n) = (0f64, 0f64, 0f64);
    // jede zweite Zeile/Spalte reicht für die Auswahl
    for y in (y0..y0 + h).step_by(2) {
        for x in (x0..x0 + w).step_by(2) {
            let i = (y * img.width + x) * c;
            let l = if c == 1 {
                img.data[i] as f64
            } else {
                0.299 * img.data[i] as f64
                    + 0.587 * img.data[i + 1] as f64
                    + 0.114 * img.data[i + 2] as f64
            };
            sum += l;
            sq += l * l;
            n += 1.0;
        }
    }
    if n == 0.0 {
        return 0.0;
    }
    let m = sum / n;
    (sq / n - m * m).max(0.0).sqrt()
}

/// Feinstruktur einer Kachel: mittlere Laplace-Energie der Helligkeit
/// (|4·Mitte − 4 Nachbarn| / 4). Hoch bei Rauschen, Laub, Stoff; niedrig bei
/// glatten Flächen und Verläufen – auch wenn diese große Kanten enthalten.
pub fn texture(img: &Image8, r: Rect) -> f64 {
    let (x0, y0, w, h) = r;
    if w < 3 || h < 3 {
        return 0.0;
    }
    let c = img.channels;
    let l = |x: usize, y: usize| -> i32 {
        let i = (y * img.width + x) * c;
        if c == 1 {
            img.data[i] as i32 * 4
        } else {
            // ganzzahlige Luma ×4 (Gewichte 1:2:1 genügen hier)
            img.data[i] as i32 + 2 * img.data[i + 1] as i32 + img.data[i + 2] as i32
        }
    };
    let mut sum = 0u64;
    let mut n = 0u64;
    for y in y0 + 1..y0 + h - 1 {
        for x in x0 + 1..x0 + w - 1 {
            let v = 4 * l(x, y) - l(x - 1, y) - l(x + 1, y) - l(x, y - 1) - l(x, y + 1);
            sum += v.unsigned_abs() as u64;
            n += 1;
        }
    }
    sum as f64 / n as f64 / 16.0
}

/// Wählt bis zu `n` repräsentative Kacheln: nach Streuung sortiert, in
/// gleichen Rangabständen – so sind glatte Flächen (Himmel, Haut) ebenso
/// dabei wie feine Strukturen. Deterministisch.
pub fn select_tiles(img: &Image8, tiles: &[Rect], n: usize) -> Vec<Rect> {
    if tiles.len() <= n {
        return tiles.to_vec();
    }
    let mut ranked: Vec<(f64, usize)> = tiles
        .par_iter()
        .enumerate()
        .map(|(i, &r)| (activity(img, r), i))
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut picked: Vec<usize> = (0..n)
        .map(|k| ranked[k * (ranked.len() - 1) / (n - 1).max(1)].1)
        .collect();
    picked.sort_unstable();
    picked.dedup();
    picked.into_iter().map(|i| tiles[i]).collect()
}

/// sRGB (8 Bit) → linear, als Tabelle (schnell und plattformunabhängig gleich).
fn srgb_to_linear() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut t = [0f32; 256];
        for (i, v) in t.iter_mut().enumerate() {
            let c = i as f64 / 255.0;
            *v = if c <= 0.04045 {
                (c / 12.92) as f32
            } else {
                ((c + 0.055) / 1.055).powf(2.4) as f32
            };
        }
        t
    })
}

fn linear(img: &Image8, r: Rect) -> Option<LinearRgb> {
    let lut = srgb_to_linear();
    let (x0, y0, w, h) = r;
    let c = img.channels;
    let mut data = Vec::with_capacity(w * h);
    for y in y0..y0 + h {
        let row = &img.data[(y * img.width + x0) * c..(y * img.width + x0 + w) * c];
        if c == 1 {
            data.extend(row.iter().map(|&v| {
                let l = lut[v as usize];
                [l, l, l]
            }));
        } else {
            data.extend(
                row.as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]]),
            );
        }
    }
    LinearRgb::new(data, w, h).ok()
}

/// SSIMULACRA2 einer Kachel; bei zu kleinen Kacheln 100 (nicht bewertbar).
pub fn tile_score(orig: &Image8, cand: &Image8, r: Rect) -> f64 {
    if r.2 < 8 || r.3 < 8 {
        return 100.0;
    }
    match (linear(orig, r), linear(cand, r)) {
        (Some(a), Some(b)) => compute_frame_ssimulacra2(a, b).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Originalseite von SSIMULACRA2 für eine Kachel vorberechnen (für viele
/// Kandidaten derselben Stelle, siehe [`ssim2`]). `None` bei Kacheln unter 8×8.
pub fn tile_reference(orig: &Image8, r: Rect) -> Option<ssim2::Reference> {
    if r.2 < 8 || r.3 < 8 {
        return None;
    }
    ssim2::Reference::new(linear(orig, r)?)
}

/// Wie [`tile_score`], aber mit vorberechneter Originalseite – gleiche Werte.
pub fn tile_score_with(reference: Option<&ssim2::Reference>, cand: &Image8, r: Rect) -> f64 {
    if r.2 < 8 || r.3 < 8 {
        return 100.0;
    }
    match (reference, linear(cand, r)) {
        (Some(re), Some(b)) => ssim2::score(re, b).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// SSIMULACRA2 je Kachel, in der Reihenfolge von `rects`.
pub fn tile_scores(orig: &Image8, cand: &Image8, rects: &[Rect]) -> Vec<f64> {
    rects
        .par_iter()
        .map(|&r| tile_score(orig, cand, r))
        .collect()
}

/// Bewertet die Kacheln `rects` (gleiche Koordinaten in beiden Bildern).
pub fn verdict(orig: &Image8, cand: &Image8, rects: &[Rect]) -> Verdict {
    Verdict::from_scores(&tile_scores(orig, cand, rects))
}

/// Urteil roh und mit Zuschlägen: `adjusted` = Wert − Zuschlag je Kachel,
/// damit glatte Kacheln einen höheren Wert erreichen müssen.
pub fn verdict_with_bonus(scores: &[f64], bonus: &[f64]) -> (Verdict, Verdict) {
    let adjusted: Vec<f64> = scores.iter().zip(bonus).map(|(s, b)| s - b).collect();
    (
        Verdict::from_scores(scores),
        Verdict::from_scores(&adjusted),
    )
}

/// PSNR der Helligkeit (dB) zwischen zwei gleich großen Bildern. Reines
/// Pixelmaß: misst auch unsichtbare Änderungen im Rauschen mit (99 = gleich).
pub fn psnr_y(a: &Image8, b: &Image8) -> f64 {
    let luma = |img: &Image8, i: usize| -> f64 {
        if img.channels == 1 {
            img.data[i] as f64
        } else {
            let p = &img.data[i * 3..i * 3 + 3];
            0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64
        }
    };
    let n = a.width * a.height;
    let se: f64 = (0..n).map(|i| (luma(a, i) - luma(b, i)).powi(2)).sum();
    let mse = se / n.max(1) as f64;
    if mse == 0.0 {
        99.0
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}

/// SSIMULACRA2 über das ganze Bild (für Berichte und die Bewertung, nicht für die Suche).
pub fn global_score(orig: &Image8, cand: &Image8) -> f64 {
    tile_score(orig, cand, (0, 0, orig.width, orig.height))
}

#[cfg(test)]
mod tests {
    #[test]
    fn cached_reference_is_bit_identical() {
        // verschiedene Größen, auch ungerade (Randbehandlung beim Verkleinern)
        for (w, h) in [(256, 256), (77, 53), (8, 8), (300, 140)] {
            let mk = |seed: u32| {
                let mut s = seed;
                let d: Vec<u8> = (0..w * h * 3)
                    .map(|i| {
                        s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
                        ((i % (w * 3)) as u32 / 3 + (s >> 27)) as u8
                    })
                    .collect();
                Image8::new(w, h, 3, d).unwrap()
            };
            let (a, b) = (mk(1), mk(2));
            let r = (0, 0, w, h);
            let want = tile_score(&a, &b, r);
            let re = tile_reference(&a, r);
            let got = tile_score_with(re.as_ref(), &b, r);
            assert_eq!(want.to_bits(), got.to_bits(), "{w}x{h}: {want} vs {got}");
            // gleiche Referenz für mehrere Kandidaten
            assert_eq!(
                tile_score(&a, &a, r).to_bits(),
                tile_score_with(re.as_ref(), &a, r).to_bits()
            );
        }
    }

    use super::*;

    fn noise(w: usize, h: usize, seed: u32) -> Image8 {
        let mut s = seed;
        let data = (0..w * h * 3)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (s >> 24) as u8
            })
            .collect();
        Image8::new(w, h, 3, data).unwrap()
    }

    #[test]
    fn grid_covers_image_without_tiny_tiles() {
        let g = tile_grid(1000, 300, 256);
        let area: usize = g.iter().map(|r| r.2 * r.3).sum();
        assert_eq!(area, 1000 * 300);
        assert!(g.iter().all(|r| r.2 >= 128 && r.3 >= 128));
        assert_eq!(tile_grid(20, 10, 256), vec![(0, 0, 20, 10)]);
    }

    #[test]
    fn identical_images_score_100_and_noise_scores_low() {
        let a = noise(64, 64, 1);
        let rects = tile_grid(64, 64, 32);
        let v = verdict(&a, &a, &rects);
        assert!(v.min > 99.9, "{v:?}");
        let b = noise(64, 64, 2);
        assert!(verdict(&a, &b, &rects).mean < 50.0);
    }

    #[test]
    fn percentile_and_selection() {
        let v = Verdict::from_scores(&[90.0, 10.0, 80.0, 70.0]);
        assert_eq!((v.min, v.p5), (10.0, 10.0));
        assert!((v.mean - 62.5).abs() < 1e-9);
        let img = noise(512, 512, 3);
        let tiles = tile_grid(512, 512, 64);
        let s = select_tiles(&img, &tiles, 10);
        assert_eq!(s, select_tiles(&img, &tiles, 10));
        assert!(s.len() <= 10 && !s.is_empty());
    }
}
