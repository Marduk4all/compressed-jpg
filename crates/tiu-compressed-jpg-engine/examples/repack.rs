//! Prüfwerkzeug (Entwicklung): JPEGs über die DCT-Koeffizienten verlustfrei
//! neu verpacken (Baseline und progressiv), Pixelgleichheit mit jpeg-decoder prüfen, Größen ausgeben.
//! Aufruf: [REPACK_OUT=ordner] … --example repack -- a.jpg [b.jpg …]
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
        let ci = match tiu_compressed_jpg_codec::coeff::decode(&data) {
            Ok(c) => c,
            Err(e) => {
                println!("{p}: {e}");
                continue;
            }
        };
        let base = tiu_compressed_jpg_codec::coeff::encode_baseline(&ci).unwrap();
        let prog = tiu_compressed_jpg_codec::coeff::encode_progressive(&ci).unwrap();
        let secs = t.elapsed().as_secs_f64();
        let px = pixels(&data);
        let same = px == pixels(&base) && px == pixels(&prog);
        ok &= same;
        if let Some(dir) = std::env::var_os("REPACK_OUT") {
            let name = std::path::Path::new(&p).file_stem().unwrap().to_owned();
            let mut f = std::path::PathBuf::from(dir).join(name);
            f.set_extension("prog.jpg");
            std::fs::write(f, &prog).unwrap();
        }
        println!(
            "{:<40} {:>9} -> {:>9} baseline {:>9} progressiv {:.2}s {}",
            std::path::Path::new(&p)
                .file_name()
                .unwrap()
                .to_string_lossy(),
            data.len(),
            base.len(),
            prog.len(),
            secs,
            if same { "pixelgleich" } else { "ABWEICHUNG" }
        );
    }
    if !ok {
        std::process::exit(1);
    }
}
