//! Bild im Speicher (8 Bit, Grau oder RGB) und die Metadaten, die aus der
//! Eingabe in die Ausgabe übernommen werden.

/// 8-Bit-Bild, Kanäle verschachtelt (Grau: 1, RGB: 3), Zeilen ohne Lücken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image8 {
    pub width: usize,
    pub height: usize,
    /// 1 (Grau) oder 3 (RGB).
    pub channels: usize,
    pub data: Vec<u8>,
}

impl Image8 {
    pub fn new(width: usize, height: usize, channels: usize, data: Vec<u8>) -> Option<Self> {
        (matches!(channels, 1 | 3) && data.len() == width * height * channels).then_some(Image8 {
            width,
            height,
            channels,
            data,
        })
    }

    /// Ausschnitt (wird am Rand gekürzt).
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Image8 {
        let w = w.min(self.width.saturating_sub(x));
        let h = h.min(self.height.saturating_sub(y));
        let c = self.channels;
        let mut data = Vec::with_capacity(w * h * c);
        for row in y..y + h {
            let start = (row * self.width + x) * c;
            data.extend_from_slice(&self.data[start..start + w * c]);
        }
        Image8 {
            width: w,
            height: h,
            channels: c,
            data,
        }
    }

    /// Als RGB (Grau wird verdreifacht).
    pub fn to_rgb(&self) -> Image8 {
        if self.channels == 3 {
            return self.clone();
        }
        Image8 {
            width: self.width,
            height: self.height,
            channels: 3,
            data: self.data.iter().flat_map(|&v| [v, v, v]).collect(),
        }
    }

    /// Ist jedes Pixel exakt grau (R = G = B)?
    pub fn is_gray(&self) -> bool {
        self.channels == 1
            || self
                .data
                .as_chunks::<3>()
                .0
                .iter()
                .all(|p| p[0] == p[1] && p[1] == p[2])
    }

    /// RGB → Grau, nur sinnvoll, wenn [`Image8::is_gray`] gilt.
    pub fn to_gray(&self) -> Image8 {
        if self.channels == 1 {
            return self.clone();
        }
        Image8 {
            width: self.width,
            height: self.height,
            channels: 1,
            data: self.data.as_chunks::<3>().0.iter().map(|p| p[1]).collect(),
        }
    }
}

/// Ein APPn- oder COM-Segment, unverändert zu übernehmen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSegment {
    /// Markerbyte (0xE0–0xEF für APPn, 0xFE für COM).
    pub marker: u8,
    /// Nutzdaten ohne Marker und Längenfeld.
    pub data: Vec<u8>,
}

/// Metadaten der Eingabe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    /// Bei JPEG-Eingabe: zu übernehmende Segmente in Originalreihenfolge
    /// (EXIF, XMP, ICC, IPTC, Kommentare; ohne MPF und Adobe-APP14).
    pub segments: Vec<AppSegment>,
    /// ICC-Profil aus PNG/TIFF/WebP (bei JPEG steckt es in `segments`).
    pub icc: Option<Vec<u8>>,
    /// EXIF-Rohdaten (TIFF-Struktur, ohne „Exif\0\0“) aus PNG/WebP.
    pub exif: Option<Vec<u8>>,
    /// EXIF-Ausrichtung 1–8, falls vorhanden.
    pub orientation: Option<u16>,
}

/// Aufbau der Eingabedatei, falls sie ein JPEG ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JpegInfo {
    /// Abtastfaktoren (h, v) je Komponente.
    pub sampling: Vec<(u8, u8)>,
    /// Quantisierungstabellen in natürlicher Reihenfolge (Zeile für Zeile), Index = Tabellen-ID.
    pub qtables: Vec<Option<[u16; 64]>>,
    /// Tabellen-ID je Komponente.
    pub component_tables: Vec<u8>,
    pub progressive: bool,
    /// Bytes nach dem Ende des Hauptbilds (z. B. MPF-Vorschaubild, Füllbytes).
    pub trailing_bytes: u64,
}
