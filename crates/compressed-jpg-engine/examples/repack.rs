//! Prüfwerkzeug (Entwicklung): JPEGs über die DCT-Koeffizienten verlustfrei
//! neu verpacken, Pixelgleichheit mit jpeg-decoder prüfen, Größen ausgeben.
//! Aufruf: … --example repack -- a.jpg [b.jpg …]
#![allow(clippy::unwrap_used)]

fn pixels(d: &[u8]) -> Vec<u8> {
    jpeg_decoder::Decoder::new(std::io::Cursor::new(d))
        .decode()
        .unwrap()
}

fn main() {
    let mut ok = true;
    for p in std::env::args().skip(1) {
        let data = std::fs::read(&p).unwrap();
        let t = std::time::Instant::now();
        let ci = match compressed_jpg_codec::coeff::decode(&data) {
            Ok(c) => c,
            Err(e) => {
                println!("{p}: {e}");
                continue;
            }
        };
        let out = compressed_jpg_codec::coeff::encode_baseline(&ci).unwrap();
        let secs = t.elapsed().as_secs_f64();
        let same = pixels(&data) == pixels(&out);
        ok &= same;
        println!(
            "{:<40} {:>9} -> {:>9} Bytes (Bilddaten) {:.2}s {}",
            std::path::Path::new(&p)
                .file_name()
                .unwrap()
                .to_string_lossy(),
            data.len(),
            out.len(),
            secs,
            if same { "pixelgleich" } else { "ABWEICHUNG" }
        );
    }
    if !ok {
        std::process::exit(1);
    }
}
