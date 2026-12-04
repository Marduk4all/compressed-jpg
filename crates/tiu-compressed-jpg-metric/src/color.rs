//! Farbabweichung: CIEDE2000 (CIELAB, D65, sRGB) auf 8×8-Block-Mittelwerten –
//! das ist die Farbe, die man sieht; einzelne Pixel schwanken schon durch die
//! Chroma-Unterabtastung. Unter ΔE 1 kaum merklich, ab ≈ 2,3 merklich.

use tiu_compressed_jpg_core::Image8;

use crate::Rect;

/// Kennzahlen der Farbabweichung eines Bildes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorDiff {
    pub mean: f64,
    pub p99: f64,
    pub max: f64,
    /// Anteil Blöcke über ΔE 1 bzw. 2,3 (Prozent).
    pub over1: f64,
    pub over23: f64,
}

/// Farbabweichung zweier gleich großer Bilder (Grau oder RGB).
pub fn color_diff(orig: &Image8, cand: &Image8) -> ColorDiff {
    let mut d = block_de(orig, cand, (0, 0, orig.width, orig.height));
    if d.is_empty() {
        return ColorDiff {
            mean: 0.0,
            p99: 0.0,
            max: 0.0,
            over1: 0.0,
            over23: 0.0,
        };
    }
    let mean = d.iter().sum::<f64>() / d.len() as f64;
    d.sort_by(|x, y| x.total_cmp(y));
    let over = |t: f64| 100.0 * d.iter().filter(|&&v| v > t).count() as f64 / d.len() as f64;
    ColorDiff {
        mean,
        p99: d[(d.len() - 1) * 99 / 100],
        max: d[d.len() - 1],
        over1: over(1.0),
        over23: over(2.3),
    }
}

fn lin(c: f64) -> f64 {
    let c = c / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn lab(r: f64, g: f64, b: f64) -> [f64; 3] {
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| {
        if t > 216.0 / 24389.0 {
            t.cbrt()
        } else {
            (24389.0 / 27.0 * t + 16.0) / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIEDE2000.
pub fn de2000(p: [f64; 3], q: [f64; 3]) -> f64 {
    use std::f64::consts::PI;
    let (l1, a1, b1, l2, a2, b2) = (p[0], p[1], p[2], q[0], q[1], q[2]);
    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let cb = (c1 + c2) / 2.0;
    let g = 0.5 * (1.0 - (cb.powi(7) / (cb.powi(7) + 25f64.powi(7))).sqrt());
    let (a1p, a2p) = ((1.0 + g) * a1, (1.0 + g) * a2);
    let (c1p, c2p) = ((a1p * a1p + b1 * b1).sqrt(), (a2p * a2p + b2 * b2).sqrt());
    let h = |b: f64, a: f64| {
        let h = b.atan2(a).to_degrees();
        if h < 0.0 { h + 360.0 } else { h }
    };
    let (h1p, h2p) = (h(b1, a1p), h(b2, a2p));
    let dlp = l2 - l1;
    let dcp = c2p - c1p;
    let dhp = if c1p * c2p == 0.0 {
        0.0
    } else {
        let d = h2p - h1p;
        if d.abs() <= 180.0 {
            d
        } else if d > 180.0 {
            d - 360.0
        } else {
            d + 360.0
        }
    };
    let dhp2 = 2.0 * (c1p * c2p).sqrt() * (dhp.to_radians() / 2.0).sin();
    let lbp = (l1 + l2) / 2.0;
    let cbp = (c1p + c2p) / 2.0;
    let hbp = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        (h1p + h2p) / 2.0
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };
    let t = 1.0 - 0.17 * ((hbp - 30.0) * PI / 180.0).cos()
        + 0.24 * ((2.0 * hbp) * PI / 180.0).cos()
        + 0.32 * ((3.0 * hbp + 6.0) * PI / 180.0).cos()
        - 0.20 * ((4.0 * hbp - 63.0) * PI / 180.0).cos();
    let dth = 30.0 * (-((hbp - 275.0) / 25.0).powi(2)).exp();
    let rc = 2.0 * (cbp.powi(7) / (cbp.powi(7) + 25f64.powi(7))).sqrt();
    let sl = 1.0 + 0.015 * (lbp - 50.0).powi(2) / (20.0 + (lbp - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * cbp;
    let sh = 1.0 + 0.015 * cbp * t;
    let rt = -(2.0 * dth * PI / 180.0).sin() * rc;
    ((dlp / sl).powi(2) + (dcp / sc).powi(2) + (dhp2 / sh).powi(2) + rt * (dcp / sc) * (dhp2 / sh))
        .sqrt()
}

/// Lab-Werte der 8×8-Block-Mittel im Rechteck `r` (angefangene Blöcke am
/// Rand entfallen). Grau und RGB.
pub fn block_labs(img: &Image8, r: Rect) -> Vec<[f64; 3]> {
    let (x0, y0, w, h) = r;
    let c = img.channels;
    let (bw, bh) = (w / 8, h / 8);
    let mut v = Vec::with_capacity(bw * bh);
    for by in 0..bh {
        for bx in 0..bw {
            let mut s = [0f64; 3];
            for y in 0..8 {
                let row = (y0 + by * 8 + y) * img.width + x0 + bx * 8;
                for x in 0..8 {
                    let i = (row + x) * c;
                    if c == 1 {
                        let g = img.data[i] as f64;
                        s[0] += g;
                        s[1] += g;
                        s[2] += g;
                    } else {
                        for (k, sk) in s.iter_mut().enumerate() {
                            *sk += img.data[i + k] as f64;
                        }
                    }
                }
            }
            v.push(lab(s[0] / 64.0, s[1] / 64.0, s[2] / 64.0));
        }
    }
    v
}

/// ΔE 2000 je 8×8-Block im Rechteck `r` (gleiche Lage in beiden Bildern).
pub fn block_de(orig: &Image8, cand: &Image8, r: Rect) -> Vec<f64> {
    block_labs(orig, r)
        .iter()
        .zip(&block_labs(cand, r))
        .map(|(x, y)| de2000(*x, *y))
        .collect()
}

/// p-Quantil (0–1) einer Werteliste; 0 bei leerer Liste.
pub fn quantile(values: &mut [f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|x, y| x.total_cmp(y));
    values[((values.len() - 1) as f64 * p) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de2000_reference_pair() {
        // Sharma et al. (2005), Testpaar 1: ΔE00 = 2,0425
        let d = de2000([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485]);
        assert!((d - 2.0425).abs() < 1e-3, "{d}");
        assert_eq!(de2000([50.0, 10.0, 10.0], [50.0, 10.0, 10.0]), 0.0);
    }

    #[test]
    fn identical_images_have_no_color_diff() {
        let img = Image8::new(16, 16, 3, (0..16 * 16 * 3).map(|i| i as u8).collect()).unwrap();
        assert_eq!(color_diff(&img, &img).max, 0.0);
    }
}
