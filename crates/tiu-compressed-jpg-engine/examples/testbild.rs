//! Erzeugt ein synthetisches, öffentliches Testbild (keine Fotos aus dem
//! privaten Korpus) für den Plattformvergleich in der CI: `testbild.png` und
//! `testbild.jpg` (4:2:2, hohe Qualität wie eine Kamera – damit auch die
//! Rückgewinnung der Farbebenen geprüft wird). Deterministisch.
//!
//! Aufruf: cargo run --release -p tiu-compressed-jpg-engine --example testbild -- <Zielordner>
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_codec::{EncodeParams, Sampling, encode, quality_to_scale};
use tiu_compressed_jpg_core::{Image8, TableSet};

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let (w, h) = (1280usize, 960usize);
    let mut s = 12_345u32;
    let mut px = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (s >> 28) as i32; // 0..15, Sensorrauschen
            let (r, g, b) = if y < h * 2 / 5 {
                // Himmel: glatter Verlauf
                (90 + (x * 40 / w) as i32, 140 + (y * 60 / h) as i32, 220)
            } else if (x / 40 + y / 40) % 7 == 0 {
                // rote Schrift-/Grafikflächen mit harten Kanten
                (200, 30, 40)
            } else {
                // Wiese/Textur
                let t = ((x * 7 + y * 13) % 29) as i32;
                (40 + t + n, 110 + t / 2 + n, 30 + n)
            };
            px.extend_from_slice(&[
                r.clamp(0, 255) as u8,
                g.clamp(0, 255) as u8,
                b.clamp(0, 255) as u8,
            ]);
        }
    }
    let img = Image8::new(w, h, 3, px).unwrap();
    {
        let f = std::fs::File::create(dir.join("testbild.png")).unwrap();
        let mut enc = png::Encoder::new(f, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(&img.data)
            .unwrap();
    }
    let p = EncodeParams {
        scale_milli: quality_to_scale(97.0),
        chroma_scale_milli: quality_to_scale(97.0),
        tables: TableSet::AnnexK,
        sampling: Sampling::S422,
        progressive: false,
    };
    std::fs::write(dir.join("testbild.jpg"), encode(&img, &p).unwrap()).unwrap();
    println!("{}", dir.display());
}
