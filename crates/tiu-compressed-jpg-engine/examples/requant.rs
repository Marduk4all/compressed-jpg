//! Prüfwerkzeug (Entwicklung, M4c): Weg über Pixel und Neuquantisierung der
//! Koeffizienten bei gleicher Skalierung vergleichen – Größe, Maß, Koeffizienten.
//! Aufruf: … --example requant -- bild.jpg [skalierung‰ …]
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_codec::{
    EncodeParams, Sampling, chroma::to_ycbcr, coeff, encode_ycbcr, requant,
};
use tiu_compressed_jpg_core::TableSet;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let data = std::fs::read(&args[0]).unwrap();
    let img = tiu_compressed_jpg_io::load_bytes(&data).unwrap().image;
    let ci = coeff::decode(&data).unwrap();
    let c = &ci.components;
    let s = Sampling::from_factors((c[0].h, c[0].v), (c[1].h, c[1].v)).unwrap();
    let ycc = to_ycbcr(&img, s, true);
    let grid = tiu_compressed_jpg_metric::tile_grid(img.width, img.height, 256);
    let nz = |ci: &coeff::CoefImage| -> usize {
        ci.components
            .iter()
            .flat_map(|c| c.blocks.iter())
            .map(|b| b.iter().filter(|&&v| v != 0).count())
            .sum()
    };
    println!("Original: {} Koeffizienten ≠ 0", nz(&ci));
    for sc in args[1..].iter().map(|a| a.parse::<u32>().unwrap()) {
        let p = EncodeParams {
            scale_milli: sc,
            chroma_scale_milli: sc,
            tables: TableSet::MsSsim,
            sampling: s,
            progressive: false,
        };
        let a = coeff::encode_baseline(&coeff::decode(&encode_ycbcr(&ycc, &p).unwrap()).unwrap())
            .unwrap();
        let rq = requant::requantize(&ci, TableSet::MsSsim, sc, sc, 0.0, None).unwrap();
        let b = coeff::encode_baseline(&rq).unwrap();
        for (name, bytes) in [("Pixel", &a), ("Requant", &b)] {
            let dec = tiu_compressed_jpg_io::load_bytes(bytes).unwrap().image;
            let v = tiu_compressed_jpg_metric::Verdict::from_scores(
                &tiu_compressed_jpg_metric::tile_scores(&img, &dec, &grid),
            );
            let ci2 = coeff::decode(bytes).unwrap();
            println!(
                "{sc:>5}‰ {name:<8} {:>9} B  Mittel {:.2} p5 {:.2}  PSNR {:.2}  ≠0 {}",
                bytes.len(),
                v.mean,
                v.p5,
                tiu_compressed_jpg_metric::psnr_y(&img, &dec),
                nz(&ci2)
            );
        }
    }
}
