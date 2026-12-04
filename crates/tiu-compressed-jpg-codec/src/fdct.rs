//! Vorwärts-DCT für Pixel-Eingaben (M4d): ungerundete DCT-Werte in Achteln
//! (`round(8 · F)`, wie jpeg-encoder sie intern vor dem Quantisieren hat),
//! damit die Trellis-Quantisierung auch hier die Information an halben
//! Stufen hat. Eine Kodierung mit lauter Einsen als Tabelle rundet sie weg.
//!
//! Aufbau wie jpeg-encoder: Bild am rechten/unteren Rand bis zur vollen MCU
//! durch Wiederholen der Randpixel auffüllen, Farbe danach durch Mittelung
//! unterabtasten (gerundet wie jpeg-encoder), Pegel −128, 8×8-DCT.
//! Gerechnet wird in `f64` mit festen Kosinus-Konstanten (nicht `cos()` der
//! Plattform) – bytegleich auf allen Systemen.

use rayon::prelude::*;
use tiu_compressed_jpg_core::Image8;

use crate::Sampling;
use crate::coeff::{CoefImage, Component};

/// `cos(k·π/16)` für k = 0…8.
const COS: [f64; 9] = [
    1.0,
    0.980_785_280_403_230_4,
    0.923_879_532_511_286_7,
    0.831_469_612_302_545_2,
    std::f64::consts::FRAC_1_SQRT_2,
    0.555_570_233_019_602_2,
    0.382_683_432_365_089_8,
    0.195_090_322_016_128_25,
    0.0,
];

/// Zickzack-Position → natürliche Position.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// `cos(t·π/16)` für beliebiges ganzzahliges t.
fn cos16(t: usize) -> f64 {
    match t % 32 {
        t @ 0..=8 => COS[t],
        t @ 9..=16 => -COS[16 - t],
        t @ 17..=24 => -COS[t - 16],
        t => COS[32 - t],
    }
}

/// Basis `M[u][x] = C(u)/2 · cos((2x+1)·u·π/16)` (orthonormal).
fn basis() -> [[f64; 8]; 8] {
    std::array::from_fn(|u| {
        let cu = if u == 0 { COS[4] } else { 1.0 };
        std::array::from_fn(|x| 0.5 * cu * cos16((2 * x + 1) * u))
    })
}

/// Ein 8×8-Block (Zeile für Zeile, schon um 128 verschoben) → Achtel der
/// DCT-Werte, Zickzack.
fn dct_block(px: &[f64; 64], m: &[[f64; 8]; 8]) -> [i16; 64] {
    // Zeilen, dann Spalten
    let mut t = [0f64; 64];
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for x in 0..8 {
                s += m[u][x] * px[y * 8 + x];
            }
            t[y * 8 + u] = s;
        }
    }
    let mut f = [0f64; 64];
    for v in 0..8 {
        for u in 0..8 {
            let mut s = 0.0;
            for y in 0..8 {
                s += m[v][y] * t[y * 8 + u];
            }
            f[v * 8 + u] = s;
        }
    }
    std::array::from_fn(|k| (8.0 * f[ZIGZAG[k]]).round() as i16)
}

/// Eine Ebene (`w`×`h`, Werte 0–255 als f64) in Blöcke zerlegen.
fn plane_blocks(p: &[f64], w: usize, bw: usize, bh: usize, m: &[[f64; 8]; 8]) -> Vec<[i16; 64]> {
    (0..bw * bh)
        .into_par_iter()
        .map(|i| {
            let (bx, by) = (i % bw, i / bw);
            let px: [f64; 64] =
                std::array::from_fn(|k| p[(by * 8 + k / 8) * w + bx * 8 + k % 8] - 128.0);
            dct_block(&px, m)
        })
        .collect()
}

/// DCT-Werte (Achtel) eines YCbCr- bzw. Graubildes mit der Abtastung
/// `sampling` (bei Graubildern ohne Bedeutung). Die Tabellen des Ergebnisses
/// sind leer: Es ist keine gültige JPEG-Kodierung, sondern die Eingabe für
/// [`crate::requant::quantize_ideal`].
pub fn forward(img: &Image8, sampling: Sampling) -> CoefImage {
    let m = basis();
    let gray = img.channels == 1;
    let (sx, sy) = if gray {
        (1, 1)
    } else {
        match sampling {
            Sampling::S444 => (1, 1),
            Sampling::S422 => (2, 1),
            Sampling::S420 => (2, 2),
            Sampling::S440 => (1, 2),
        }
    };
    let (mw, mh) = (8 * sx, 8 * sy);
    // auf volle MCUs aufgefüllte Größe der vollen Auflösung
    let (pw, ph) = (img.width.div_ceil(mw) * mw, img.height.div_ceil(mh) * mh);
    let ch = img.channels;
    let plane = |c: usize| -> Vec<f64> {
        let mut out = vec![0f64; pw * ph];
        out.par_chunks_mut(pw).enumerate().for_each(|(y, row)| {
            let sy = y.min(img.height - 1);
            for (x, d) in row.iter_mut().enumerate() {
                let sx = x.min(img.width - 1);
                *d = img.data[(sy * img.width + sx) * ch + c] as f64;
            }
        });
        out
    };
    let mut components = Vec::with_capacity(ch);
    for c in 0..ch {
        let full = plane(c);
        let (h, v) = if c == 0 { (sx, sy) } else { (1, 1) };
        let (fx, fy) = if c == 0 { (1, 1) } else { (sx, sy) };
        let (w, hgt) = (pw / fx, ph / fy);
        let p = if (fx, fy) == (1, 1) {
            full
        } else {
            // Mittel auf ganze Werte gerundet, Bias je Spalte wechselnd – wie
            // jpeg-encoder/libjpeg (jcsample.c). Exakte Mittel wären glatter,
            // kosten bei SSIMULACRA2 aber mehr, als sie an Bits sparen
            // (gemessen: −0,3 Punkte bei −3 % Größe, PLAN.md „Stand M4d“).
            let n = fx * fy;
            let (bias_even, bias_odd) = ((n - 1) / 2, n / 2);
            let mut sub = vec![0f64; w * hgt];
            sub.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                for (x, d) in row.iter_mut().enumerate() {
                    let mut s = 0usize;
                    for dy in 0..fy {
                        for dx in 0..fx {
                            s += full[(y * fy + dy) * pw + x * fx + dx] as usize;
                        }
                    }
                    let bias = if x & 1 == 0 { bias_even } else { bias_odd };
                    *d = ((s + bias) / n) as f64;
                }
            });
            sub
        };
        let (bw, bh) = (w / 8, hgt / 8);
        components.push(Component {
            id: c as u8 + 1,
            h: h as u8,
            v: v as u8,
            tq: u8::from(c > 0),
            blocks_w: bw,
            blocks_h: bh,
            blocks: plane_blocks(&p, w, bw, bh, &m),
        });
    }
    CoefImage {
        width: img.width,
        height: img.height,
        components,
        qtables: [None; 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_block_has_only_dc() {
        let img = Image8::new(8, 8, 1, vec![200; 64]).unwrap();
        let c = forward(&img, Sampling::S444);
        let b = c.components[0].blocks[0];
        // DC = 8 · (200 − 128) · 8 / 8 = 8 · 72 (orthonormal: 8 · Mittel)
        assert_eq!(b[0], 8 * 8 * 72);
        assert!(b[1..].iter().all(|&v| v == 0));
    }

    #[test]
    fn matches_jpeg_encoder_coefficients() {
        // gleiche Werte wie jpeg-encoder mit Tabelle 1 (bis auf Rundung)
        let (w, h) = (40, 24);
        let data: Vec<u8> = (0..w * h * 3)
            .map(|i| ((i * 37 + (i / 7) * 11) % 256) as u8)
            .collect();
        let img = Image8::new(w, h, 3, data).unwrap();
        let ycc = crate::chroma::to_ycbcr(&img, Sampling::S420, false);
        let ours = forward(&ycc, Sampling::S420);
        let p = crate::EncodeParams {
            scale_milli: 1,
            chroma_scale_milli: 1,
            tables: tiu_compressed_jpg_core::TableSet::AnnexK,
            sampling: Sampling::S420,
            progressive: false,
        };
        let theirs = crate::coeff::decode(&crate::encode_ycbcr(&ycc, &p).unwrap()).unwrap();
        for (a, b) in ours.components.iter().zip(&theirs.components) {
            assert_eq!(
                (a.h, a.v, a.blocks_w, a.blocks_h),
                (b.h, b.v, b.blocks_w, b.blocks_h)
            );
            for (bi, (x, y)) in a.blocks.iter().zip(&b.blocks).enumerate() {
                // Blöcke ganz im aufgefüllten Rand füllt jpeg-encoder anders
                let (fx, fy) = if a.id == 1 { (1, 1) } else { (2, 2) };
                if (bi % a.blocks_w) * 8 * fx >= w || (bi / a.blocks_w) * 8 * fy >= h {
                    continue;
                }
                for k in 0..64 {
                    // Achtel gerundet vs. ganze Werte (+ Mittelungs-Bias der Farbe)
                    let d = (x[k] as f64 / 8.0 - y[k] as f64).abs();
                    let tol = 1.0;
                    assert!(
                        d <= tol,
                        "comp {} block {bi}/{} k {k}: {} vs {}",
                        a.id,
                        a.blocks_w,
                        x[k],
                        y[k]
                    );
                }
            }
        }
    }
}
