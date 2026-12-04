//! Kleinster nötiger EXIF-Teil: Ausrichtung lesen und – wenn Metadaten
//! entfernt werden – ein minimales EXIF nur mit der Ausrichtung schreiben.

/// EXIF-Ausrichtung (Tag 0x0112 in IFD0) aus TIFF-Rohdaten (ohne „Exif\0\0“).
pub fn orientation(tiff: &[u8]) -> Option<u16> {
    let le = match tiff.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |i: usize| -> Option<u16> {
        let b = tiff.get(i..i + 2)?;
        Some(if le {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |i: usize| -> Option<u32> {
        let b = tiff.get(i..i + 4)?;
        Some(if le {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    if u16_at(2)? != 42 {
        return None;
    }
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    for k in 0..n {
        let e = ifd + 2 + 12 * k;
        if u16_at(e)? == 0x0112 {
            let v = u16_at(e + 8)?;
            return (1..=8).contains(&v).then_some(v);
        }
    }
    None
}

/// Minimales EXIF (TIFF, big-endian) mit nur einem Eintrag: Ausrichtung.
pub fn minimal_with_orientation(orientation: u16) -> Vec<u8> {
    let mut v = Vec::with_capacity(26);
    v.extend_from_slice(b"MM\0\x2A");
    v.extend_from_slice(&8u32.to_be_bytes()); // IFD0 bei 8
    v.extend_from_slice(&1u16.to_be_bytes()); // 1 Eintrag
    v.extend_from_slice(&0x0112u16.to_be_bytes());
    v.extend_from_slice(&3u16.to_be_bytes()); // SHORT
    v.extend_from_slice(&1u32.to_be_bytes());
    v.extend_from_slice(&orientation.to_be_bytes());
    v.extend_from_slice(&[0, 0]);
    v.extend_from_slice(&0u32.to_be_bytes()); // kein IFD1
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_orientation() {
        for o in 1..=8 {
            assert_eq!(orientation(&minimal_with_orientation(o)), Some(o));
        }
    }

    #[test]
    fn little_endian_and_garbage() {
        // II*\0, IFD bei 8, 1 Eintrag 0x0112 SHORT 1 = 6
        let d = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0,
            0,
        ];
        assert_eq!(orientation(&d), Some(6));
        assert_eq!(orientation(b"xx"), None);
        assert_eq!(orientation(&d[..12]), None);
    }
}
