//! JPEG-Marker lesen (ohne die Bilddaten zu dekodieren): Abtastfaktoren,
//! Quantisierungstabellen, APP-Segmente und Ende des Hauptbilds.
//! Selbst geschrieben, weil wir die Segmente bytegenau übernehmen und die
//! Tabellen für die Qualitätsschätzung brauchen.

use tiu_compressed_jpg_core::{AppSegment, JpegInfo};

/// Position im Zickzack → Index in natürlicher Reihenfolge (ITU-T T.81, Abb. A.6).
pub const ZIGZAG_TO_NATURAL: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Ergebnis des Markerdurchlaufs.
#[derive(Debug, Clone)]
pub struct Parsed {
    pub info: JpegInfo,
    /// Alle APPn- und COM-Segmente vor dem ersten Scan, in Originalreihenfolge.
    pub segments: Vec<AppSegment>,
    /// Anzahl Komponenten laut SOF.
    pub components: usize,
}

fn be16(d: &[u8], i: usize) -> Option<usize> {
    Some(((*d.get(i)? as usize) << 8) | *d.get(i + 1)? as usize)
}

/// Durchläuft die Marker eines JPEG. `None` bei kaputtem Aufbau.
pub fn parse(d: &[u8]) -> Option<Parsed> {
    if d.get(0..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut i = 2;
    let mut segments = Vec::new();
    let mut qtables: Vec<Option<[u16; 64]>> = vec![None; 4];
    let mut sampling = Vec::new();
    let mut component_tables = Vec::new();
    let mut progressive = false;
    let mut seen_sof = false;
    loop {
        // Füllbytes 0xFF überspringen
        while *d.get(i)? == 0xFF && *d.get(i + 1)? == 0xFF {
            i += 1;
        }
        if *d.get(i)? != 0xFF {
            return None;
        }
        let m = *d.get(i + 1)?;
        match m {
            0xD8 | 0x01 | 0xD0..=0xD7 => {
                i += 2;
                continue;
            }
            0xD9 => {
                // Ende ohne Scan
                return None;
            }
            _ => {}
        }
        let len = be16(d, i + 2)?;
        if len < 2 {
            return None;
        }
        let seg = d.get(i + 4..i + 2 + len)?;
        match m {
            0xE0..=0xEF | 0xFE => segments.push(AppSegment {
                marker: m,
                data: seg.to_vec(),
            }),
            0xDB => {
                let mut j = 0;
                while j < seg.len() {
                    let pq = seg[j] >> 4;
                    let id = (seg[j] & 15) as usize;
                    let n = if pq == 0 { 64 } else { 128 };
                    let vals = seg.get(j + 1..j + 1 + n)?;
                    let mut t = [0u16; 64];
                    for (k, &nat) in ZIGZAG_TO_NATURAL.iter().enumerate() {
                        t[nat] = if pq == 0 {
                            vals[k] as u16
                        } else {
                            ((vals[2 * k] as u16) << 8) | vals[2 * k + 1] as u16
                        };
                    }
                    if id < 4 {
                        qtables[id] = Some(t);
                    }
                    j += 1 + n;
                }
            }
            0xC0..=0xCF if !matches!(m, 0xC4 | 0xC8 | 0xCC) => {
                seen_sof = true;
                progressive = matches!(m, 0xC2 | 0xC6 | 0xCA | 0xCE);
                let n = *seg.get(5)? as usize;
                for k in 0..n {
                    let hv = *seg.get(7 + 3 * k)?;
                    sampling.push((hv >> 4, hv & 15));
                    component_tables.push(*seg.get(8 + 3 * k)?);
                }
            }
            0xDA => {
                if !seen_sof {
                    return None;
                }
                let end = main_image_end(d, i + 2 + len);
                let components = sampling.len();
                return Some(Parsed {
                    info: JpegInfo {
                        sampling,
                        qtables,
                        component_tables,
                        progressive,
                        trailing_bytes: (d.len() - end) as u64,
                    },
                    segments,
                    components,
                });
            }
            _ => {}
        }
        i += 2 + len;
    }
}

/// Position direkt hinter dem EOI des Hauptbilds (auch über mehrere Scans
/// progressiver Bilder hinweg). Ohne EOI: Dateiende.
fn main_image_end(d: &[u8], mut i: usize) -> usize {
    while i + 1 < d.len() {
        if d[i] != 0xFF {
            i += 1;
            continue;
        }
        match d[i + 1] {
            0x00 | 0xFF | 0xD0..=0xD7 => i += 1,
            0xD9 => return i + 2,
            _ => {
                // weiteres Segment (DHT, SOS … bei progressiven Bildern): überspringen
                match be16(d, i + 2) {
                    Some(len) if len >= 2 => i += 2 + len,
                    _ => return d.len(),
                }
            }
        }
    }
    d.len()
}

/// Ist das Segment ein ICC-Profil-Teil (APP2 „ICC_PROFILE“)?
pub fn is_icc(s: &AppSegment) -> bool {
    s.marker == 0xE2 && s.data.starts_with(b"ICC_PROFILE\0")
}

/// Ist das Segment EXIF (APP1 „Exif\0\0“)?
pub fn is_exif(s: &AppSegment) -> bool {
    s.marker == 0xE1 && s.data.starts_with(b"Exif\0\0")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(m: u8, data: &[u8]) -> Vec<u8> {
        let mut v = vec![0xFF, m];
        v.extend_from_slice(&((data.len() + 2) as u16).to_be_bytes());
        v.extend_from_slice(data);
        v
    }

    #[test]
    fn parses_tables_sampling_segments_and_trailer() {
        let mut d = vec![0xFF, 0xD8];
        d.extend(seg(0xE1, b"Exif\0\0abc"));
        d.extend(seg(0xE2, b"MPF\0xyz"));
        let mut dqt = vec![0x00];
        dqt.extend((1..=64u8).collect::<Vec<_>>()); // Zickzack 1..64
        d.extend(seg(0xDB, &dqt));
        // SOF0: 8 Bit, 16×16, 3 Komponenten 2x1, 1x1, 1x1
        d.extend(seg(
            0xC0,
            &[8, 0, 16, 0, 16, 3, 1, 0x21, 0, 2, 0x11, 1, 3, 0x11, 1],
        ));
        d.extend(seg(0xDA, &[1, 1, 0, 0, 63, 0]));
        d.extend([0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0xFF, 0xD9]);
        d.extend([0xFF, 0xD8, 0xFF, 0xD9, 0, 0]); // angehängtes Bild + Füllbytes
        let p = parse(&d).unwrap();
        assert_eq!(p.components, 3);
        assert_eq!(p.info.sampling, vec![(2, 1), (1, 1), (1, 1)]);
        assert_eq!(p.info.component_tables, vec![0, 1, 1]);
        let t = p.info.qtables[0].unwrap();
        assert_eq!((t[0], t[1], t[8], t[63]), (1, 2, 3, 64));
        assert_eq!(p.segments.len(), 2);
        assert!(is_exif(&p.segments[0]));
        assert_eq!(p.info.trailing_bytes, 6);
        assert!(!p.info.progressive);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse(b"not a jpeg").is_none());
        assert!(parse(&[0xFF, 0xD8, 0xFF, 0xD9]).is_none());
    }
}
