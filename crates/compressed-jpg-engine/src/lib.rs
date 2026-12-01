//! Gemeinsamer Auftrag für CLI und GUI: eingebaute Profile laden und Dateien
//! komprimieren. Je Bild wird die Qualität gesucht (`search`), die kleinste
//! gültige Variante mit den Metadaten der Eingabe geschrieben.

use std::path::{Path, PathBuf};

use compressed_jpg_codec::{Sampling, estimate_quality, scale_to_quality};
use compressed_jpg_core::{CancelToken, Config, Error, Subsampling};
use compressed_jpg_metric::Verdict;

pub mod rating;
pub mod search;

/// Eingebaute Profile in Anzeigereihenfolge (Auswahl in GUI und CLI).
/// `lossless` packt JPEG-Eingaben verlustfrei neu (M4a); andere Eingaben
/// behandelt es wie `best`.
pub const PROFILES: [&str; 4] = ["lossless", "best", "standard", "small"];
/// Alle eingebauten Profile, auch die noch nicht angebotenen.
pub const ALL_PROFILES: [&str; 4] = ["lossless", "best", "standard", "small"];
/// Vorgabeprofil.
pub const DEFAULT_PROFILE: &str = "standard";

fn profile_toml(name: &str) -> Option<&'static str> {
    Some(match name {
        "lossless" => include_str!("../profiles/lossless.toml"),
        "best" => include_str!("../profiles/best.toml"),
        "standard" => include_str!("../profiles/standard.toml"),
        "small" => include_str!("../profiles/small.toml"),
        _ => return None,
    })
}

/// Eingebautes Profil als vollständige Konfiguration.
pub fn profile(name: &str) -> Result<Config, Error> {
    let text = profile_toml(name).ok_or_else(|| Error::UnknownProfile(name.to_string()))?;
    let mut cfg = parse_config(text)?;
    cfg.profile = Some(name.to_string());
    Ok(cfg)
}

/// Konfiguration aus TOML lesen und prüfen.
pub fn parse_config(text: &str) -> Result<Config, Error> {
    let cfg: Config = toml::from_str(text).map_err(|e| Error::InvalidConfig(e.to_string()))?;
    cfg.validate()?;
    Ok(cfg)
}

/// Ergebnis einer Datei.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Neue Datei geschrieben.
    Written { output: PathBuf, output_bytes: u64 },
    /// Ersparnis unter der Mindestgrenze, keine Datei geschrieben.
    AlreadyOptimal,
}

/// Bericht über eine Datei.
#[derive(Debug, Clone, PartialEq)]
pub struct FileReport {
    pub input: PathBuf,
    pub input_bytes: u64,
    pub outcome: Outcome,
    pub width: usize,
    pub height: usize,
    /// Gewählte Qualität (IJG-Skala, Zwischenwerte möglich) für Helligkeit
    /// und Farbe sowie die Abtastung.
    pub quality: Option<f64>,
    pub chroma_quality: Option<f64>,
    pub sampling: Option<&'static str>,
    /// Urteil des Wahrnehmungsmaßes über alle Kacheln.
    pub verdict: Option<Verdict>,
    /// Qualitätskontrolle (falls eingeschaltet): Farbabweichung ΔE 2000 auf
    /// 8×8-Blöcken und PSNR der Helligkeit, jeweils gegen das Original.
    pub color: Option<compressed_jpg_metric::ColorDiff>,
    pub psnr_y: Option<f64>,
    /// Geschätzte Qualität der JPEG-Eingabe.
    pub source_quality: Option<u8>,
    pub warnings: Vec<String>,
}

/// Abtastungen, die für ein Bild probiert werden.
fn samplings(
    cfg: &Config,
    gray: bool,
    jpeg: Option<&compressed_jpg_core::JpegInfo>,
) -> Vec<Sampling> {
    if gray {
        return vec![Sampling::S444]; // für Graubilder bedeutungslos
    }
    match cfg.subsampling {
        Subsampling::S420 => vec![Sampling::S420],
        Subsampling::S422 => vec![Sampling::S422],
        Subsampling::S444 => vec![Sampling::S444],
        Subsampling::Auto => match jpeg
            .and_then(|j| Sampling::from_factors(*j.sampling.first()?, *j.sampling.get(1)?))
        {
            Some(s) => vec![s],
            None => vec![Sampling::S420, Sampling::S444],
        },
    }
}

/// Ereignisse von [`Engine::compress_many`] (Index in der Auftragsliste).
pub enum BatchEvent {
    Started(usize),
    Finished(usize, Result<Box<FileReport>, Error>),
}

pub struct Engine {
    config: Config,
    pool: Option<rayon::ThreadPool>,
}

impl Engine {
    pub fn new(config: Config) -> Result<Self, Error> {
        config.validate()?;
        let pool = if config.threads > 0 {
            Some(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(config.threads)
                    .build()
                    .map_err(|e| Error::InvalidConfig(format!("threads: {e}")))?,
            )
        } else {
            None
        };
        Ok(Engine { config, pool })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Eine Datei komprimieren: Ergebnis nach `output` (wird nie überschrieben).
    pub fn compress_file(
        &self,
        input: &Path,
        output: &Path,
        cancel: &CancelToken,
    ) -> Result<FileReport, Error> {
        let (mut report, bytes) = self.compress_to_bytes(input, cancel)?;
        if let Some(bytes) = bytes {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            compressed_jpg_io::write_new(output, &bytes)?;
            report.outcome = Outcome::Written {
                output: output.to_path_buf(),
                output_bytes: bytes.len() as u64,
            };
        }
        Ok(report)
    }

    /// Mehrere Dateien bearbeiten, `config.parallel_files` gleichzeitig.
    /// `jobs` = (Eingabe, Ausgabe). Ereignisse kommen in Abschlussreihenfolge;
    /// jedes Ergebnis ist dasselbe wie bei einzelner Bearbeitung.
    pub fn compress_many(
        &self,
        jobs: &[(PathBuf, PathBuf)],
        cancel: &CancelToken,
        on_event: &(dyn Fn(BatchEvent) + Sync),
    ) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let workers = self.config.parallel_files.clamp(1, jobs.len().max(1));
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    loop {
                        if cancel.is_cancelled() {
                            break;
                        }
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((input, output)) = jobs.get(i) else {
                            break;
                        };
                        on_event(BatchEvent::Started(i));
                        let r = self.compress_file(input, output, cancel).map(Box::new);
                        on_event(BatchEvent::Finished(i, r));
                    }
                });
            }
        });
    }

    /// Wie [`Engine::compress_file`], schreibt aber nichts: liefert die Bytes,
    /// falls sich das Schreiben lohnt (sonst `None`, Bericht „bereits optimal“).
    pub fn compress_to_bytes(
        &self,
        input: &Path,
        cancel: &CancelToken,
    ) -> Result<(FileReport, Option<Vec<u8>>), Error> {
        match &self.pool {
            Some(p) => p.install(|| self.run(input, cancel)),
            None => self.run(input, cancel),
        }
    }

    /// Profil `lossless` bei JPEG-Eingaben: dieselben DCT-Koeffizienten und
    /// Quantisierungstabellen, nur optimal neu entropiekodiert (progressiv,
    /// wenn eingestellt) – pixelidentisch.
    /// Alle APP-Segmente außer MPF bleiben (auch Adobe-APP14).
    fn run_lossless(
        &self,
        input: &Path,
        loaded: compressed_jpg_io::Loaded,
        cancel: &CancelToken,
    ) -> Result<(FileReport, Option<Vec<u8>>), Error> {
        let cfg = &self.config;
        let data = std::fs::read(input)?;
        let coefs = compressed_jpg_codec::coeff::decode(&data)?;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let encoded = repack(&coefs, cfg.progressive)?;
        let segments = compressed_jpg_io::jpeg_markers::parse(&data)
            .map(|p| p.segments)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| !(s.marker == 0xE2 && s.data.starts_with(b"MPF\0")))
            .collect();
        let meta = compressed_jpg_core::Metadata {
            segments,
            ..loaded.meta.clone()
        };
        let bytes = compressed_jpg_io::with_metadata(&encoded, &meta, cfg.strip_metadata)?;
        let source_quality = loaded.jpeg.as_ref().and_then(|j| {
            let id = *j.component_tables.first()? as usize;
            Some(estimate_quality(j.qtables.get(id)?.as_ref()?))
        });
        let mut report = FileReport {
            input: input.to_path_buf(),
            input_bytes: loaded.input_bytes,
            outcome: Outcome::AlreadyOptimal,
            width: loaded.image.width,
            height: loaded.image.height,
            quality: source_quality.map(f64::from),
            chroma_quality: None,
            sampling: Some("lossless"),
            verdict: None,
            color: None,
            psnr_y: None,
            source_quality,
            warnings: loaded.warnings,
        };
        if cfg.quality_report {
            // Kontrolle: pixelidentisch? (ΔE 0, PSNR 99)
            let back = compressed_jpg_io::load_bytes(&bytes)?.image;
            report.color = Some(compressed_jpg_metric::color_diff(&loaded.image, &back));
            report.psnr_y = Some(compressed_jpg_metric::psnr_y(&loaded.image, &back));
            if back.data != loaded.image.data {
                return Err(Error::Unsupported(
                    "lossless re-packing changed pixels – nothing written".into(),
                ));
            }
        }
        let limit = loaded.input_bytes as f64 * (1.0 - cfg.min_saving_percent / 100.0);
        if bytes.len() as f64 > limit {
            return Ok((report, None));
        }
        Ok((report, Some(bytes)))
    }

    fn run(
        &self,
        input: &Path,
        cancel: &CancelToken,
    ) -> Result<(FileReport, Option<Vec<u8>>), Error> {
        let cfg = &self.config;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        // Pixel und – bei JPEG – die Koeffizienten (M4c) gleichzeitig lesen
        let (loaded, raw_coefs) = rayon::join(
            || compressed_jpg_io::load(input),
            || {
                if cfg.lossless {
                    return None;
                }
                let d = std::fs::read(input).ok()?;
                if d.get(0..2) != Some(&[0xFF, 0xD8]) {
                    return None;
                }
                compressed_jpg_codec::coeff::decode(&d).ok()
            },
        );
        let loaded = loaded?;
        if cfg.lossless && loaded.jpeg.is_some() {
            return self.run_lossless(input, loaded, cancel);
        }
        let mut img = loaded.image;
        if img.channels == 3 && loaded.jpeg.is_none() && img.is_gray() {
            img = img.to_gray();
        }
        let source_quality = loaded.jpeg.as_ref().and_then(|j| {
            let id = *j.component_tables.first()? as usize;
            Some(estimate_quality(j.qtables.get(id)?.as_ref()?))
        });
        let mut report = FileReport {
            input: input.to_path_buf(),
            input_bytes: loaded.input_bytes,
            outcome: Outcome::AlreadyOptimal,
            width: img.width,
            height: img.height,
            quality: None,
            chroma_quality: None,
            sampling: None,
            verdict: None,
            color: None,
            psnr_y: None,
            source_quality,
            warnings: loaded.warnings,
        };

        // JPEG-Eingabe: Koeffizienten für die Neuquantisierung (M4c). Nicht bei
        // Adobe-JPEGs (APP14: RGB/CMYK-Kennung, auf diesem Weg verworfen).
        let coefs = raw_coefs.filter(|c| {
            loaded.jpeg.is_some()
                && !loaded.meta.segments.iter().any(|s| s.marker == 0xEE)
                && c.components.len() == img.channels
        });
        // Kleinster Kandidat, der das Ziel hält; sonst der beste verfügbare.
        let mut best: Option<search::Candidate> = None;
        for s in samplings(cfg, img.channels == 1, loaded.jpeg.as_ref()) {
            // Gleiche Abtastung wie das Eingabe-JPEG: dessen Farbebenen zurückgewinnen
            let restore = loaded.jpeg.as_ref().is_some_and(|j| {
                j.sampling.len() >= 2
                    && Sampling::from_factors(j.sampling[0], j.sampling[1]) == Some(s)
            });
            let use_coefs = coefs
                .as_ref()
                .filter(|_| restore || img.channels == 1)
                .cloned();
            let c = search::search(&img, cfg, s, restore, use_coefs, cancel)?;
            let better = match &best {
                None => true,
                Some(b) => {
                    (c.meets_target, std::cmp::Reverse(c.bytes.len()))
                        > (b.meets_target, std::cmp::Reverse(b.bytes.len()))
                }
            };
            if better {
                best = Some(c);
            }
        }
        let Some(best) = best else {
            return Err(Error::Unsupported("no sampling to try".into()));
        };
        if !best.meets_target {
            report.warnings.push(
                "quality target not reached even at the highest allowed quality; written at that quality".into(),
            );
        }
        // Dieselben Koeffizienten optimal neu entropiekodieren (M4b):
        // pixelidentisch, nur kleiner; im Zweifel bleibt die Encoder-Ausgabe.
        let encoded = match &best.coefs {
            Some(c) => repack(c, cfg.progressive),
            None => compressed_jpg_codec::coeff::decode(&best.bytes)
                .and_then(|c| repack(&c, cfg.progressive)),
        }
        .ok()
        .filter(|r| r.len() < best.bytes.len());
        let encoded = encoded.as_deref().unwrap_or(&best.bytes);
        let bytes = compressed_jpg_io::with_metadata(encoded, &loaded.meta, cfg.strip_metadata)?;
        report.quality = Some(scale_to_quality(best.scale_milli));
        report.chroma_quality = Some(scale_to_quality(best.chroma_scale_milli));
        report.sampling = Some(if img.channels == 1 {
            "gray"
        } else {
            best.sampling.label()
        });
        report.verdict = Some(best.verdict);
        report.color = best.color;
        report.psnr_y = best.psnr_y;

        let limit = loaded.input_bytes as f64 * (1.0 - cfg.min_saving_percent / 100.0);
        if bytes.len() as f64 > limit {
            return Ok((report, None));
        }
        Ok((report, Some(bytes)))
    }
}

/// Koeffizienten verlustfrei neu kodieren: progressiv (wenn gewünscht) oder
/// Baseline – das kleinere Ergebnis. Bei sehr kleinen Bildern gewinnt oft
/// Baseline, weil progressive Scans je eigene Tabellen und Köpfe brauchen.
fn repack(
    coefs: &compressed_jpg_codec::coeff::CoefImage,
    progressive: bool,
) -> Result<Vec<u8>, Error> {
    if !progressive {
        return compressed_jpg_codec::coeff::encode_baseline(coefs);
    }
    let (base, prog) = rayon::join(
        || compressed_jpg_codec::coeff::encode_baseline(coefs),
        || compressed_jpg_codec::coeff::encode_progressive(coefs),
    );
    let (base, prog) = (base?, prog?);
    Ok(if prog.len() < base.len() { prog } else { base })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_profiles_parse() {
        for p in ALL_PROFILES {
            let c = profile(p).unwrap();
            assert_eq!(c.profile.as_deref(), Some(p));
        }
        assert!(profile("nope").is_err());
    }

    #[test]
    fn profiles_get_stricter_towards_best() {
        let small = profile("small").unwrap();
        let std = profile("standard").unwrap();
        let best = profile("best").unwrap();
        assert!(small.thresholds.tiles < std.thresholds.tiles);
        assert!(std.thresholds.tiles < best.thresholds.tiles);
    }

    #[test]
    fn default_config_matches_standard_profile() {
        assert_eq!(Config::default(), profile("standard").unwrap());
    }

    #[test]
    fn dumped_config_round_trips() {
        let c = profile(DEFAULT_PROFILE).unwrap();
        let text = toml::to_string(&c).unwrap();
        assert_eq!(parse_config(&text).unwrap(), c);
    }

    /// Profil `lossless`: JPEG rein, pixelidentisch und kleiner raus.
    #[test]
    fn lossless_profile_is_pixel_identical() {
        let dir = std::env::temp_dir().join(format!("cjpg-lossless-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (w, h) = (200usize, 120usize);
        let px: Vec<u8> = (0..w * h * 3).map(|i| ((i * 7) % 251) as u8).collect();
        let img = compressed_jpg_core::Image8::new(w, h, 3, px).unwrap();
        // „Kamera-JPEG“: hohe Qualität, Standard-Huffman-Tabellen
        let raw = camera_jpeg(&img);
        let input = dir.join("kamera.jpg");
        std::fs::write(&input, &raw).unwrap();
        let mut cfg = profile("lossless").unwrap();
        cfg.min_saving_percent = 0.0;
        let engine = Engine::new(cfg).unwrap();
        let (rep, bytes) = engine
            .compress_to_bytes(&input, &CancelToken::new())
            .unwrap();
        let bytes = bytes.expect("written");
        assert!(bytes.len() <= raw.len());
        let a = compressed_jpg_io::load_bytes(&raw).unwrap().image;
        let b = compressed_jpg_io::load_bytes(&bytes).unwrap().image;
        assert_eq!(a.data, b.data);
        assert_eq!(rep.psnr_y, Some(99.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// JPEG-Eingabe, verlustbehaftet: Neuquantisierung der Koeffizienten –
    /// gleiche Abtastung, Tabellen nirgends feiner als im Original.
    #[test]
    fn jpeg_input_is_requantized_never_finer() {
        let dir = std::env::temp_dir().join(format!("cjpg-requant-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (w, h) = (320usize, 256usize);
        let mut s = 5u32;
        let px: Vec<u8> = (0..w * h * 3)
            .map(|i| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((i / 3 % w) as u32 / 3 + (i / 3 / w) as u32 / 2 + (s >> 29)) as u8
            })
            .collect();
        let img = compressed_jpg_core::Image8::new(w, h, 3, px).unwrap();
        let raw = camera_jpeg(&img);
        let input = dir.join("kamera.jpg");
        std::fs::write(&input, &raw).unwrap();
        let mut cfg = profile("standard").unwrap();
        cfg.min_saving_percent = 0.0;
        let (rep, bytes) = Engine::new(cfg)
            .unwrap()
            .compress_to_bytes(&input, &CancelToken::new())
            .unwrap();
        let bytes = bytes.expect("written");
        assert!(bytes.len() < raw.len());
        assert_eq!(rep.sampling, Some("4:2:2"));
        let a = compressed_jpg_codec::coeff::decode(&raw).unwrap();
        let b = compressed_jpg_codec::coeff::decode(&bytes).unwrap();
        assert_eq!((a.width, a.height), (b.width, b.height));
        for (ca, cb) in a.components.iter().zip(&b.components) {
            assert_eq!((ca.h, ca.v), (cb.h, cb.v));
            let (qa, qb) = (
                a.qtables[ca.tq as usize].unwrap(),
                b.qtables[cb.tq as usize].unwrap(),
            );
            assert!(qa.iter().zip(qb).all(|(x, y)| y >= *x));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// JPEG mit unoptimierten Standard-Huffman-Tabellen erzeugen (wie Kameras).
    fn camera_jpeg(img: &compressed_jpg_core::Image8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = jpeg_encoder::Encoder::new(&mut out, 95);
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_1);
        e.encode(
            &img.data,
            img.width as u16,
            img.height as u16,
            jpeg_encoder::ColorType::Rgb,
        )
        .unwrap();
        out
    }

    /// Ende-zu-Ende: PNG rein, JPEG gleicher Größe raus, Original unverändert.
    #[test]
    fn png_to_jpeg_keeps_dimensions() {
        let dir = std::env::temp_dir().join(format!("cjpg-engine-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Fotoähnlich: Verlauf mit Helligkeitsrauschen (PNG kann das schlecht packen)
        let (w, h) = (300u32, 200u32);
        let mut s = 3u32;
        let mut px = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = s >> 27;
                let v = (60 + x * 120 / w + y * 40 / h + n) as u8;
                px.extend_from_slice(&[v, v.saturating_sub(15), v.saturating_sub(40)]);
            }
        }
        let input = dir.join("t.png");
        {
            let f = std::fs::File::create(&input).unwrap();
            let mut enc = png::Encoder::new(f, w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&px).unwrap();
        }
        let before = std::fs::read(&input).unwrap();
        let out = compressed_jpg_io::compressed_path(&input);
        let engine = Engine::new(profile("standard").unwrap()).unwrap();
        let r = engine
            .compress_file(&input, &out, &CancelToken::new())
            .unwrap();
        let Outcome::Written { output, .. } = &r.outcome else {
            panic!("nothing written: {r:?}");
        };
        let back = compressed_jpg_io::load(output).unwrap();
        assert_eq!((back.image.width, back.image.height), (300, 200));
        assert_eq!(std::fs::read(&input).unwrap(), before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
