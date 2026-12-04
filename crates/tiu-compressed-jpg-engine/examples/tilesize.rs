//! Prüfwerkzeug (Entwicklung): SSIMULACRA2 je Kachel bei wählbarer
//! Kachelgröße – schlechteste Werte und Perzentile mehrerer Kandidaten.
//! Aufruf: … --example tilesize -- größe original kandidat …
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_metric::{tile_grid, tile_scores};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let size: usize = a[0].parse().unwrap();
    let load = |p: &str| {
        tiu_compressed_jpg_io::load(p.as_ref())
            .unwrap()
            .image
            .to_rgb()
    };
    let o = load(&a[1]);
    let tiles = tile_grid(o.width, o.height, size);
    for c in &a[2..] {
        let x = load(c);
        let s = tile_scores(&o, &x, &tiles);
        let mut idx: Vec<usize> = (0..s.len()).collect();
        idx.sort_by(|&i, &j| s[i].total_cmp(&s[j]));
        let mut v = s.clone();
        v.sort_by(f64::total_cmp);
        let p = |f: f64| v[((v.len() - 1) as f64 * f) as usize];
        let worst: Vec<String> = idx[..4]
            .iter()
            .map(|&i| format!("{:.1}@({},{})", s[i], tiles[i].0, tiles[i].1))
            .collect();
        println!(
            "{:<12} n {:>4} min {:.1} p1 {:.1} p5 {:.1} mean {:.1}  {}",
            c.rsplit('/')
                .next()
                .unwrap()
                .chars()
                .rev()
                .take(12)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>(),
            v.len(),
            v[0],
            p(0.01),
            p(0.05),
            v.iter().sum::<f64>() / v.len() as f64,
            worst.join(" ")
        );
    }
}
