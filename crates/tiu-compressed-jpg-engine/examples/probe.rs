//! Kalibrierung (Entwicklerwerkzeug): bewertet Referenz-Ergebnisse gegen das
//! Original und tastet für jede Tabellenform die Skalierung ab.
//! Aufruf: cargo run --release -p tiu-compressed-jpg-engine --example probe -- corpus/private/X.JPG [corpus/private/X.ref.jpg]
#![allow(clippy::unwrap_used)]

use std::time::Instant;

use tiu_compressed_jpg_codec::{EncodeParams, Sampling, encode};
use tiu_compressed_jpg_core::TableSet;
use tiu_compressed_jpg_metric::{tile_grid, verdict};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let orig = tiu_compressed_jpg_io::load(args[0].as_ref()).unwrap();
    let img = &orig.image;
    let tiles = tile_grid(img.width, img.height, 256);
    println!(
        "{} {}x{} tiles {}",
        args[0],
        img.width,
        img.height,
        tiles.len()
    );
    let j = orig.jpeg.as_ref().unwrap();
    let sampling = Sampling::from_factors(j.sampling[0], j.sampling[1]).unwrap();
    if let Some(mini) = args.get(1) {
        let m = tiu_compressed_jpg_io::load(mini.as_ref()).unwrap();
        let t = Instant::now();
        let v = verdict(img, &m.image, &tiles);
        let mj = m.jpeg.as_ref().unwrap();
        let main = m.input_bytes - mj.trailing_bytes;
        println!(
            "reference: bytes {main} mean {:.2} p5 {:.2} min {:.2}  ({:.1}s)",
            v.mean,
            v.p5,
            v.min,
            t.elapsed().as_secs_f64()
        );
    }
    let sets: Vec<TableSet> = match args.get(2).map(|s| s.as_str()) {
        Some("fast") => vec![TableSet::Robidoux],
        _ => vec![
            TableSet::AnnexK,
            TableSet::Robidoux,
            TableSet::MsSsim,
            TableSet::PsnrHvs,
        ],
    };
    for set in sets {
        for scale in [130u32, 180, 250, 350, 450, 600] {
            let t = Instant::now();
            let p = EncodeParams {
                scale_milli: scale,
                chroma_scale_milli: scale,
                tables: set,
                sampling,
                progressive: false,
            };
            let bytes = encode(img, &p).unwrap();
            let te = t.elapsed().as_secs_f64();
            let dec = tiu_compressed_jpg_io::load_bytes(&bytes).unwrap();
            let v = verdict(img, &dec.image, &tiles);
            println!(
                "{set:?} s{scale}: bytes {} mean {:.2} p5 {:.2} min {:.2} (enc {te:.1}s total {:.1}s)",
                bytes.len(),
                v.mean,
                v.p5,
                v.min,
                t.elapsed().as_secs_f64()
            );
        }
    }
}
