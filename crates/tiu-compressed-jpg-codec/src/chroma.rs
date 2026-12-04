//! Farbebenen eines bereits unterabgetasteten JPEGs zurückgewinnen.
//!
//! Ein JPEG mit 4:2:0 oder 4:2:2 speichert Farbe in halber Auflösung. Beim
//! Dekodieren rechnet `jpeg-decoder` sie mit einem Dreiecksfilter hoch
//! (je Richtung 3/4 · nächster + 1/4 · übernächster Wert). Mittelt der
//! Kodierer das Ergebnis wieder herunter, kommt nicht die alte Farbe heraus,
//! sondern eine weichgezeichnete: je Richtung [1/8, 3/4, 1/8] · Original.
//! Bei jedem Neukodieren verliert die Farbe so Schärfe – unabhängig von der
//! Quantisierung (gemessen: ΔE-Abweichung schon bei Qualität 98).
//!
//! Hier wird dieser Weichzeichner exakt umgekehrt (tridiagonales
//! Gleichungssystem je Zeile und Spalte), und jeder Unterabtast-Block bekommt
//! die zurückgewonnene Farbe als konstanten Wert. Der Kodierer mittelt dann
//! genau diese Werte – die Farbebenen des Originals bleiben erhalten.

use rayon::prelude::*;
use tiu_compressed_jpg_core::Image8;

use crate::Sampling;

fn cb(r: f32, g: f32, b: f32) -> f32 {
    -0.168_736 * r - 0.331_264 * g + 0.5 * b + 128.0
}

fn cr(r: f32, g: f32, b: f32) -> f32 {
    0.5 * r - 0.418_688 * g - 0.081_312 * b + 128.0
}

/// Löst [7/8 1/8; 1/8 3/4 1/8; …; 1/8 7/8] · x = d (Rand: Wert wird
/// wiederholt, wie im Hochrechnen des Decoders). Thomas-Algorithmus.
fn deconvolve(d: &mut [f32]) {
    let n = d.len();
    if n < 2 {
        return;
    }
    let a = 0.125f32;
    let diag = |i: usize| if i == 0 || i == n - 1 { 0.875f32 } else { 0.75 };
    let mut c = vec![0f32; n];
    let mut beta = diag(0);
    c[0] = a / beta;
    d[0] /= beta;
    for i in 1..n {
        beta = diag(i) - a * c[i - 1];
        if i < n - 1 {
            c[i] = a / beta;
        }
        d[i] = (d[i] - a * d[i - 1]) / beta;
    }
    for i in (0..n - 1).rev() {
        d[i] -= c[i] * d[i + 1];
    }
}

/// Wandelt RGB in YCbCr für den Kodierer. Ist `restore` gesetzt und die
/// Abtastung nicht 4:4:4, werden die Farbebenen wie oben beschrieben
/// zurückgewonnen; sonst normale Umrechnung.
pub fn to_ycbcr(img: &Image8, sampling: Sampling, restore: bool) -> Image8 {
    let (w, h) = (img.width, img.height);
    let mut out = vec![0u8; w * h * 3];
    out.par_chunks_mut((w * 3).max(1))
        .zip(img.data.par_chunks((w * 3).max(1)))
        .for_each(|(o, i)| {
            for (d, p) in o
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .zip(i.as_chunks::<3>().0)
            {
                let (y, cb, cr) = jpeg_encoder::rgb_to_ycbcr(p[0], p[1], p[2]);
                *d = [y, cb, cr];
            }
        });
    let (sx, sy) = match sampling {
        Sampling::S444 => (1, 1),
        Sampling::S422 => (2, 1),
        Sampling::S420 => (2, 2),
        Sampling::S440 => (1, 2),
    };
    if restore && (sx, sy) != (1, 1) {
        let (cw, ch) = (w.div_ceil(sx), h.div_ceil(sy));
        for plane in 0..2 {
            // Blockmittel der Farbe (Gleitkomma, ohne Rundung auf 8 Bit), je
            // Zeile des Unterabtast-Rasters parallel. Die Summen laufen in
            // derselben Reihenfolge wie seriell – bytegleiches Ergebnis.
            let mut sub = vec![0f32; cw * ch];
            sub.par_chunks_mut(cw).enumerate().for_each(|(by, row)| {
                let mut cnt = vec![0f32; cw];
                for y in by * sy..((by + 1) * sy).min(h) {
                    for x in 0..w {
                        let i = (y * w + x) * 3;
                        let (r, g, b) = (
                            img.data[i] as f32,
                            img.data[i + 1] as f32,
                            img.data[i + 2] as f32,
                        );
                        let v = if plane == 0 { cb(r, g, b) } else { cr(r, g, b) };
                        row[x / sx] += v;
                        cnt[x / sx] += 1.0;
                    }
                }
                for (s, c) in row.iter_mut().zip(&cnt) {
                    *s /= c;
                }
            });
            if sx == 2 {
                for row in sub.chunks_exact_mut(cw) {
                    deconvolve(row);
                }
            }
            if sy == 2 {
                let mut col = vec![0f32; ch];
                for x in 0..cw {
                    for y in 0..ch {
                        col[y] = sub[y * cw + x];
                    }
                    deconvolve(&mut col);
                    for y in 0..ch {
                        sub[y * cw + x] = col[y];
                    }
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let v = sub[(y / sy) * cw + x / sx].round().clamp(0.0, 255.0) as u8;
                    out[(y * w + x) * 3 + 1 + plane] = v;
                }
            }
        }
    }
    Image8 {
        width: w,
        height: h,
        channels: 3,
        data: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hochrechnen wie jpeg-decoder (H2V1) und danach mitteln: die
    /// Umkehrung muss die ursprünglichen Werte liefern.
    #[test]
    fn deconvolve_inverts_triangle_upsampling_plus_average() {
        let orig = [10f32, 200.0, 50.0, 120.0, 90.0, 30.0, 240.0];
        let n = orig.len();
        let mut up = vec![0f32; 2 * n];
        up[0] = orig[0];
        up[1] = (3.0 * orig[0] + orig[1]) / 4.0;
        for i in 1..n - 1 {
            up[2 * i] = (3.0 * orig[i] + orig[i - 1]) / 4.0;
            up[2 * i + 1] = (3.0 * orig[i] + orig[i + 1]) / 4.0;
        }
        up[2 * n - 2] = (3.0 * orig[n - 1] + orig[n - 2]) / 4.0;
        up[2 * n - 1] = orig[n - 1];
        let mut avg: Vec<f32> = up.chunks(2).map(|p| (p[0] + p[1]) / 2.0).collect();
        deconvolve(&mut avg);
        for (a, b) in avg.iter().zip(orig) {
            assert!((a - b).abs() < 1e-3, "{a} vs {b}");
        }
    }

    #[test]
    fn plain_conversion_without_restore() {
        let img = Image8::new(2, 1, 3, vec![255, 0, 0, 0, 0, 255]).unwrap();
        let y = to_ycbcr(&img, Sampling::S420, false);
        assert_eq!(&y.data[..3], &{
            let (a, b, c) = jpeg_encoder::rgb_to_ycbcr(255, 0, 0);
            [a, b, c]
        });
    }
}
