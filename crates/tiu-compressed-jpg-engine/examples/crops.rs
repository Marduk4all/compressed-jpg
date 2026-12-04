//! Sichtvergleich (Entwicklerwerkzeug, kommt in M2 nach tiu-compressed-jpg-eval):
//! schlechteste Kachel von Kandidat A und B, je Original | A | B in 2×.
//! Aufruf: … --example crops -- original.jpg a.jpg b.jpg out.png
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_core::Image8;
use tiu_compressed_jpg_metric::{tile_grid, tile_score};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let load = |p: &str| {
        tiu_compressed_jpg_io::load(p.as_ref())
            .unwrap()
            .image
            .to_rgb()
    };
    let (o, x, y) = (load(&a[0]), load(&a[1]), load(&a[2]));
    let tiles = tile_grid(o.width, o.height, 256);
    let worst = |c: &Image8| {
        tiles
            .iter()
            .map(|&r| (tile_score(&o, c, r), r))
            .min_by(|p, q| p.0.total_cmp(&q.0))
            .unwrap()
    };
    let (sx, rx) = worst(&x);
    let (sy, ry) = worst(&y);
    println!(
        "worst A {sx:.1} at {rx:?} (B there {:.1}); worst B {sy:.1} at {ry:?} (A there {:.1})",
        tile_score(&o, &y, rx),
        tile_score(&o, &x, ry)
    );
    let side = 256usize;
    let z = 2usize;
    let (w, h) = (3 * side * z + 2 * 8, 2 * side * z + 8);
    let mut out = vec![255u8; w * h * 3];
    for (row, r) in [rx, ry].iter().enumerate() {
        for (col, img) in [&o, &x, &y].iter().enumerate() {
            let c = img.crop(r.0, r.1, side, side);
            for yy in 0..c.height * z {
                for xx in 0..c.width * z {
                    let s = ((yy / z) * c.width + xx / z) * 3;
                    let d = ((row * (side * z + 8) + yy) * w + col * (side * z + 8) + xx) * 3;
                    out[d..d + 3].copy_from_slice(&c.data[s..s + 3]);
                }
            }
        }
    }
    let f = std::fs::File::create(&a[3]).unwrap();
    let mut enc = png::Encoder::new(f, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&out).unwrap();
}
