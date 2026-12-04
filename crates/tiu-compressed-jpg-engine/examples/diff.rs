//! Pixelgenauer Vergleich (Entwicklerwerkzeug, kommt in M2 nach tiu-compressed-jpg-eval):
//! Kennzahlen der Abweichung vom Original für mehrere Kandidaten und je ein
//! verstärktes Differenzbild.
//!
//! Aufruf: … --example diff -- original.jpg out-prefix a.jpg [b.jpg …]
//! Schreibt `<out-prefix>-<n>.png`: |Kandidat − Original| (Maximum über R, G, B),
//! ×8 verstärkt, auf ¼ verkleinert (Maximum je 4×4-Block, damit nichts verschwindet).
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_core::Image8;

struct Stats {
    psnr_rgb: f64,
    psnr_y: f64,
    mean_abs: f64,
    p99: u8,
    p999: u8,
    max: u8,
    over: [f64; 3], // Anteil Pixel mit Abweichung > 2, > 5, > 10
}

fn stats(o: &Image8, c: &Image8) -> Stats {
    let n = o.width * o.height;
    let (mut se, mut se_y, mut sum) = (0f64, 0f64, 0f64);
    let mut hist = [0u64; 256];
    let mut over = [0u64; 3];
    for (p, q) in o
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .zip(c.data.as_chunks::<3>().0)
    {
        let mut m = 0u8;
        for k in 0..3 {
            let d = (p[k] as i32 - q[k] as i32).abs();
            se += (d * d) as f64;
            sum += d as f64;
            m = m.max(d as u8);
        }
        let y = |v: &[u8; 3]| 0.299 * v[0] as f64 + 0.587 * v[1] as f64 + 0.114 * v[2] as f64;
        let dy = y(p) - y(q);
        se_y += dy * dy;
        hist[m as usize] += 1;
        for (k, t) in [2u8, 5, 10].iter().enumerate() {
            if m > *t {
                over[k] += 1;
            }
        }
    }
    let pct = |f: f64| {
        let target = (n as f64 * f) as u64;
        let mut acc = 0;
        for (v, &h) in hist.iter().enumerate() {
            acc += h;
            if acc >= target {
                return v as u8;
            }
        }
        255
    };
    let psnr = |mse: f64| {
        if mse == 0.0 {
            f64::INFINITY
        } else {
            10.0 * (255.0f64 * 255.0 / mse).log10()
        }
    };
    Stats {
        psnr_rgb: psnr(se / (3 * n) as f64),
        psnr_y: psnr(se_y / n as f64),
        mean_abs: sum / (3 * n) as f64,
        p99: pct(0.99),
        p999: pct(0.999),
        max: (0..256).rev().find(|&v| hist[v] > 0).unwrap_or(0) as u8,
        over: over.map(|v| 100.0 * v as f64 / n as f64),
    }
}

fn diff_image(o: &Image8, c: &Image8, path: &str) {
    let s = 4;
    let (w, h) = (o.width / s, o.height / s);
    let mut out = vec![0u8; w * h];
    for y in 0..h * s {
        for x in 0..w * s {
            let i = (y * o.width + x) * 3;
            let m = (0..3)
                .map(|k| (o.data[i + k] as i32 - c.data[i + k] as i32).unsigned_abs())
                .max()
                .unwrap();
            let v = (m * 8).min(255) as u8;
            let d = &mut out[(y / s) * w + x / s];
            *d = (*d).max(v);
        }
    }
    let f = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(f, w as u32, h as u32);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&out).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let load = |p: &str| tiu_compressed_jpg_io::load(p.as_ref()).unwrap();
    let orig = load(&a[0]).image.to_rgb();
    println!(
        "{:<34} {:>9} {:>8} {:>7} {:>5} {:>6} {:>5} {:>7} {:>7} {:>7}",
        "Datei", "Bytes", "PSNR", "PSNR-Y", "Ø|d|", "99 %", "99,9%", "max", ">2", ">5 / >10"
    );
    for (k, p) in a[2..].iter().enumerate() {
        let l = load(p);
        let c = l.image.to_rgb();
        let s = stats(&orig, &c);
        let bytes = l.input_bytes - l.jpeg.as_ref().map_or(0, |j| j.trailing_bytes);
        let name = std::path::Path::new(p)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        println!(
            "{:<34} {:>9} {:>7.2} {:>7.2} {:>5.2} {:>6} {:>5} {:>7} {:>6.1}% {:>5.1}% / {:.2}%",
            name,
            bytes,
            s.psnr_rgb,
            s.psnr_y,
            s.mean_abs,
            s.p99,
            s.p999,
            s.max,
            s.over[0],
            s.over[1],
            s.over[2]
        );
        diff_image(&orig, &c, &format!("{}-{}.png", a[1], k + 1));
    }
}
