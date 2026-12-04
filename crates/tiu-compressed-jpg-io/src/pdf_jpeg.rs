//! Umgehung eines Fehlers im JPEG-Decoder des PDF-Renderers: zune-jpeg 0.5.15
//! liest Baseline-JPEGs mit unterabgetasteter Farbe in getrennten Scans falsch
//! (grüne Streifen; so schreibt z. B. `jpeg-encoder`). Solche Bilder werden vor
//! dem Rendern verlustfrei in einen verschachtelten Scan umgepackt und der PDF
//! im Speicher als Nachtrag (inkrementelle Aktualisierung mit eigenem
//! Querverweis-Strom) angehängt; die Datei selbst bleibt unverändert. Nicht
//! erfasst: Bilder in verschlüsselten PDFs oder mit zusätzlichem Filter um das
//! JPEG.

use tiu_compressed_jpg_codec::coeff;

/// Lage eines JPEG im Puffer.
struct Found {
    /// Ende (hinter EOI).
    end: usize,
    /// Baseline mit unterabgetasteten Komponenten in getrennten Scans.
    affected: bool,
    /// APPn-Segmente (Bereiche), die erhalten bleiben.
    apps: Vec<(usize, usize)>,
}

/// Marker eines JPEG ab `start` ablaufen.
fn walk(d: &[u8], start: usize) -> Option<Found> {
    let mut i = start + 2;
    let (mut components, mut subsampled, mut baseline, mut separate) = (0u8, false, false, false);
    let mut apps = Vec::new();
    loop {
        if *d.get(i)? != 0xFF {
            return None;
        }
        let marker = *d.get(i + 1)?;
        match marker {
            0xFF => {
                i += 1;
                continue;
            }
            0xD9 => {
                return Some(Found {
                    end: i + 2,
                    affected: baseline && subsampled && separate,
                    apps,
                });
            }
            0x00 | 0x01 | 0xD0..=0xD8 => return None,
            _ => {}
        }
        let len = usize::from(u16::from_be_bytes([*d.get(i + 2)?, *d.get(i + 3)?]));
        let segment = d.get(i + 4..(i + 2).checked_add(len)?)?;
        match marker {
            0xE0..=0xEF => apps.push((i, i + 2 + len)),
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                baseline = matches!(marker, 0xC0 | 0xC1);
                components = *segment.get(5)?;
                let factors: Vec<u8> = (0..usize::from(components))
                    .map(|k| segment.get(7 + 3 * k).copied())
                    .collect::<Option<_>>()?;
                subsampled = factors.windows(2).any(|f| f[0] != f[1]);
            }
            0xDA => {
                separate |= *segment.first()? < components;
                // Entropiedaten bis zum nächsten echten Marker überspringen
                let mut j = i + 2 + len;
                while !(*d.get(j)? == 0xFF && !matches!(*d.get(j + 1)?, 0x00 | 0xD0..=0xD7)) {
                    j += 1;
                }
                i = j;
                continue;
            }
            _ => {}
        }
        i += 2 + len;
    }
}

/// Verlustfrei mit verschachteltem Scan neu packen; APP-Segmente bleiben.
fn repacked(jpeg: &[u8], apps: &[(usize, usize)], base: usize) -> Option<Vec<u8>> {
    let packed = coeff::encode_baseline(&coeff::decode(jpeg).ok()?).ok()?;
    let mut out = packed.get(..2)?.to_vec();
    for &(a, b) in apps {
        out.extend_from_slice(jpeg.get(a - base..b - base)?);
    }
    out.extend_from_slice(packed.get(2..)?);
    Some(out)
}

fn find(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).position(|w| w == what)
}

fn rfind(d: &[u8], what: &[u8]) -> Option<usize> {
    d.windows(what.len()).rposition(|w| w == what)
}

/// Führende Zahl (nach Leerraum) und der Rest dahinter.
fn number(d: &[u8]) -> Option<(usize, &[u8])> {
    let d = d.trim_ascii_start();
    let n = d.iter().take_while(|c| c.is_ascii_digit()).count();
    let value = std::str::from_utf8(d.get(..n)?).ok()?.parse().ok()?;
    Some((value, d.get(n..)?))
}

/// Objekt, dessen Datenstrom an `start` beginnt: Nummer, Generation und das
/// Wörterbuch mit der neuen Länge. Nur bei reinem JPEG-Strom.
fn stream_object(d: &[u8], start: usize, length: usize) -> Option<(usize, usize, Vec<u8>)> {
    let before = d.get(..start)?.trim_ascii_end().strip_suffix(b"stream")?;
    let obj = rfind(before, b"obj")?;
    let dict = before.get(obj + 3..)?.trim_ascii();
    if !dict.starts_with(b"<<")
        || find(dict, b"/DCTDecode").is_none()
        || find(dict, b"/FlateDecode").is_some()
        || find(dict, b"ASCII").is_some()
    {
        return None;
    }
    // „<Nummer> <Generation> obj“
    let head = before.get(..obj)?.trim_ascii_end();
    let last_word = |h: &[u8]| {
        let digits = h.iter().rev().take_while(|c| c.is_ascii_digit()).count();
        let (rest, word) = h.split_at(h.len() - digits);
        Some((number(word)?.0, rest.len()))
    };
    let (generation, cut) = last_word(head)?;
    let (id, _) = last_word(head.get(..cut)?.trim_ascii_end())?;

    // /Length ersetzen (Zahl oder Verweis „n g R“)
    let key = find(dict, b"/Length")? + b"/Length".len();
    let (_, mut tail) = number(dict.get(key..)?)?;
    if let Some((_, after)) = number(tail)
        && let Some(after) = after.trim_ascii_start().strip_prefix(b"R")
    {
        tail = after;
    }
    let mut new = dict.get(..key)?.to_vec();
    new.extend_from_slice(format!(" {length}").as_bytes());
    new.extend_from_slice(tail);
    Some((id, generation, new))
}

/// Ersetzte Objekte als Nachtrag mit Querverweis-Strom anhängen.
fn append(data: &mut Vec<u8>, objects: &[(usize, usize, Vec<u8>, Vec<u8>)]) -> Option<()> {
    let previous = number(data.get(rfind(data, b"startxref")? + b"startxref".len()..)?)?.0;
    let root_at = rfind(data, b"/Root")? + b"/Root".len();
    let (root, tail) = number(data.get(root_at..)?)?;
    let root_generation = number(tail)?.0;
    let size = number(data.get(rfind(data, b"/Size")? + b"/Size".len()..)?)?.0;
    let xref_id = objects.iter().map(|o| o.0 + 1).fold(size, usize::max);

    let mut index = String::new();
    let mut table = Vec::new();
    let mut entry = |table: &mut Vec<u8>, id: usize, offset: usize, generation: usize| {
        index.push_str(&format!("{id} 1 "));
        table.push(1u8);
        table.extend_from_slice(&u32::try_from(offset).ok()?.to_be_bytes());
        table.extend_from_slice(&u16::try_from(generation).ok()?.to_be_bytes());
        Some(())
    };
    data.push(b'\n');
    for (id, generation, dict, stream) in objects {
        entry(&mut table, *id, data.len(), *generation)?;
        data.extend_from_slice(format!("{id} {generation} obj\n").as_bytes());
        data.extend_from_slice(dict);
        data.extend_from_slice(b"\nstream\n");
        data.extend_from_slice(stream);
        data.extend_from_slice(b"\nendstream\nendobj\n");
    }
    let xref = data.len();
    entry(&mut table, xref_id, xref, 0)?;
    data.extend_from_slice(
        format!(
            "{xref_id} 0 obj\n<< /Type /XRef /Size {} /Root {root} {root_generation} R \
             /Prev {previous} /W [1 4 2] /Index [{index}] /Length {} >>\nstream\n",
            xref_id + 1,
            table.len()
        )
        .as_bytes(),
    );
    data.extend_from_slice(&table);
    data.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    Some(())
}

/// Alle betroffenen JPEGs neu packen und anhängen. Rückgabe: Anzahl der
/// Bilder, bei denen das nicht möglich war.
pub(crate) fn repair(data: &mut Vec<u8>) -> usize {
    let mut failed = 0;
    let mut objects = Vec::new();
    let mut p = 0;
    while let Some(k) = find(&data[p..], &[0xFF, 0xD8, 0xFF]) {
        let start = p + k;
        let Some(found) = walk(data, start) else {
            p = start + 2;
            continue;
        };
        if found.affected {
            let fixed = repacked(&data[start..found.end], &found.apps, start).and_then(|jpeg| {
                let (id, generation, dict) = stream_object(data, start, jpeg.len())?;
                Some((id, generation, dict, jpeg))
            });
            match fixed {
                Some(o) => objects.push(o),
                None => failed += 1,
            }
        }
        p = found.end;
    }
    if !objects.is_empty() && append(data, &objects).is_none() {
        failed += objects.len();
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4:2:0-JPEG mit je einem Scan pro Komponente (wie von `jpeg-encoder`).
    fn separate_scans() -> (Vec<u8>, usize, usize) {
        let (w, h) = (96usize, 64usize);
        let px: Vec<u8> = (0..w * h)
            .flat_map(|i| [200, 120, (i % w * 2) as u8])
            .collect();
        let mut out = Vec::new();
        let mut e = jpeg_encoder::Encoder::new(&mut out, 90);
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
        e.set_optimized_huffman_tables(true);
        e.encode(&px, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        (out, w, h)
    }

    /// Eingebettet und gerendert stimmen die Farben.
    #[test]
    fn separate_scan_jpeg_renders_correctly() {
        let (jpeg, w, h) = separate_scans();
        assert!(walk(&jpeg, 0).unwrap().affected, "test image has one scan");
        let pdf = crate::pdf::testing::jpeg_pdf(&jpeg, w as u32, h as u32);
        let mut copy = pdf.clone();
        assert_eq!(repair(&mut copy), 0);
        assert!(copy.len() > pdf.len(), "nothing appended");
        let mut page = None;
        crate::pdf::for_each_page(pdf, |p| {
            assert!(p.loaded.warnings.is_empty(), "{:?}", p.loaded.warnings);
            page = Some(p.loaded.image);
            Ok(())
        })
        .unwrap();
        let image = page.unwrap();
        assert_eq!((image.width, image.height), (w, h));
        let reference = crate::load_bytes(&jpeg).unwrap().image;
        let diff: u64 = image
            .data
            .iter()
            .zip(&reference.data)
            .map(|(a, b)| u64::from(a.abs_diff(*b)))
            .sum();
        assert!(diff / (image.data.len() as u64) < 4, "colors wrong");
    }

    #[test]
    fn indirect_length_is_replaced() {
        let d = b"7 0 obj\n<</Filter/DCTDecode/Length 9 0 R/Width 4>>\nstream\nXX";
        let (id, generation, dict) = stream_object(d, d.len() - 2, 55).unwrap();
        assert_eq!((id, generation), (7, 0));
        assert_eq!(dict, b"<</Filter/DCTDecode/Length 55/Width 4>>");
    }
}
