//! Eingabebilder laden: JPEG (jpeg-decoder), PNG, TIFF, WebP, GIF und BMP
//! (selbst). Ergebnis ist immer ein 8-Bit-Bild in Originalmaßen; Transparenz
//! wird auf Weiß gelegt, 16 Bit auf 8 Bit reduziert.

use std::io::Cursor;
use std::path::Path;

use tiu_compressed_jpg_core::{Error, Image8, JpegInfo, Metadata};

use crate::{exif, jpeg_markers};

/// Größte erlaubte Kantenlänge (JPEG kann höchstens 65 535).
const MAX_SIDE: usize = 65_535;

/// Geladene Eingabe.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub image: Image8,
    pub meta: Metadata,
    /// Nur bei JPEG-Eingabe.
    pub jpeg: Option<JpegInfo>,
    /// Größe der Eingabedatei.
    pub input_bytes: u64,
    /// Hinweise für den Bericht (z. B. „Transparenz auf Weiß gelegt“).
    pub warnings: Vec<String>,
}

fn unsupported(msg: impl Into<String>) -> Error {
    Error::Unsupported(msg.into())
}

/// Lädt eine Datei; das Format wird am Inhalt erkannt, nicht an der Endung.
pub fn load(path: &Path) -> Result<Loaded, Error> {
    let data = std::fs::read(path)?;
    load_bytes(&data)
}

/// Wie [`load`], aus dem Speicher.
pub fn load_bytes(data: &[u8]) -> Result<Loaded, Error> {
    let mut l = match data {
        [0xFF, 0xD8, 0xFF, ..] => load_jpeg(data)?,
        [0x89, b'P', b'N', b'G', ..] => load_png(data)?,
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => load_tiff(data)?,
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => load_webp(data)?,
        [b'G', b'I', b'F', b'8', ..] => load_gif(data)?,
        [b'B', b'M', ..] => load_bmp(data)?,
        _ => return Err(unsupported("unknown file format")),
    };
    l.input_bytes = data.len() as u64;
    if l.image.width == 0 || l.image.height == 0 {
        return Err(unsupported("empty image"));
    }
    if l.image.width > MAX_SIDE || l.image.height > MAX_SIDE {
        return Err(unsupported("image larger than 65535 pixels (JPEG limit)"));
    }
    if l.meta.orientation.is_none()
        && let Some(e) = &l.meta.exif
    {
        l.meta.orientation = exif::orientation(e);
    }
    Ok(l)
}

fn loaded(image: Image8, meta: Metadata) -> Loaded {
    Loaded {
        image,
        meta,
        jpeg: None,
        input_bytes: 0,
        warnings: Vec::new(),
    }
}

fn load_jpeg(data: &[u8]) -> Result<Loaded, Error> {
    let parsed = jpeg_markers::parse(data).ok_or_else(|| unsupported("damaged JPEG header"))?;
    if parsed.components != 1 && parsed.components != 3 {
        return Err(unsupported("CMYK JPEG is not supported yet"));
    }
    let mut dec = jpeg_decoder::Decoder::new(Cursor::new(data));
    dec.set_max_decoding_buffer_size(usize::MAX);
    let pixels = dec
        .decode()
        .map_err(|e| unsupported(format!("JPEG: {e}")))?;
    let info = dec
        .info()
        .ok_or_else(|| unsupported("JPEG: no image info"))?;
    let channels = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => 1,
        jpeg_decoder::PixelFormat::RGB24 => 3,
        other => return Err(unsupported(format!("JPEG pixel format {other:?}"))),
    };
    let (w, h) = (info.width as usize, info.height as usize);
    let image = Image8::new(w, h, channels, pixels)
        .ok_or_else(|| unsupported("JPEG: unexpected decoder output"))?;

    // Übernehmen: alles außer MPF (angehängtes Vorschaubild entfällt) und
    // Adobe-APP14 (Farbtransformation passt nicht mehr zum neuen Kodierer).
    let mut meta = Metadata::default();
    for s in parsed.segments {
        let mpf = s.marker == 0xE2 && s.data.starts_with(b"MPF\0");
        let adobe = s.marker == 0xEE;
        if mpf || adobe {
            continue;
        }
        if jpeg_markers::is_exif(&s) && meta.orientation.is_none() {
            meta.orientation = exif::orientation(&s.data[6..]);
        }
        meta.segments.push(s);
    }
    let mut l = loaded(image, meta);
    if parsed.info.trailing_bytes > 0 {
        l.warnings.push(format!(
            "{} bytes after the main image (e.g. MPF preview) are not carried over",
            parsed.info.trailing_bytes
        ));
    }
    l.jpeg = Some(parsed.info);
    Ok(l)
}

/// RGBA/Grau+Alpha (8 Bit) auf Weiß legen.
fn flatten(px: &[u8], ch: usize) -> Vec<u8> {
    let color = ch - 1;
    let mut out = Vec::with_capacity(px.len() / ch * color);
    for p in px.chunks_exact(ch) {
        let a = p[color] as u32;
        for &c in &p[..color] {
            out.push(((c as u32 * a + 255 * (255 - a) + 127) / 255) as u8);
        }
    }
    out
}

/// Bild aus 8-Bit-Kanälen (1–4) bauen; Alpha wird auf Weiß gelegt.
fn from_channels(
    w: usize,
    h: usize,
    ch: usize,
    px: Vec<u8>,
    l: &mut Vec<String>,
) -> Result<Image8, Error> {
    let (channels, data) = match ch {
        1 | 3 => (ch, px),
        2 | 4 => {
            if px.chunks_exact(ch).any(|p| p[ch - 1] != 255) {
                l.push("transparency flattened onto white".into());
            }
            (ch - 1, flatten(&px, ch))
        }
        _ => return Err(unsupported("unsupported channel layout")),
    };
    Image8::new(w, h, channels, data).ok_or_else(|| unsupported("unexpected pixel data size"))
}

fn load_png(data: &[u8]) -> Result<Loaded, Error> {
    let mut dec = png::Decoder::new(Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec
        .read_info()
        .map_err(|e| unsupported(format!("PNG: {e}")))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| unsupported("PNG: image too large"))?;
    let mut buf = vec![0; size];
    let fi = reader
        .next_frame(&mut buf)
        .map_err(|e| unsupported(format!("PNG: {e}")))?;
    buf.truncate(fi.buffer_size());
    let ch = fi.color_type.samples();
    let (w, h) = (fi.width as usize, fi.height as usize);
    // Zeilen können gepolstert sein
    let line = w * ch;
    let px: Vec<u8> = if fi.line_size == line {
        buf
    } else {
        buf.chunks(fi.line_size)
            .flat_map(|r| r[..line].to_vec())
            .collect()
    };
    let mut warnings = Vec::new();
    let image = from_channels(w, h, ch, px, &mut warnings)?;
    let info = reader.info();
    let meta = Metadata {
        icc: info.icc_profile.as_ref().map(|c| c.to_vec()),
        exif: info.exif_metadata.as_ref().map(|c| c.to_vec()),
        ..Metadata::default()
    };
    let mut l = loaded(image, meta);
    l.warnings = warnings;
    Ok(l)
}

fn load_tiff(data: &[u8]) -> Result<Loaded, Error> {
    use tiff::ColorType as C;
    use tiff::decoder::{Decoder, DecodingResult};
    let err = |e: tiff::TiffError| unsupported(format!("TIFF: {e}"));
    let mut dec = Decoder::new(Cursor::new(data)).map_err(err)?;
    let (w, h) = dec.dimensions().map_err(err)?;
    let ct = dec.colortype().map_err(err)?;
    let ch = match ct {
        C::Gray(8 | 16) => 1,
        C::GrayA(8 | 16) => 2,
        C::RGB(8 | 16) => 3,
        C::RGBA(8 | 16) => 4,
        other => return Err(unsupported(format!("TIFF color type {other:?}"))),
    };
    let icc = dec
        .find_tag(tiff::tags::Tag::IccProfile)
        .ok()
        .flatten()
        .and_then(|v| v.into_u8_vec().ok());
    let px = match dec.read_image().map_err(err)? {
        DecodingResult::U8(v) => v,
        DecodingResult::U16(v) => v.iter().map(|&x| ((x as u32 + 128) / 257) as u8).collect(),
        _ => return Err(unsupported("TIFF sample format")),
    };
    let mut warnings = Vec::new();
    if dec.more_images() {
        warnings.push("multi-page TIFF: only the first page is used".into());
    }
    let image = from_channels(w as usize, h as usize, ch, px, &mut warnings)?;
    let mut l = loaded(
        image,
        Metadata {
            icc,
            ..Metadata::default()
        },
    );
    l.warnings = warnings;
    Ok(l)
}

fn load_webp(data: &[u8]) -> Result<Loaded, Error> {
    let err = |e: image_webp::DecodingError| unsupported(format!("WebP: {e}"));
    let mut dec = image_webp::WebPDecoder::new(Cursor::new(data)).map_err(err)?;
    let mut warnings = Vec::new();
    if dec.is_animated() {
        warnings.push("animated WebP: only the first frame is used".into());
    }
    let (w, h) = dec.dimensions();
    let ch = if dec.has_alpha() { 4 } else { 3 };
    let size = dec
        .output_buffer_size()
        .ok_or_else(|| unsupported("WebP: image too large"))?;
    let mut buf = vec![0; size];
    dec.read_image(&mut buf).map_err(err)?;
    let icc = dec.icc_profile().map_err(err)?;
    let exif = dec.exif_metadata().map_err(err)?;
    let image = from_channels(w as usize, h as usize, ch, buf, &mut warnings)?;
    let mut l = loaded(
        image,
        Metadata {
            icc,
            exif,
            ..Metadata::default()
        },
    );
    l.warnings = warnings;
    Ok(l)
}

fn load_gif(data: &[u8]) -> Result<Loaded, Error> {
    let err = |e: gif::DecodingError| unsupported(format!("GIF: {e}"));
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut dec = opts.read_info(Cursor::new(data)).map_err(err)?;
    let (w, h) = (dec.width() as usize, dec.height() as usize);
    // Erstes Bild auf eine weiße Fläche in Bildschirmgröße legen.
    let mut canvas = vec![255u8; w * h * 4];
    let frame = dec
        .read_next_frame()
        .map_err(err)?
        .ok_or_else(|| unsupported("GIF without frames"))?;
    let (fx, fy) = (frame.left as usize, frame.top as usize);
    let (fw, fh) = (frame.width as usize, frame.height as usize);
    for y in 0..fh {
        for x in 0..fw {
            let (cx, cy) = (fx + x, fy + y);
            if cx < w && cy < h {
                let s = (y * fw + x) * 4;
                let d = (cy * w + cx) * 4;
                if let (Some(src), true) = (frame.buffer.get(s..s + 4), d + 4 <= canvas.len()) {
                    canvas[d..d + 4].copy_from_slice(src);
                }
            }
        }
    }
    let mut warnings = Vec::new();
    if dec.read_next_frame().map_err(err)?.is_some() {
        warnings.push("animated GIF: only the first frame is used".into());
    }
    let image = from_channels(w, h, 4, canvas, &mut warnings)?;
    let mut l = loaded(image, Metadata::default());
    l.warnings = warnings;
    Ok(l)
}

/// BMP: unkomprimiert 24/32 Bit oder 8 Bit mit Palette (das deckt praktisch alle Fotos ab).
fn load_bmp(d: &[u8]) -> Result<Loaded, Error> {
    let bad = || unsupported("BMP: unsupported or damaged file");
    let u32_at =
        |i: usize| -> Option<u32> { Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?)) };
    let u16_at =
        |i: usize| -> Option<u16> { Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?)) };
    let offset = u32_at(10).ok_or_else(bad)? as usize;
    let header = u32_at(14).ok_or_else(bad)? as usize;
    let w = u32_at(18).ok_or_else(bad)? as i32;
    let h = u32_at(22).ok_or_else(bad)? as i32;
    let bpp = u16_at(28).ok_or_else(bad)?;
    let compression = u32_at(30).ok_or_else(bad)?;
    // 0 = BI_RGB, 3 = BITFIELDS (bei 32 Bit meist Standard-BGRA-Masken)
    if w <= 0 || h == 0 || !(compression == 0 || (compression == 3 && bpp == 32)) {
        return Err(bad());
    }
    let (w, top_down, h) = (w as usize, h < 0, h.unsigned_abs() as usize);
    let palette: Vec<[u8; 3]> = if bpp == 8 {
        let n = match u32_at(46).ok_or_else(bad)? {
            0 => 256,
            n => n as usize,
        };
        let p = 14 + header;
        (0..n.min(256))
            .map(|k| {
                let e = d.get(p + 4 * k..p + 4 * k + 3).ok_or_else(bad)?;
                Ok([e[2], e[1], e[0]])
            })
            .collect::<Result<_, Error>>()?
    } else {
        Vec::new()
    };
    let bytes_pp = match bpp {
        8 => 1,
        24 => 3,
        32 => 4,
        _ => return Err(bad()),
    };
    let stride = (w * bytes_pp).div_ceil(4) * 4;
    let mut out = Vec::with_capacity(w * h * 3);
    for row in 0..h {
        let src_row = if top_down { row } else { h - 1 - row };
        let r = d
            .get(offset + src_row * stride..offset + src_row * stride + w * bytes_pp)
            .ok_or_else(bad)?;
        for px in r.chunks_exact(bytes_pp) {
            match bytes_pp {
                1 => out.extend_from_slice(palette.get(px[0] as usize).ok_or_else(bad)?),
                _ => out.extend_from_slice(&[px[2], px[1], px[0]]),
            }
        }
    }
    let image = Image8::new(w, h, 3, out).ok_or_else(bad)?;
    Ok(loaded(image, Metadata::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatten_puts_transparency_on_white() {
        assert_eq!(
            flatten(&[0, 0, 0, 0, 10, 20, 30, 255], 4),
            vec![255, 255, 255, 10, 20, 30]
        );
        assert_eq!(flatten(&[0, 128], 2), vec![127]);
    }

    #[test]
    fn png_round_trip() {
        let (w, h) = (5u32, 3u32);
        let px: Vec<u8> = (0..w * h * 3).map(|i| (i * 7) as u8).collect();
        let mut buf = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut buf, w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            wr.write_image_data(&px).unwrap();
        }
        let l = load_bytes(&buf).unwrap();
        assert_eq!((l.image.width, l.image.height, l.image.channels), (5, 3, 3));
        assert_eq!(l.image.data, px);
        assert!(l.jpeg.is_none());
    }

    #[test]
    fn bmp_24_bit_bottom_up() {
        // 2×2, Zeilen auf 4 Bytes aufgefüllt (6 → 8)
        let mut d = vec![0u8; 54];
        d[0..2].copy_from_slice(b"BM");
        d[10..14].copy_from_slice(&54u32.to_le_bytes());
        d[14..18].copy_from_slice(&40u32.to_le_bytes());
        d[18..22].copy_from_slice(&2u32.to_le_bytes());
        d[22..26].copy_from_slice(&2u32.to_le_bytes());
        d[28..30].copy_from_slice(&24u16.to_le_bytes());
        // untere Zeile zuerst: blau, grün | obere Zeile: rot, weiß (BGR)
        d.extend([255, 0, 0, 0, 255, 0, 0, 0]);
        d.extend([0, 0, 255, 255, 255, 255, 0, 0]);
        let l = load_bytes(&d).unwrap();
        assert_eq!(
            l.image.data,
            vec![255, 0, 0, 255, 255, 255, 0, 0, 255, 0, 255, 0]
        );
    }

    #[test]
    fn unknown_format_is_reported() {
        assert!(matches!(load_bytes(b"hello"), Err(Error::Unsupported(_))));
    }
}
