//! Fairer Vergleich (Entwicklerwerkzeug): kodiert das Original mit unseren
//! Tabellen so, dass die Datei (inkl. Metadaten) höchstens so groß ist wie die
//! Referenz (Ergebnis eines anderen Optimierers). Danach mit `--example diff` vergleichen.
//! Aufruf: … --example matched -- original.jpg referenz.jpg ausgabe.jpg
#![allow(clippy::unwrap_used)]

use tiu_compressed_jpg_codec::{EncodeParams, Sampling, encode};
use tiu_compressed_jpg_core::TableSet;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let o = tiu_compressed_jpg_io::load(a[0].as_ref()).unwrap();
    let r = std::fs::metadata(&a[1]).unwrap().len() as usize;
    let j = o.jpeg.as_ref().unwrap();
    let sampling = Sampling::from_factors(j.sampling[0], j.sampling[1]).unwrap();
    let build = |s: u32| {
        let p = EncodeParams {
            scale_milli: s,
            chroma_scale_milli: s,
            tables: TableSet::MsSsim,
            sampling,
            progressive: true,
        };
        tiu_compressed_jpg_io::with_metadata(&encode(&o.image, &p).unwrap(), &o.meta, false)
            .unwrap()
    };
    // kleinste Skalierung (beste Qualität), die noch ≤ Referenzgröße ist
    let (mut lo, mut hi) = (10u32, 5000u32); // hi passt sicher, lo meist nicht
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if build(mid).len() <= r {
            hi = mid
        } else {
            lo = mid
        }
    }
    let out = build(hi);
    println!(
        "Referenz {r} Bytes, unsere Fassung {} Bytes (Skalierung {hi} ‰)",
        out.len()
    );
    std::fs::write(&a[2], out).unwrap();
}
