//! Farbabweichung (Entwicklerwerkzeug): CIEDE2000 auf 8×8-Block-Mittelwerten
//! zwischen Original und Kandidaten (siehe `tiu_compressed_jpg_metric::color`).
//! Aufruf: … --example color -- original.jpg a.jpg [b.jpg …]
#![allow(clippy::unwrap_used)]

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let load = |p: &str| tiu_compressed_jpg_io::load(p.as_ref()).unwrap().image;
    let o = load(&a[0]);
    for p in &a[1..] {
        let c = tiu_compressed_jpg_metric::color_diff(&o, &load(p));
        let name = std::path::Path::new(p)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        println!(
            "{:<26} ΔE Ø {:.2}  99 % {:.2}  max {:.2}  >1: {:.2} %  >2,3: {:.3} %",
            name.chars().take(26).collect::<String>(),
            c.mean,
            c.p99,
            c.max,
            c.over1,
            c.over23
        );
    }
}
