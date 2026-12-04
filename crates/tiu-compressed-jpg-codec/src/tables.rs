//! Grundtabellen für die Quantisierung (natürliche Reihenfolge, Zeile für
//! Zeile) und ihre Skalierung in Promille.
//! Herkunft der Werte: jpeg-encoder 0.7.1, `src/quantization.rs`
//! (MIT OR Apache-2.0), dort nach mozjpeg `jcparam.c`.

use tiu_compressed_jpg_core::TableSet;

const ANNEX_K_LUMA: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const ANNEX_K_CHROMA: [u16; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];
/// N. Robidoux (ImageMagick), für Luma und Chroma gleich.
const ROBIDOUX: [u16; 64] = [
    16, 16, 16, 18, 25, 37, 56, 85, 16, 17, 20, 27, 34, 40, 53, 75, 16, 20, 24, 31, 43, 62, 91,
    135, 18, 27, 31, 40, 53, 74, 106, 156, 25, 34, 43, 53, 69, 94, 131, 189, 37, 40, 62, 74, 94,
    124, 169, 238, 56, 53, 91, 106, 131, 169, 226, 311, 85, 75, 135, 156, 189, 238, 311, 418,
];
const MS_SSIM_LUMA: [u16; 64] = [
    12, 17, 20, 21, 30, 34, 56, 63, 18, 20, 20, 26, 28, 51, 61, 55, 19, 20, 21, 26, 33, 58, 69, 55,
    26, 26, 26, 30, 46, 87, 86, 66, 31, 33, 36, 40, 46, 96, 100, 73, 40, 35, 46, 62, 81, 100, 111,
    91, 46, 66, 76, 86, 102, 121, 120, 101, 68, 90, 90, 96, 113, 102, 105, 103,
];
const MS_SSIM_CHROMA: [u16; 64] = [
    8, 12, 15, 15, 86, 96, 96, 98, 13, 13, 15, 26, 90, 96, 99, 98, 12, 15, 18, 96, 99, 99, 99, 99,
    17, 16, 90, 96, 99, 99, 99, 99, 96, 96, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];
const PSNR_HVS_LUMA: [u16; 64] = [
    9, 10, 12, 14, 27, 32, 51, 62, 11, 12, 14, 19, 27, 44, 59, 73, 12, 14, 18, 25, 42, 59, 79, 78,
    17, 18, 25, 42, 61, 92, 87, 92, 23, 28, 42, 75, 79, 112, 112, 99, 40, 42, 59, 84, 88, 124, 132,
    111, 42, 64, 78, 95, 105, 126, 125, 99, 70, 75, 100, 102, 116, 100, 107, 98,
];
const PSNR_HVS_CHROMA: [u16; 64] = [
    9, 10, 17, 19, 62, 89, 91, 97, 12, 13, 18, 29, 84, 91, 88, 98, 14, 19, 29, 93, 95, 95, 98, 97,
    20, 26, 84, 88, 95, 95, 98, 94, 26, 86, 91, 93, 97, 99, 98, 99, 99, 100, 98, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 97, 97, 99, 99, 99, 99, 97, 99,
];

/// Grundtabellen (Luma, Chroma) eines Satzes.
pub fn base(set: TableSet) -> (&'static [u16; 64], &'static [u16; 64]) {
    match set {
        TableSet::AnnexK => (&ANNEX_K_LUMA, &ANNEX_K_CHROMA),
        TableSet::Robidoux => (&ROBIDOUX, &ROBIDOUX),
        TableSet::MsSsim => (&MS_SSIM_LUMA, &MS_SSIM_CHROMA),
        TableSet::PsnrHvs => (&PSNR_HVS_LUMA, &PSNR_HVS_CHROMA),
    }
}

/// Ein Tabellenwert skaliert (Promille), gerundet, begrenzt auf 1–255 (Baseline).
pub fn scale_value(v: u16, scale_milli: u32) -> u16 {
    ((v as u64 * scale_milli as u64 + 500) / 1000).clamp(1, 255) as u16
}

/// Skalierte Tabellen (Luma, Chroma) in natürlicher Reihenfolge; Helligkeit
/// und Farbe werden getrennt skaliert.
pub fn scaled(set: TableSet, luma_milli: u32, chroma_milli: u32) -> ([u16; 64], [u16; 64]) {
    let (l, c) = base(set);
    (
        l.map(|v| scale_value(v, luma_milli)),
        c.map(|v| scale_value(v, chroma_milli)),
    )
}
