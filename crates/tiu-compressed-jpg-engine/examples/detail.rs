//! Prüfwerkzeug (Entwicklung): Wie viel Feinstruktur bleibt je Kachel erhalten?
//! Verhältnis `texture(Kandidat) / texture(Original)` je 256er-Kachel (nur
//! Kacheln mit Struktur). < 1 = geglättet.
//! Aufruf: … --example detail -- original kandidat [kandidat …]
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_metric::{texture, tile_grid};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let load = |p: &str| {
        tiu_compressed_jpg_io::load(p.as_ref())
            .unwrap()
            .image
            .to_rgb()
    };
    let o = load(&a[0]);
    let tiles = tile_grid(o.width, o.height, 256);
    let to: Vec<f64> = tiles.iter().map(|&r| texture(&o, r)).collect();
    for c in &a[1..] {
        let x = load(c);
        let mut q: Vec<f64> = tiles
            .iter()
            .zip(&to)
            .filter(|(_, t)| **t > 1.0)
            .map(|(&r, t)| texture(&x, r) / t)
            .collect();
        q.sort_by(f64::total_cmp);
        if q.is_empty() {
            println!("{c}: keine strukturierten Kacheln");
            continue;
        }
        let p = |f: f64| q[((q.len() - 1) as f64 * f) as usize];
        println!(
            "{:<40} n {:>3}  min {:.3}  p5 {:.3}  p50 {:.3}",
            c.rsplit('/')
                .next()
                .unwrap()
                .chars()
                .take(40)
                .collect::<String>(),
            q.len(),
            q[0],
            p(0.05),
            p(0.5)
        );
    }
}
