//! Neuquantisierung im DCT-Raum (M4c): Ein vorhandenes JPEG wird nicht über
//! Pixel neu kodiert, sondern seine quantisierten Koeffizienten werden direkt
//! auf gröbere Tabellen umgerechnet: `c' = round(c · q_alt / q_neu)`.
//!
//! Vorteile gegenüber dem Weg über Pixel: kein zweites Runden der Pixel und
//! der Farbumrechnung, die Farbebenen und die Unterabtastung des Originals
//! bleiben exakt erhalten, und bei unveränderter Tabelle bleibt jeder
//! Koeffizient unverändert. Die neuen Tabellen sind nie feiner als die alten
//! (`q_neu ≥ q_alt` je Frequenz) – feiner würde nur Bits ohne Gewinn kosten.

use tiu_compressed_jpg_core::TableSet;

use crate::coeff::{CoefImage, Component};
use crate::tables;
use rayon::prelude::*;

use crate::trellis::{RateModel, count_block, quantize_block};

/// Zickzack-Position → natürliche Position (Zeile für Zeile).
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Natürliche Tabelle → Zickzack-Reihenfolge.
fn to_zigzag(natural: &[u16; 64]) -> [u16; 64] {
    std::array::from_fn(|k| natural[ZIGZAG[k]])
}

/// Kantenlänge einer MCU in Pixeln (x, y) – Ausschnitte müssen daran liegen.
pub fn mcu_size(img: &CoefImage) -> (usize, usize) {
    if img.components.len() == 1 {
        return (8, 8);
    }
    let hmax = img
        .components
        .iter()
        .map(|c| c.h as usize)
        .max()
        .unwrap_or(1);
    let vmax = img
        .components
        .iter()
        .map(|c| c.v as usize)
        .max()
        .unwrap_or(1);
    (8 * hmax, 8 * vmax)
}

/// Ausschnitt `(x0, y0, w, h)` als eigenes Koeffizientenbild. `x0`/`y0`
/// müssen Vielfache der MCU-Größe sein; jeder Block bleibt unverändert, ein
/// Ausschnitt dekodiert also (bis auf die Farbglättung an seinen Rändern)
/// genau wie dieselbe Stelle des ganzen Bildes.
pub fn crop(img: &CoefImage, x0: usize, y0: usize, w: usize, h: usize) -> CoefImage {
    let (mw, mh) = mcu_size(img);
    debug_assert!(
        x0.is_multiple_of(mw) && y0.is_multiple_of(mh),
        "crop not MCU-aligned"
    );
    let single = img.components.len() == 1;
    let (mx, my) = (w.div_ceil(mw), h.div_ceil(mh));
    let components = img
        .components
        .iter()
        .map(|c| {
            let (bw, bh) = if single {
                (w.div_ceil(8), h.div_ceil(8))
            } else {
                (mx * c.h as usize, my * c.v as usize)
            };
            let (bx0, by0) = if single {
                (x0 / 8, y0 / 8)
            } else {
                (x0 / mw * c.h as usize, y0 / mh * c.v as usize)
            };
            let mut blocks = Vec::with_capacity(bw * bh);
            for by in 0..bh {
                for bx in 0..bw {
                    let (sx, sy) = (bx0 + bx, by0 + by);
                    blocks.push(if sx < c.blocks_w && sy < c.blocks_h {
                        c.blocks[sy * c.blocks_w + sx]
                    } else {
                        [0; 64]
                    });
                }
            }
            Component {
                blocks_w: bw,
                blocks_h: bh,
                blocks,
                ..c.clone()
            }
        })
        .collect();
    CoefImage {
        width: w,
        height: h,
        components,
        qtables: img.qtables,
    }
}

/// Neue Tabelle einer Komponente: skalierte Grundtabelle, aber nirgends
/// feiner als die alte. Zickzack-Reihenfolge.
fn target_table(old: &[u16; 64], new_natural: &[u16; 64]) -> [u16; 64] {
    let new = to_zigzag(new_natural);
    std::array::from_fn(|k| new[k].max(old[k]))
}

/// Wunschwert in Achteln (`x8`) auf `q_neu` runden; genau halbe Werte zur
/// Null hin. Bei JPEG-Eingaben ist `x8 = 8 · c · q_alt`: Der wahre
/// Koeffizient liegt irgendwo in `(c ± ½) · q_alt` und ist laplaceverteilt,
/// also eher näher an null – bei Gleichstand (häufig, z. B. `q_neu = 2·q_alt`)
/// ist die kleinere Stufe die bessere Schätzung und spart Bits. Bei
/// unveränderter Tabelle bleibt `c` exakt erhalten.
fn round8(x8: i32, q_new: u16) -> i16 {
    let den = 16 * q_new as i32;
    let m = (2 * x8.abs() + 8 * q_new as i32 - 1) / den;
    (if x8 < 0 { -m } else { m }) as i16
}

/// Runden wie jpeg-encoder (libjpeg `compute_reciprocal`): Division durch
/// `8 · q` per Kehrwert mit Korrektur – rundet schon ab etwa 0,46 Stufen auf.
/// Für DCT-Werte aus [`crate::fdct`], damit der Weg ohne Trellis dieselben
/// Stufen liefert wie die Kodierung über Pixel (gemessen: genaues Runden bei
/// 0,5 spart Bits, verliert bei SSIMULACRA2 aber mehr, PLAN.md „Stand M4d“).
pub(crate) fn round_like_encoder(x8: i32, q: u16) -> i16 {
    const SHIFT: u32 = 15;
    let d = 8 * q as i32;
    let (mut recip, mut corr) = ((1 << SHIFT) / d, d / 2);
    let frac = (1 << SHIFT) % d;
    if frac != 0 {
        if frac <= corr {
            corr += 1;
        } else {
            recip += 1;
        }
    }
    let m = ((x8.abs() + corr) * recip) >> SHIFT;
    (if x8 < 0 { -m } else { m }) as i16
}

/// DCT-Werte aus [`crate::fdct`] (keine Tabellen) statt eines JPEGs?
fn is_ideal(img: &CoefImage) -> bool {
    img.qtables.iter().all(Option::is_none)
}

/// Rundung passend zur Herkunft der Werte.
fn rounding(img: &CoefImage) -> fn(i32, u16) -> i16 {
    if is_ideal(img) {
        round_like_encoder
    } else {
        round8
    }
}

/// Faktor auf Achtel und Zieltabelle einer Komponente.
type Plan = ([i32; 64], [u16; 64]);

/// Je Komponente: Faktor auf Achtel (`8 · q_alt`, bei DCT-Werten aus
/// [`crate::fdct`] 1) und Zieltabelle (Zickzack; bei JPEG nie feiner als die
/// alte). DCT-Werte erkennt man an fehlenden Tabellen.
fn plan(
    img: &CoefImage,
    set: TableSet,
    luma_milli: u32,
    chroma_milli: u32,
) -> Result<Vec<Plan>, tiu_compressed_jpg_core::Error> {
    let (luma, chroma) = tables::scaled(set, luma_milli, chroma_milli);
    let ideal = is_ideal(img);
    img.components
        .iter()
        .enumerate()
        .map(|(ci, c)| {
            let base = if ci == 0 { &luma } else { &chroma };
            if ideal {
                return Ok(([1; 64], to_zigzag(base)));
            }
            let old = img.qtables[c.tq as usize & 3].ok_or_else(|| {
                tiu_compressed_jpg_core::Error::Unsupported(
                    "JPEG coefficients: missing quantization table".into(),
                )
            })?;
            Ok((
                std::array::from_fn(|k| 8 * old[k] as i32),
                target_table(&old, base),
            ))
        })
        .collect()
}

/// Koeffizienten auf die Tabellen `set` (Luma `luma_milli`, Farbe
/// `chroma_milli`, wie [`tables::scaled`]) umrechnen. Erste Komponente =
/// Helligkeit, übrige = Farbe. Komponenten mit gleicher Ziel-Tabelle teilen
/// sich einen Tabellenplatz. `img` ist ein JPEG ([`crate::coeff::decode`])
/// oder – ohne Tabellen – DCT-Werte in Achteln aus [`crate::fdct::forward`].
/// `lambda > 0`: Wechselkoeffizienten per [`trellis`] wählen statt runden.
pub fn requantize(
    img: &CoefImage,
    set: TableSet,
    luma_milli: u32,
    chroma_milli: u32,
    lambda: f32,
    rate: Option<&RateModel>,
) -> Result<CoefImage, tiu_compressed_jpg_core::Error> {
    let plan = plan(img, set, luma_milli, chroma_milli)?;
    let round = rounding(img);
    let mut qtables: [Option<[u16; 64]>; 4] = [None; 4];
    let mut components = Vec::with_capacity(img.components.len());
    for (c, (mult, new)) in img.components.iter().zip(&plan) {
        // Platz suchen: gleiche Tabelle schon vergeben, sonst nächster freier
        let slot = match qtables.iter().position(|t| *t == Some(*new)) {
            Some(s) => s,
            None => {
                let s = qtables.iter().position(Option::is_none).ok_or_else(|| {
                    tiu_compressed_jpg_core::Error::Unsupported("too many components".into())
                })?;
                qtables[s] = Some(*new);
                s
            }
        };
        let blocks = c
            .blocks
            .par_iter()
            .map(|b| std::array::from_fn(|k| round(b[k] as i32 * mult[k], new[k])))
            .collect();
        components.push(Component {
            tq: slot as u8,
            blocks,
            ..c.clone()
        });
    }
    if lambda > 0.0 {
        let own;
        let rate = match rate {
            Some(r) => r,
            None => {
                own = RateModel::from_blocks(
                    components
                        .iter()
                        .enumerate()
                        .flat_map(|(ci, c)| c.blocks.iter().map(move |b| (ci.min(1), *b))),
                );
                &own
            }
        };
        let ideal = is_ideal(img);
        for (ci, (c, src)) in components.iter_mut().zip(&img.components).enumerate() {
            let (mult, new) = &plan[ci];
            c.blocks.par_iter_mut().zip(&src.blocks).for_each(|(b, s)| {
                let x8 = std::array::from_fn(|k| s[k] as i32 * mult[k]);
                *b = quantize_block(&x8, new, b[0], rate, ci.min(1), lambda, ideal);
            });
        }
    }
    Ok(CoefImage {
        width: img.width,
        height: img.height,
        components,
        qtables,
    })
}

/// Zwei Symbolstatistiken addieren.
fn add_freq(mut a: [[u32; 256]; 2], b: [[u32; 256]; 2]) -> [[u32; 256]; 2] {
    for t in 0..2 {
        for k in 0..256 {
            a[t][k] += b[t][k];
        }
    }
    a
}

/// Stichprobe für [`rate_model`]: jeder so vielte Block (ungerade, damit
/// nicht immer dieselben Spalten gezählt werden).
const RATE_STRIDE: usize = 7;

/// Bitkosten-Modell für [`requantize`] mit `lambda > 0`: Symbolstatistik des
/// ganzen Bildes bei gewöhnlichem Runden auf dieselben Tabellen. Probekacheln
/// bekommen so dieselben Entscheidungen wie die Vollkodierung.
pub fn rate_model(
    img: &CoefImage,
    set: TableSet,
    luma_milli: u32,
    chroma_milli: u32,
) -> Result<RateModel, tiu_compressed_jpg_core::Error> {
    let plan = plan(img, set, luma_milli, chroma_milli)?;
    let round = rounding(img);
    // parallel zählen, ganze Zahlen addieren – unabhängig von der Aufteilung
    let mut freq = [[0u32; 256]; 2];
    for (ci, (c, (mult, new))) in img.components.iter().zip(plan).enumerate() {
        let f = c
            .blocks
            .par_iter()
            // jeder RATE_STRIDE-te Block genügt für die Statistik
            .step_by(RATE_STRIDE)
            .fold(
                || [[0u32; 256]; 2],
                |mut f, b| {
                    let r = std::array::from_fn(|k| round(b[k] as i32 * mult[k], new[k]));
                    count_block(&mut f, ci, &r);
                    f
                },
            )
            .reduce(|| [[0u32; 256]; 2], add_freq);
        freq = add_freq(freq, f);
    }
    Ok(RateModel::from_freq(freq))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coeff::{decode, encode_baseline};
    use crate::{EncodeParams, Sampling, encode, quality_to_scale};
    use tiu_compressed_jpg_core::Image8;

    fn sample(w: usize, h: usize) -> Image8 {
        let mut s = 3u32;
        let mut d = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = (s >> 28) as usize;
                d.extend_from_slice(&[
                    ((x * 2 + n) % 256) as u8,
                    ((y * 3 + n) % 256) as u8,
                    ((x + 2 * y) % 256) as u8,
                ]);
            }
        }
        Image8::new(w, h, 3, d).unwrap()
    }

    fn camera(img: &Image8, s: Sampling) -> Vec<u8> {
        let p = EncodeParams {
            scale_milli: quality_to_scale(95.0),
            chroma_scale_milli: quality_to_scale(95.0),
            tables: TableSet::AnnexK,
            sampling: s,
            progressive: false,
        };
        encode(img, &p).unwrap()
    }

    fn pixels(jpeg: &[u8]) -> Vec<u8> {
        jpeg_decoder::Decoder::new(std::io::Cursor::new(jpeg))
            .decode()
            .unwrap()
    }

    #[test]
    fn rescale_rounds_symmetrically() {
        let rescale = |c: i16, qo: u16, qn: u16| round8(8 * c as i32 * qo as i32, qn);
        assert_eq!(rescale(5, 2, 4), 2); // 2,5 → 2 (zur Null)
        assert_eq!(rescale(-5, 2, 4), -2);
        assert_eq!(rescale(7, 2, 4), 3); // 3,5 → 3

        assert_eq!(rescale(7, 3, 3), 7);
        assert_eq!(rescale(1, 2, 5), 0);
    }

    #[test]
    fn finer_target_keeps_everything() {
        let ci = decode(&camera(&sample(64, 48), Sampling::S420)).unwrap();
        // Skalierung 1 ‰ ergibt überall Tabellenwert 1 → nie feiner als alt
        let rq = requantize(&ci, TableSet::MsSsim, 1, 1, 0.0, None).unwrap();
        for (a, b) in ci.components.iter().zip(&rq.components) {
            assert_eq!(a.blocks, b.blocks);
        }
    }

    #[test]
    fn trellis_saves_bits_and_shares_model_with_crops() {
        let img = sample(128, 96);
        let ci = decode(&camera(&img, Sampling::S420)).unwrap();
        let plain = requantize(&ci, TableSet::MsSsim, 800, 800, 0.0, None).unwrap();
        let model = rate_model(&ci, TableSet::MsSsim, 800, 800).unwrap();
        let tr = requantize(&ci, TableSet::MsSsim, 800, 800, 0.1, Some(&model)).unwrap();
        assert!(encode_baseline(&tr).unwrap().len() < encode_baseline(&plain).unwrap().len());
        // nie betragsgrößer als gewöhnliches Runden, gleiches Vorzeichen, DC gleich
        for (a, b) in plain.components.iter().zip(&tr.components) {
            for (x, y) in a.blocks.iter().zip(&b.blocks) {
                assert_eq!(x[0], y[0]);
                for k in 1..64 {
                    assert!(
                        y[k].abs() <= x[k].abs() && (y[k] == 0 || y[k].signum() == x[k].signum())
                    );
                }
            }
        }
        // Ausschnitt mit demselben Modell: Blöcke identisch mit dem ganzen Bild
        let part = requantize(
            &crop(&ci, 16, 16, 64, 48),
            TableSet::MsSsim,
            800,
            800,
            0.1,
            Some(&model),
        )
        .unwrap();
        let full = crop(&tr, 16, 16, 64, 48);
        for (a, b) in part.components.iter().zip(&full.components) {
            assert_eq!(a.blocks, b.blocks);
        }
    }

    #[test]
    fn coarser_tables_shrink_and_stay_close() {
        for s in [Sampling::S444, Sampling::S422, Sampling::S420] {
            let img = sample(96, 80);
            let orig = camera(&img, s);
            let ci = decode(&orig).unwrap();
            let rq = requantize(&ci, TableSet::MsSsim, 1500, 1500, 0.0, None).unwrap();
            let out = encode_baseline(&rq).unwrap();
            assert!(out.len() < encode_baseline(&ci).unwrap().len());
            // Tabellen nie feiner als das Original
            for c in &rq.components {
                let new = rq.qtables[c.tq as usize].unwrap();
                let old = ci.qtables[ci.components[0].tq as usize].unwrap();
                if c.id == ci.components[0].id {
                    assert!(new.iter().zip(old).all(|(n, o)| *n >= o));
                }
            }
            let (a, b) = (pixels(&orig), pixels(&out));
            let mse = a
                .iter()
                .zip(&b)
                .map(|(x, y)| (*x as f64 - *y as f64).powi(2))
                .sum::<f64>()
                / a.len() as f64;
            assert!(mse < 60.0, "{s:?}: mse {mse}");
        }
    }

    #[test]
    fn crop_matches_full_image_inside() {
        for s in [Sampling::S444, Sampling::S422, Sampling::S420] {
            let img = sample(160, 128);
            let ci = decode(&camera(&img, s)).unwrap();
            let (mw, mh) = mcu_size(&ci);
            let (x0, y0, w, h) = (2 * mw, 2 * mh, 160 - 2 * mw, 64);
            let part = pixels(&encode_baseline(&crop(&ci, x0, y0, w, h)).unwrap());
            let full = pixels(&encode_baseline(&ci).unwrap());
            // Inneres (ohne 16 px Rand) gleich
            for y in 16..h - 16 {
                for x in 16..w - 16 {
                    for k in 0..3 {
                        assert_eq!(
                            part[(y * w + x) * 3 + k],
                            full[((y0 + y) * 160 + x0 + x) * 3 + k],
                            "{s:?} at {x},{y}"
                        );
                    }
                }
            }
        }
    }
}
