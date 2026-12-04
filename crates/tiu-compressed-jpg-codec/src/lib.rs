//! JPEG-Kodierung: Quantisierungstabellen mit feiner, eigener Skalierung,
//! Aufruf des Kodierers (`jpeg-encoder`: optimierte Huffman-Tabellen,
//! Chroma-Mittelung, optional progressiv) und Schätzung der Qualität eines
//! vorhandenen JPEGs.

use jpeg_encoder::{
    ChromaSubsamplingMethod, ColorType, Encoder, QuantizationTableType, SamplingFactor,
};
use tiu_compressed_jpg_core::{Error, Image8, TableSet};

pub mod chroma;
pub mod coeff;
pub mod fdct;
pub mod requant;
pub mod tables;
pub mod trellis;

/// Abtastung der Farbkanäle relativ zur Helligkeit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampling {
    S444,
    S422,
    S420,
    S440,
}

impl Sampling {
    /// Aus den Abtastfaktoren eines JPEG (Luma, Chroma).
    pub fn from_factors(luma: (u8, u8), chroma: (u8, u8)) -> Option<Sampling> {
        if chroma.0 == 0 || chroma.1 == 0 {
            return None;
        }
        match (luma.0 / chroma.0, luma.1 / chroma.1) {
            (1, 1) => Some(Sampling::S444),
            (2, 1) => Some(Sampling::S422),
            (2, 2) => Some(Sampling::S420),
            (1, 2) => Some(Sampling::S440),
            _ => None,
        }
    }

    fn factor(self) -> SamplingFactor {
        match self {
            Sampling::S444 => SamplingFactor::F_1_1,
            Sampling::S422 => SamplingFactor::F_2_1,
            Sampling::S420 => SamplingFactor::F_2_2,
            Sampling::S440 => SamplingFactor::F_1_2,
        }
    }

    /// Größe einer MCU in Pixeln (Breite, Höhe).
    pub fn mcu(self) -> (usize, usize) {
        match self {
            Sampling::S444 => (8, 8),
            Sampling::S422 => (16, 8),
            Sampling::S420 => (16, 16),
            Sampling::S440 => (8, 16),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Sampling::S444 => "4:4:4",
            Sampling::S422 => "4:2:2",
            Sampling::S420 => "4:2:0",
            Sampling::S440 => "4:4:0",
        }
    }
}

/// Parameter eines Kodierdurchgangs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EncodeParams {
    /// Skalierung der Luma-Grundtabelle in Promille (1000 = Tabelle
    /// unverändert, entspricht IJG-Qualität 50; 100 = Qualität 95).
    pub scale_milli: u32,
    /// Skalierung der Chroma-Grundtabelle in Promille (eigene Suche, weil
    /// manche Bilder Farbe empfindlicher brauchen als Helligkeit).
    pub chroma_scale_milli: u32,
    pub tables: TableSet,
    pub sampling: Sampling,
    pub progressive: bool,
}

/// IJG-Qualität (1–100, auch Zwischenwerte) → Skalierung in Promille.
pub fn quality_to_scale(q: f64) -> u32 {
    let q = q.clamp(1.0, 100.0);
    let pct = if q < 50.0 {
        5000.0 / q
    } else {
        200.0 - 2.0 * q
    };
    (pct * 10.0).round().max(1.0) as u32
}

/// Skalierung in Promille → IJG-Qualität (Umkehrung von [`quality_to_scale`]).
pub fn scale_to_quality(scale_milli: u32) -> f64 {
    let pct = scale_milli as f64 / 10.0;
    if pct <= 100.0 {
        (200.0 - pct) / 2.0
    } else {
        5000.0 / pct
    }
}

/// Kodiert ein Bild als JPEG (ohne Metadaten außer dem JFIF-Kopf des Kodierers).
pub fn encode(img: &Image8, p: &EncodeParams) -> Result<Vec<u8>, Error> {
    encode_as(img, p, false)
}

/// Wie [`encode`], aber `img` enthält schon YCbCr (siehe [`chroma::to_ycbcr`]).
pub fn encode_ycbcr(img: &Image8, p: &EncodeParams) -> Result<Vec<u8>, Error> {
    encode_as(img, p, true)
}

fn encode_as(img: &Image8, p: &EncodeParams, ycbcr: bool) -> Result<Vec<u8>, Error> {
    let w = u16::try_from(img.width).map_err(|_| Error::Unsupported("image too wide".into()))?;
    let h = u16::try_from(img.height).map_err(|_| Error::Unsupported("image too high".into()))?;
    let (luma, chroma) = tables::scaled(p.tables, p.scale_milli, p.chroma_scale_milli);
    let mut out = Vec::with_capacity(img.data.len() / 8);
    let mut enc = Encoder::new(&mut out, 100);
    enc.set_quantization_tables(
        QuantizationTableType::Custom(Box::new(luma)),
        QuantizationTableType::Custom(Box::new(chroma)),
    );
    enc.set_optimized_huffman_tables(true);
    enc.set_progressive(p.progressive);
    let ct = if img.channels == 1 {
        ColorType::Luma
    } else {
        enc.set_sampling_factor(p.sampling.factor());
        enc.set_chroma_subsampling_method(ChromaSubsamplingMethod::Average);
        if ycbcr {
            ColorType::Ycbcr
        } else {
            ColorType::Rgb
        }
    };
    enc.encode(&img.data, w, h, ct)
        .map_err(|e| Error::Unsupported(format!("JPEG encoder: {e}")))?;
    Ok(out)
}

/// Schätzt die IJG-Qualität einer Luma-Tabelle (natürliche Reihenfolge) durch
/// Vergleich mit skalierten Annex-K-Tabellen. Gut für Kameras und libjpeg;
/// bei frei gestalteten Tabellen nur ein Anhaltswert.
pub fn estimate_quality(luma: &[u16; 64]) -> u8 {
    let base = tables::base(TableSet::AnnexK).0;
    let mut best = (u64::MAX, 50u8);
    for q in 1..=100u8 {
        let s = quality_to_scale(q as f64);
        let err: u64 = base
            .iter()
            .zip(luma)
            .map(|(&b, &t)| {
                let v = tables::scale_value(b, s) as i64;
                (v - t as i64).unsigned_abs()
            })
            .sum();
        if err < best.0 {
            best = (err, q);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: usize, h: usize) -> Image8 {
        let mut d = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                d.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 128]);
            }
        }
        Image8::new(w, h, 3, d).unwrap()
    }

    #[test]
    fn quality_scale_round_trip() {
        for q in [10.0, 50.0, 75.0, 90.0, 95.5] {
            let back = scale_to_quality(quality_to_scale(q));
            assert!((back - q).abs() < 0.2, "{q} -> {back}");
        }
        assert_eq!(quality_to_scale(50.0), 1000);
        assert_eq!(quality_to_scale(95.0), 100);
    }

    #[test]
    fn estimate_recovers_annex_k_quality() {
        for q in [60u8, 85, 92, 98] {
            let s = quality_to_scale(q as f64);
            let t = tables::scaled(TableSet::AnnexK, s, s).0;
            assert_eq!(estimate_quality(&t), q);
        }
    }

    #[test]
    fn encode_keeps_size_and_is_deterministic() {
        let img = gradient(37, 21);
        for s in [Sampling::S444, Sampling::S422, Sampling::S420] {
            let p = EncodeParams {
                scale_milli: 200,
                chroma_scale_milli: 200,
                tables: TableSet::Robidoux,
                sampling: s,
                progressive: true,
            };
            let a = encode(&img, &p).unwrap();
            assert_eq!(a, encode(&img, &p).unwrap());
            let parsed = sof_size(&a);
            assert_eq!(parsed, (37, 21));
        }
    }

    #[test]
    fn higher_scale_gives_smaller_file() {
        let img = gradient(64, 64);
        let p = |s| EncodeParams {
            scale_milli: s,
            chroma_scale_milli: s,
            tables: TableSet::AnnexK,
            sampling: Sampling::S420,
            progressive: false,
        };
        assert!(encode(&img, &p(2000)).unwrap().len() < encode(&img, &p(100)).unwrap().len());
    }

    /// Breite/Höhe aus dem SOF-Segment (ohne Abhängigkeit von der io-Crate).
    fn sof_size(d: &[u8]) -> (usize, usize) {
        let i = d
            .windows(2)
            .position(|w| w[0] == 0xFF && matches!(w[1], 0xC0 | 0xC2))
            .unwrap();
        let h = ((d[i + 5] as usize) << 8) | d[i + 6] as usize;
        let w = ((d[i + 7] as usize) << 8) | d[i + 8] as usize;
        (w, h)
    }
}
