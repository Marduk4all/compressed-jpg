//! Gemeinsame Typen von TIU Compressed JPG: Konfiguration (ein Profil mit allen
//! Parametern), Abbruch-Token und Fehler. Keine Ein-/Ausgabe, keine GUI.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

pub mod image;

pub use image::{AppSegment, Image8, JpegInfo, Metadata};

/// Chroma-Unterabtastung der Ausgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Subsampling {
    /// JPEG-Eingabe: Unterabtastung des Originals übernehmen (wie bei verbreiteten Optimierern).
    /// Andere Eingaben: 4:2:0 und 4:4:4 probieren, die kleinere gültige Datei gewinnt.
    #[default]
    Auto,
    /// 4:2:0 – Farbe in halber Breite und Höhe (kleiner, schlecht für rote Schrift).
    #[serde(rename = "4:2:0")]
    S420,
    /// 4:2:2 – Farbe in halber Breite (typisch für Kameras).
    #[serde(rename = "4:2:2")]
    S422,
    /// 4:4:4 – Farbe in voller Auflösung.
    #[serde(rename = "4:4:4")]
    S444,
}

/// Grundform der Quantisierungstabellen; die Suche skaliert sie je Bild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TableSet {
    /// ITU-T T.81 Annex K (libjpeg-Standard).
    AnnexK,
    /// N. Robidoux (ImageMagick, mozjpeg-Vorgabe): Luma und Chroma gleich.
    #[default]
    Robidoux,
    /// mozjpeg, auf MS-SSIM abgestimmt.
    MsSsim,
    /// mozjpeg, auf PSNR-HVS abgestimmt. Vorgabe der Profile seit M4e: am
    /// Korpus 4–9 % kleiner als `MsSsim` bei gleichen Schwellen.
    PsnrHvs,
}

/// Qualitätsschwellen des Wahrnehmungsmaßes (SSIMULACRA2, 0–100).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thresholds {
    /// Mindestwert für das ganze Bild.
    pub global: f64,
    /// Mindestwert für das 5-%-Perzentil der schlechtesten Kacheln.
    pub tiles: f64,
    /// Kantenlänge der Kacheln in Pixeln.
    pub tile_size: u32,
    /// Zuschlag (SSIMULACRA2-Punkte) für glatte Kacheln: Dort fallen
    /// Blockränder und Farbstufen sofort auf, in feiner Struktur dagegen kaum
    /// (Maskierung). Volle Höhe bis Feinstruktur `smooth_texture`, läuft bis
    /// `rough_texture` aus (mittlere Laplace-Energie der Helligkeit, siehe
    /// `tiu_compressed_jpg_metric::texture`).
    #[serde(default)]
    pub smooth_bonus: f64,
    #[serde(default = "default_smooth_texture")]
    pub smooth_texture: f64,
    #[serde(default = "default_rough_texture")]
    pub rough_texture: f64,
    /// Farb-Wächter: höchstens so viel ΔE 2000 (8×8-Block-Mittel) bei 99 %
    /// der Blöcke. SSIMULACRA2 gewichtet Farbe schwach; ohne Wächter wählt
    /// die Suche manchmal sichtbar schlechtere Farbe. 0 = aus.
    #[serde(default)]
    pub color_p99: f64,
}

fn default_parallel_files() -> usize {
    2
}

fn default_true() -> bool {
    true
}

fn default_trellis() -> f64 {
    0.0
}

fn default_chroma_ratios() -> Vec<f64> {
    vec![1.0]
}

fn default_smooth_texture() -> f64 {
    0.5
}

fn default_rough_texture() -> f64 {
    3.0
}

impl Thresholds {
    /// Zuschlag für eine Kachel mit Feinstruktur `texture` (linear in log).
    pub fn bonus(&self, texture: f64) -> f64 {
        let (s, t) = (self.smooth_texture.max(0.01), self.rough_texture);
        if self.smooth_bonus == 0.0 || texture >= t {
            return 0.0;
        }
        if texture <= s || t <= s {
            return self.smooth_bonus;
        }
        let w = (t.ln() - texture.ln()) / (t.ln() - s.ln());
        self.smooth_bonus * w
    }
}

/// Alle Parameter eines Durchlaufs. Eingebaute Profile liefert
/// `tiu_compressed_jpg_engine::profile`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Name des Profils, aus dem die Konfiguration stammt (nur Anzeige).
    #[serde(default)]
    pub profile: Option<String>,
    /// Nur verlustfrei neu kodieren (nur JPEG-Eingaben).
    #[serde(default)]
    pub lossless: bool,
    pub thresholds: Thresholds,
    /// Suchbereich der JPEG-Qualität (1–100).
    pub quality_min: u8,
    pub quality_max: u8,
    pub subsampling: Subsampling,
    /// Unterhalb dieser Ersparnis (Prozent) wird keine Datei geschrieben.
    pub min_saving_percent: f64,
    /// Metadaten außer Farbprofil und Ausrichtung entfernen.
    #[serde(default)]
    pub strip_metadata: bool,
    /// Progressive Kodierung (meist kleiner).
    pub progressive: bool,
    /// Grundform der Quantisierungstabellen.
    #[serde(default)]
    pub tables: TableSet,
    /// Verhältnisse Chroma- zu Luma-Skalierung, die probiert werden
    /// (< 1: Farbe genauer als Helligkeit). Das kleinste Ergebnis gewinnt.
    #[serde(default = "default_chroma_ratios")]
    pub chroma_ratios: Vec<f64>,
    /// Qualitätskontrolle: Farbabweichung (ΔE) und PSNR des Ergebnisses
    /// messen und berichten. Abschaltbar, wenn es zu lange dauert; der
    /// Farb-Wächter der Suche (`color_p99`) bleibt davon unberührt.
    #[serde(default = "default_true")]
    pub quality_report: bool,
    /// Gleichzeitig bearbeitete Dateien. Jede Datei nutzt selbst schon alle
    /// Kerne, hat aber Abschnitte auf nur einem Kern (Laden, Kodieren);
    /// zwei Dateien gleichzeitig füllen diese Lücken. Ergebnis unabhängig davon.
    #[serde(default = "default_parallel_files")]
    pub parallel_files: usize,
    /// Rechen-Threads je Datei (0 = alle Kerne).
    #[serde(default)]
    pub threads: usize,
    /// Trellis-Quantisierung: Gewicht λ der Bits gegen
    /// den Fehler (Maß siehe `codec::trellis`). 0 = aus, gewöhnliches Runden. Fehlt der
    /// Wert (Einstellungen aus älteren Versionen), gilt der Wert der Profile.
    #[serde(default = "default_trellis")]
    pub trellis: f64,
}

impl Config {
    /// Prüft die Werte auf Plausibilität.
    pub fn validate(&self) -> Result<(), Error> {
        let bad = |m: &str| Err(Error::InvalidConfig(m.to_string()));
        if !(1..=100).contains(&self.quality_min) || !(1..=100).contains(&self.quality_max) {
            return bad("quality_min/quality_max must be 1–100");
        }
        if self.quality_min > self.quality_max {
            return bad("quality_min must not exceed quality_max");
        }
        let t = &self.thresholds;
        if !(0.0..=100.0).contains(&t.global) || !(0.0..=100.0).contains(&t.tiles) {
            return bad("thresholds must be 0–100");
        }
        if !(0.0..=50.0).contains(&t.smooth_bonus) || t.rough_texture < t.smooth_texture {
            return bad("smooth_bonus must be 0–50 and rough_texture ≥ smooth_texture");
        }
        if self.chroma_ratios.is_empty()
            || self.chroma_ratios.iter().any(|r| !(0.1..=10.0).contains(r))
        {
            return bad("chroma_ratios must be non-empty, each 0.1–10");
        }
        if !(0.0..=20.0).contains(&t.color_p99) {
            return bad("color_p99 must be 0–20");
        }
        if !(1..=16).contains(&self.parallel_files) {
            return bad("parallel_files must be 1–16");
        }
        if t.tile_size < 32 {
            return bad("tile_size must be at least 32");
        }
        if !(0.0..100.0).contains(&self.min_saving_percent) {
            return bad("min_saving_percent must be 0–100");
        }
        if !(0.0..=10.0).contains(&self.trellis) {
            return bad("trellis must be 0–10");
        }
        Ok(())
    }
}

/// Werte des Profils „standard“ (Absicherung, falls ein Profil nicht lädt).
impl Default for Config {
    fn default() -> Self {
        Config {
            profile: Some("standard".to_string()),
            lossless: false,
            thresholds: Thresholds {
                global: 84.0,
                tiles: 80.0,
                tile_size: 256,
                smooth_bonus: 13.0,
                smooth_texture: 0.5,
                rough_texture: 3.0,
                color_p99: 1.2,
            },
            quality_min: 40,
            quality_max: 98,
            subsampling: Subsampling::Auto,
            min_saving_percent: 3.0,
            strip_metadata: false,
            progressive: true,
            tables: TableSet::PsnrHvs,
            chroma_ratios: vec![0.5, 0.75, 1.0],
            quality_report: true,
            parallel_files: 2,
            threads: 0,
            trellis: 0.0,
        }
    }
}

/// Abbruch-Token, wird zwischen GUI-Thread und Arbeits-Thread geteilt.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("unknown profile: {0}")]
    UnknownProfile(String),
    #[error("unsupported input: {0}")]
    Unsupported(String),
    #[error("cancelled")]
    Cancelled,
    #[error("not implemented yet: {0}")]
    NotImplemented(&'static str),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bonus_tapers_from_smooth_to_texture() {
        let mut t = Config::default().thresholds;
        t.smooth_bonus = 8.0;
        t.smooth_texture = 1.0;
        t.rough_texture = 4.0;
        assert_eq!(t.bonus(0.5), 8.0);
        assert_eq!(t.bonus(4.0), 0.0);
        let mid = t.bonus(2.0);
        assert!((mid - 4.0).abs() < 1e-9, "{mid}");
    }

    #[test]
    fn cancel_token_is_shared() {
        let a = CancelToken::new();
        let b = a.clone();
        assert!(!b.is_cancelled());
        a.cancel();
        assert!(b.is_cancelled());
    }
}
