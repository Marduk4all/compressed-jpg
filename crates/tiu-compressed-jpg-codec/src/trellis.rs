//! Trellis-Quantisierung (M4): Die Wechselkoeffizienten eines Blocks werden
//! nicht stur gerundet, sondern so gewählt, dass Fehler + λ · Bits am
//! kleinsten ist. Typisch wird eine einzelne ±1 weit hinten im Block zu 0
//! (spart ein ganzes Symbol und verlängert den EOB) oder eine 2 zur 1, wenn
//! der Fehler dadurch nur wenig wächst.
//!
//! Verfahren wie mozjpeg `quantize_trellis`: dynamische Programmierung über
//! die Zickzack-Positionen; Zustand = letzte von null verschiedene Position.
//! Kandidaten je Position sind der gerundete Betrag und eins weniger (nie
//! mehr); null entsteht über längere Nullläufe. Kosten der Bits kommen aus
//! den Huffman-Codelängen, die eine gewöhnlich gerundete Kodierung desselben
//! Bildes hätte ([`RateModel`]). Der Fehler wird als `((x − l·q) · q̄ / q²)²`
//! gemessen (q̄ = quadratisches Mittel der Tabelle): unabhängig von der
//! Tabellenstärke, aber grob quantisierte hohe Frequenzen zählen weniger.
//! Der Gleichanteil bleibt unberührt.

use crate::coeff::{category, codes_of, optimal_table};
use crate::requant::round_like_encoder;

fn requant_round(a: i32, q: u16) -> i32 {
    round_like_encoder(a, q) as i32
}

/// Codelängen der AC-Symbole (Lauf << 4 | Größe) je Tabellenklasse.
#[derive(Debug, Clone)]
pub struct RateModel {
    /// Index 0 = Helligkeit, 1 = Farbe.
    len: [[f32; 256]; 2],
}

impl RateModel {
    /// Aus der Symbolstatistik gewöhnlich gerundeter Blöcke (Zickzack).
    /// `class(i)`: 0 für Helligkeits-, 1 für Farbblöcke. Jedes gültige Symbol
    /// zählt einmal mit, damit auch nie gesehene Symbole eine endliche
    /// (lange) Codelänge bekommen.
    pub fn from_blocks(blocks: impl Iterator<Item = (usize, [i16; 64])>) -> RateModel {
        let mut freq = [[0u32; 256]; 2];
        for (class, blk) in blocks {
            count_block(&mut freq, class, &blk);
        }
        RateModel::from_freq(freq)
    }

    /// Aus gezählten Symbolen ([`count_block`]); jedes gültige Symbol zählt
    /// zusätzlich einmal (siehe [`RateModel::from_blocks`]).
    pub fn from_freq(mut freq: [[u32; 256]; 2]) -> RateModel {
        for f in freq.iter_mut() {
            f[0x00] += 1;
            f[0xF0] += 1;
            for run in 0..16 {
                for size in 1..=10 {
                    f[(run << 4) | size] += 1;
                }
            }
        }
        let len = freq.map(|f| {
            let (counts, vals) = optimal_table(&f);
            let codes = codes_of(&counts, &vals);
            std::array::from_fn(|s| codes[s].0 as f32)
        });
        RateModel { len }
    }
}

/// AC-Symbole eines gerundeten Blocks (Zickzack) in `freq[class]` zählen.
pub fn count_block(freq: &mut [[u32; 256]; 2], class: usize, blk: &[i16; 64]) {
    let f = &mut freq[class.min(1)];
    let mut run = 0usize;
    for &c in &blk[1..64] {
        if c == 0 {
            run += 1;
            continue;
        }
        while run >= 16 {
            f[0xF0] += 1;
            run -= 16;
        }
        f[(run << 4) | category(c as i32) as usize] += 1;
        run = 0;
    }
    if run > 0 {
        f[0x00] += 1;
    }
}

/// Wählt die Stufen eines Blocks. `x`: Wunschwerte in Achteln der
/// DCT-Einheit (Zickzack, z. B. `8 · alt · q_alt`), `q`: Zieltabelle (Zickzack), `dc`: schon
/// gewählte Stufe des Gleichanteils, `class` wie bei [`RateModel`].
/// `lambda = 0` ergibt gewöhnliches Runden wie `requant`: bei JPEG-Werten
/// Gleichstand zur Null hin, bei DCT-Werten aus Pixeln (`ideal`) wie
/// jpeg-encoder.
pub fn quantize_block(
    x: &[i32; 64],
    q: &[u16; 64],
    dc: i16,
    rate: &RateModel,
    class: usize,
    lambda: f32,
    ideal: bool,
) -> [i16; 64] {
    let len = &rate.len[class.min(1)];
    let mut out = [0i16; 64];
    out[0] = dc;
    // Betrag, gerundete Stufe und Nullfehler je Position
    let mut a = [0i32; 64];
    let mut l0 = [0i32; 64];
    // zero[k] = Σ Nullfehler über 1..=k
    let mut zero = [0f32; 64];
    // Maßstab des Fehlers je Position: q² / q̄ (q̄ = quadratisches Mittel der
    // AC-Tabelle). Grob quantisierte, hohe Frequenzen dürfen so leichter
    // fallen als feine, tiefe – gemessen am Korpus besser als der Fehler in
    // Stufen (q, kein Gewinn) oder in Pixeln (konstant, viel schlechter).
    let qm = (q[1..].iter().map(|&v| (v as f32) * (v as f32)).sum::<f32>() / 63.0).sqrt();
    let norm: [f32; 64] = std::array::from_fn(|k| 8.0 * (q[k] as f32) * (q[k] as f32) / qm);
    for k in 1..64 {
        let qk = 8 * q[k] as i32;
        a[k] = x[k].abs();
        // gewöhnliche Stufe wie bei `requant` (dort begründet)
        l0[k] = if ideal {
            requant_round(a[k], q[k])
        } else {
            (2 * a[k] + qk - 1) / (2 * qk)
        };
        let e = a[k] as f32 / norm[k];
        zero[k] = zero[k - 1] + e * e;
    }
    if lambda <= 0.0 {
        for k in 1..64 {
            out[k] = (if x[k] < 0 { -l0[k] } else { l0[k] }) as i16;
        }
        return out;
    }
    let err = |k: usize, l: i32| {
        let e = (a[k] - l * 8 * q[k] as i32) as f32 / norm[k];
        e * e
    };
    // best[i]: kleinste Kosten für 1..=i mit Position i als letzter von null
    // verschiedener (i = 0: noch keine). from[i], level[i] zum Zurückverfolgen.
    let mut best = [f32::INFINITY; 64];
    let mut from = [0usize; 64];
    let mut level = [0i32; 64];
    best[0] = 0.0;
    // Positionen, die überhaupt von null verschieden sein können
    let mut live: [usize; 64] = [0; 64];
    let mut nlive = 1; // live[0] = 0 (Start)
    for i in 1..64 {
        if l0[i] == 0 {
            continue;
        }
        let lo = (l0[i] - 1).max(1);
        for l in lo..=l0[i] {
            let size = category(l) as usize;
            let e = err(i, l);
            for &j in &live[..nlive] {
                let run = i - j - 1;
                let bits =
                    (run / 16) as f32 * len[0xF0] + len[((run % 16) << 4) | size] + size as f32;
                let c = best[j] + (zero[i - 1] - zero[j]) + e + lambda * bits;
                if c < best[i] {
                    best[i] = c;
                    from[i] = j;
                    level[i] = l;
                }
            }
        }
        live[nlive] = i;
        nlive += 1;
    }
    // Ende wählen: nach der letzten Stufe folgen nur Nullen (EOB, außer bei 63)
    let (mut end, mut total) = (0usize, f32::INFINITY);
    for &e in &live[..nlive] {
        let eob = if e < 63 { lambda * len[0x00] } else { 0.0 };
        let c = best[e] + (zero[63] - zero[e]) + eob;
        if c < total {
            total = c;
            end = e;
        }
    }
    let mut i = end;
    while i > 0 {
        out[i] = (if x[i] < 0 { -level[i] } else { level[i] }) as i16;
        i = from[i];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> RateModel {
        let blocks: Vec<[i16; 64]> = (0..50)
            .map(|n| {
                let mut b = [0i16; 64];
                b[1] = (n % 5) as i16 - 2;
                b[2] = 1;
                b[5] = -1;
                b
            })
            .collect();
        RateModel::from_blocks(blocks.iter().map(|b| (0, *b)))
    }

    #[test]
    fn lambda_zero_is_plain_rounding() {
        let q = [10u16; 64];
        let x: [i32; 64] = std::array::from_fn(|k| (k as i32 * 7) - 200);
        let out = quantize_block(&x.map(|v| 8 * v), &q, 3, &model(), 0, 0.0, false);
        assert_eq!(out[0], 3);
        for k in 1..64 {
            let a = x[k].abs();
            let l = (2 * a + 9) / 20;
            assert_eq!(out[k], (x[k].signum() * l) as i16, "k {k}");
        }
    }

    #[test]
    fn never_larger_than_rounding_and_same_sign() {
        let q: [u16; 64] = std::array::from_fn(|k| 4 + k as u16);
        let x: [i32; 64] = std::array::from_fn(|k| ((k as i32 * 37) % 90) - 45);
        let r = quantize_block(&x.map(|v| 8 * v), &q, 0, &model(), 0, 0.0, false);
        let t = quantize_block(&x.map(|v| 8 * v), &q, 0, &model(), 0, 0.5, false);
        for k in 1..64 {
            assert!(t[k].abs() <= r[k].abs(), "k {k}");
            assert!(t[k] == 0 || t[k].signum() == r[k].signum());
        }
        // spart Symbole
        let nz = |b: &[i16; 64]| b[1..].iter().filter(|&&c| c != 0).count();
        assert!(nz(&t) < nz(&r));
    }

    #[test]
    fn lone_small_tail_coefficient_is_dropped() {
        let q = [16u16; 64];
        let mut x = [0i32; 64];
        x[1] = 160; // 10 Stufen, bleibt
        x[50] = 9; // knapp über ½ Stufe, kostet Lauf + Symbol
        let t = quantize_block(&x.map(|v| 8 * v), &q, 0, &model(), 0, 0.05, false);
        assert_eq!(t[1], 10);
        assert_eq!(t[50], 0);
        let r = quantize_block(&x.map(|v| 8 * v), &q, 0, &model(), 0, 0.0, false);
        assert_eq!(r[50], 1);
    }

    #[test]
    fn exact_values_stay_with_small_lambda() {
        let q = [8u16; 64];
        let x: [i32; 64] = std::array::from_fn(|k| {
            if k % 3 == 0 {
                8 * (k as i32 % 7 + 3)
            } else {
                0
            }
        });
        let t = quantize_block(&x.map(|v| 8 * v), &q, 0, &model(), 0, 0.001, false);
        for k in 1..64 {
            assert_eq!(t[k] as i32, x[k] / 8, "k {k}");
        }
    }
}
