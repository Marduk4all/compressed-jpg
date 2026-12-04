//! Sichtvergleich (Entwicklerwerkzeug): dieselbe Stelle mehrerer Bilder
//! nebeneinander, ohne Glättung vergrößert (nächster Nachbar).
//! Aufruf: … --example zoom -- x y breite höhe faktor ausgabe.png bild …
#![allow(clippy::unwrap_used)]

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let (x0, y0, w, h, f) = (n(0), n(1), n(2), n(3), n(4));
    let imgs: Vec<_> = a[6..]
        .iter()
        .map(|p| {
            tiu_compressed_jpg_io::load(p.as_ref())
                .unwrap()
                .image
                .to_rgb()
        })
        .collect();
    let gap = 8;
    let (cw, ch) = (w * f, h * f);
    let tw = imgs.len() * cw + (imgs.len() - 1) * gap;
    let mut out = vec![255u8; tw * ch * 3];
    for (k, img) in imgs.iter().enumerate() {
        for y in 0..ch {
            for x in 0..cw {
                let (sx, sy) = (x0 + x / f, y0 + y / f);
                let s = (sy * img.width + sx) * 3;
                let d = (y * tw + k * (cw + gap) + x) * 3;
                out[d..d + 3].copy_from_slice(&img.data[s..s + 3]);
            }
        }
    }
    let file = std::fs::File::create(&a[5]).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), tw as u32, ch as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&out).unwrap();
}
