//! Öffentliches Beispielbild für Website und README (fiktiv, kein Foto aus dem
//! privaten Korpus): eine erzeugte Landschaft – Himmel mit Wolken, Hügel,
//! Wiese mit Blumen, rote Scheune – mit Objektivunschärfe und Sensorrauschen,
//! gespeichert wie von einer Kamera (JPEG Qualität 95, 4:2:2). Deterministisch.
//!
//! Aufruf: cargo run --release -p tiu-compressed-jpg-engine --example sample_photo -- <ziel.jpg>
//!   … -- --crops <original.jpg> <ergebnis.jpg> <zielordner>
//!     schreibt 1:1-Ausschnitte (Original, Ergebnis, Unterschied ×8) als PNG.
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_codec::{EncodeParams, Sampling, encode, quality_to_scale};
use tiu_compressed_jpg_core::{Image8, TableSet};

const W: usize = 3000;
const H: usize = 2000;

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Wertrauschen mit weicher Interpolation, 0..1.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (s(fx), s(fy));
    let a = hash(xi, yi, seed);
    let b = hash(xi + 1, yi, seed);
    let c = hash(xi, yi + 1, seed);
    let d = hash(xi + 1, yi + 1, seed);
    (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy
}

/// Fraktales Rauschen (mehrere Oktaven), etwa 0..1.
fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut f, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..octaves {
        sum += amp * noise(x * f, y * f, seed + o);
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    sum / norm
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scene() -> Image8 {
    let mut px = vec![[0f32; 3]; W * H];
    let horizon = |x: f32| -> f32 {
        // ferne Hügelkette
        820.0 + 140.0 * fbm(x / 700.0, 0.5, 4, 11) - 70.0
    };
    let near = |x: f32| -> f32 {
        // nahe Wiesenkante
        1150.0 + 120.0 * fbm(x / 900.0, 3.5, 3, 21) - 40.0
    };
    // Scheune
    let (bx0, bx1, by_roof, by_wall, by_ground) = (1850.0f32, 2350.0f32, 900.0f32, 1060.0, 1330.0);
    for y in 0..H {
        for x in 0..W {
            let (xf, yf) = (x as f32, y as f32);
            let mut c;
            let hz = horizon(xf);
            let nr = near(xf);
            if yf < hz {
                // Himmel: Verlauf + Wolken
                let t = yf / hz;
                c = mix([52.0, 110.0, 196.0], [168.0, 200.0, 232.0], t.powf(1.4));
                let cl = fbm(xf / 520.0, yf / 260.0, 6, 3);
                let cloud = ((cl - 0.52) * 3.2).clamp(0.0, 1.0) * (1.0 - t * 0.6);
                let shade = 0.82 + 0.18 * fbm(xf / 140.0, yf / 90.0, 4, 5);
                c = mix(c, [246.0 * shade, 246.0 * shade, 250.0 * shade], cloud);
            } else if yf < nr {
                // ferne Hügel mit Dunst und Baumgruppen
                let d = ((yf - hz) / 300.0).clamp(0.0, 1.0);
                let tex = fbm(xf / 30.0, yf / 30.0, 5, 7);
                let trees = ((fbm(xf / 80.0, yf / 60.0, 4, 9) - 0.55) * 4.0).clamp(0.0, 1.0);
                c = mix([96.0, 128.0, 112.0], [70.0, 112.0, 52.0], d);
                c = mix(c, [38.0, 70.0, 40.0], trees * 0.8);
                c = mix(c, [c[0] * 1.15, c[1] * 1.15, c[2] * 1.1], tex - 0.3);
            } else {
                // Wiese: Halme (vertikal gestreckt), Licht, Blumen
                // feine senkrechte Halme; nach hinten weniger Kontrast
                let dy = (yf - nr).max(0.0);
                let depth = (dy / (H as f32 - nr)).clamp(0.0, 1.0);
                let blades = fbm(xf / 1.7, yf / 11.0, 4, 13);
                let clumps = fbm(xf / 24.0, yf / 40.0, 3, 19);
                let patch = fbm(xf / 400.0, yf / 200.0, 3, 17);
                let k = 0.35 + 0.65 * depth;
                c = mix([92.0, 132.0, 40.0], [150.0, 170.0, 60.0], patch);
                c = mix(
                    c,
                    [40.0, 72.0, 22.0],
                    (0.55 - blades) * 2.2 * k + (0.5 - clumps) * 0.8,
                );
                c = mix(c, [190.0, 196.0, 110.0], (blades - 0.68) * 3.0 * k);
                // Blumen: runde Tupfen, vorn größer
                let cell = 14.0;
                let (fu, fv) = ((xf / cell).floor() as i32, (yf / cell).floor() as i32);
                if hash(fu, fv, 31) > 0.988 {
                    let (cx, cy) = (xf - (fu as f32 + 0.5) * cell, yf - (fv as f32 + 0.5) * cell);
                    let r = 1.5 + 4.0 * depth;
                    if cx * cx + cy * cy < r * r {
                        let yellow = hash(fu, fv, 37) > 0.4;
                        c = if yellow {
                            [236.0, 200.0, 40.0]
                        } else {
                            [240.0, 240.0, 236.0]
                        };
                    }
                }
            }
            // Scheune: Dach, rote Wand mit weißen Kanten, dunkles Tor
            if xf >= bx0 && xf < bx1 && yf >= by_roof && yf < by_ground {
                let mid = (bx0 + bx1) / 2.0;
                let roof_line =
                    by_roof + (xf - mid).abs() / (bx1 - bx0) * 2.0 * (by_wall - by_roof);
                if yf >= roof_line && yf < by_wall {
                    let g = 60.0 + 25.0 * fbm(xf / 6.0, yf / 40.0, 3, 41);
                    c = [g, g * 0.95, g * 0.92];
                } else if yf >= by_wall {
                    let board = ((xf - bx0) / 22.0).fract();
                    let wood = 0.85 + 0.15 * fbm(xf / 3.0, yf / 60.0, 3, 43);
                    c = [182.0 * wood, 34.0 * wood, 38.0 * wood];
                    if board < 0.08 {
                        c = [120.0, 20.0, 24.0];
                    }
                    let door = (xf - mid).abs() < 80.0 && yf > 1170.0;
                    let trim = (xf - bx0) < 14.0
                        || (bx1 - xf) < 14.0
                        || (yf - by_wall) < 10.0
                        || (door && ((xf - mid).abs() > 70.0 || yf < 1180.0));
                    if door && !trim {
                        let k = 0.9 + 0.1 * fbm(xf / 5.0, yf / 50.0, 2, 47);
                        c = [52.0 * k, 34.0 * k, 28.0 * k];
                        // Kreuzstreben
                        let (u, v) = ((xf - (mid - 70.0)) / 140.0, (yf - 1180.0) / 150.0);
                        if (u - v).abs() < 0.05 || (u + v - 1.0).abs() < 0.05 {
                            c = [236.0, 232.0, 222.0];
                        }
                    }
                    if trim {
                        c = [238.0, 234.0, 226.0];
                    }
                    let win = |cx: f32| (xf - cx).abs() < 40.0 && (1090.0..1150.0).contains(&yf);
                    if win(bx0 + 90.0) || win(bx1 - 90.0) {
                        c = if (xf - bx0 - 90.0).abs() < 3.0
                            || (xf - bx1 + 90.0).abs() < 3.0
                            || (yf - 1120.0).abs() < 3.0
                        {
                            [238.0, 234.0, 226.0]
                        } else {
                            [30.0, 36.0, 44.0]
                        };
                    }
                }
            }
            px[y * W + x] = c;
        }
    }
    // Objektiv: leichte Unschärfe (3×3, gewichtet)
    let mut soft = px.clone();
    for y in 1..H - 1 {
        for x in 1..W - 1 {
            let mut acc = [0f32; 3];
            for (dy, dx, w) in [
                (0i32, 0i32, 4.0f32),
                (-1, 0, 2.0),
                (1, 0, 2.0),
                (0, -1, 2.0),
                (0, 1, 2.0),
                (-1, -1, 1.0),
                (-1, 1, 1.0),
                (1, -1, 1.0),
                (1, 1, 1.0),
            ] {
                let p = px[(y as i32 + dy) as usize * W + (x as i32 + dx) as usize];
                for k in 0..3 {
                    acc[k] += p[k] * w;
                }
            }
            soft[y * W + x] = acc.map(|v| v / 16.0);
        }
    }
    // Sensorrauschen (Helligkeit und etwas Farbe), dann 8 Bit
    let mut data = Vec::with_capacity(W * H * 3);
    let mut s = 2026u32;
    let mut rnd = || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (s >> 8) as f32 / 16_777_216.0 - 0.5
    };
    for p in soft {
        let l = (rnd() + rnd() + rnd()) * 5.0;
        for v in p {
            data.push((v + l + rnd() * 3.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    Image8::new(W, H, 3, data).unwrap()
}

fn load(p: &str) -> Image8 {
    tiu_compressed_jpg_io::load(std::path::Path::new(p))
        .unwrap()
        .image
}

fn save_png(img: &Image8, path: &std::path::Path) {
    let f = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(f, img.width as u32, img.height as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&img.data)
        .unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--crops") {
        let (a, b) = (load(&args[1]), load(&args[2]));
        let dir = std::path::PathBuf::from(&args[3]);
        std::fs::create_dir_all(&dir).unwrap();
        // Ausschnitte: Scheune mit Wiese, Wolkenrand
        for (name, (x, y)) in [("barn", (1880usize, 980usize)), ("sky", (1360, 100))] {
            let (w, h) = (440, 330);
            let ca = a.crop(x, y, w, h);
            let cb = b.crop(x, y, w, h);
            let diff: Vec<u8> = ca
                .data
                .iter()
                .zip(&cb.data)
                .map(|(&p, &q)| (128 + (q as i32 - p as i32) * 8).clamp(0, 255) as u8)
                .collect();
            save_png(&ca, &dir.join(format!("{name}-original.png")));
            save_png(&cb, &dir.join(format!("{name}-compressed.png")));
            save_png(
                &Image8::new(w, h, 3, diff).unwrap(),
                &dir.join(format!("{name}-difference.png")),
            );
        }
        println!("{}", dir.display());
        return;
    }
    let out = args
        .first()
        .cloned()
        .unwrap_or_else(|| "sample-photo.jpg".into());
    let p = EncodeParams {
        scale_milli: quality_to_scale(95.0),
        chroma_scale_milli: quality_to_scale(95.0),
        tables: TableSet::AnnexK,
        sampling: Sampling::S422,
        progressive: false,
    };
    std::fs::write(&out, encode(&scene(), &p).unwrap()).unwrap();
    println!("{out}");
}
