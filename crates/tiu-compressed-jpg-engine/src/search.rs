//! Qualitätssuche für ein Bild: größte Tabellenskalierung (= kleinste Datei),
//! die die Schwellen des Wahrnehmungsmaßes noch hält.
//!
//! Für die Suche werden nur repräsentative Kacheln einzeln kodiert, jeweils
//! mit einem Rand von 16 Pixeln. Weil die Ausschnitte am MCU-Raster liegen
//! (Vielfache von 16 Pixeln) und JPEG jeden 8×8-Block unabhängig quantisiert,
//! sind die Koeffizienten identisch mit denen der Vollkodierung; der Rand
//! fängt die Farbglättung des Decoders über Blockgrenzen ab. Bewertet wird nur
//! das Innere. Am Ende wird das ganze Bild kodiert und über alle Kacheln
//! geprüft; fällt es durch, wird die Skalierung schrittweise verringert.

use rayon::prelude::*;
use tiu_compressed_jpg_codec::chroma::to_ycbcr;
use tiu_compressed_jpg_codec::coeff::{CoefImage, encode_baseline};
use tiu_compressed_jpg_codec::fdct;
use tiu_compressed_jpg_codec::requant::{crop as crop_coefs, mcu_size, rate_model, requantize};
use tiu_compressed_jpg_codec::trellis::RateModel;
use tiu_compressed_jpg_codec::{EncodeParams, Sampling, encode, encode_ycbcr, quality_to_scale};
use tiu_compressed_jpg_core::{CancelToken, Config, Error, Image8};
use tiu_compressed_jpg_metric::{
    ColorDiff, Rect, Verdict, block_de, color_diff, psnr_y, quantile, select_tiles, ssim2, texture,
    tile_grid, tile_reference, tile_score_with, tile_scores, verdict_with_bonus,
};

/// Anzahl Kacheln für die Suche.
const PROBE_TILES: usize = 48;
/// Höchstens so viele Nachbesserungen nach der Vollprüfung.
const MAX_RETRIES: usize = 6;
/// Feinsuche nach einer Nachbesserung: so viele Halbierungsschritte.
const FINE_STEPS: usize = 2;
/// Rand um jede Probekachel (Vielfaches der größten MCU).
const MARGIN: usize = 16;

/// Was kodiert wird: Pixel (YCbCr bei Farbbildern) oder Koeffizienten, die
/// neu quantisiert werden – bei JPEG-Eingaben die des Originals (M4c), mit
/// Trellis bei Pixel-Eingaben die eigene Vorwärts-DCT (`fdct`, M4d).
enum Source {
    Pixels(Image8),
    Coefs(Box<CoefImage>),
}

impl Source {
    fn crop(&self, x0: usize, y0: usize, w: usize, h: usize) -> Source {
        match self {
            Source::Pixels(i) => Source::Pixels(i.crop(x0, y0, w, h)),
            Source::Coefs(c) => Source::Coefs(Box::new(crop_coefs(c, x0, y0, w, h))),
        }
    }
    /// Ausschnitte müssen hier beginnen (Vielfache davon).
    fn align(&self) -> (usize, usize) {
        match self {
            Source::Pixels(_) => (1, 1),
            Source::Coefs(c) => mcu_size(c),
        }
    }
    /// `rate`: Bitkosten-Modell des ganzen Bildes ([`Source::rate`]); ohne
    /// Modell wird gewöhnlich gerundet.
    fn encode(&self, p: &EncodeParams, rate: Option<&Rate>) -> Result<Vec<u8>, Error> {
        Ok(self.encode_keep(p, rate)?.0)
    }
    /// Wie [`Source::encode`], liefert beim Koeffizienten-Weg zusätzlich die
    /// quantisierten Koeffizienten (spart später das erneute Dekodieren).
    fn encode_keep(
        &self,
        p: &EncodeParams,
        rate: Option<&Rate>,
    ) -> Result<(Vec<u8>, Option<CoefImage>), Error> {
        match self {
            Source::Pixels(i) => Ok((encode_src(i, p)?, None)),
            Source::Coefs(c) => {
                let q = requantize(
                    c,
                    p.tables,
                    p.scale_milli,
                    p.chroma_scale_milli,
                    rate.map_or(0.0, |r| r.lambda),
                    rate.map(|r| &r.model),
                )?;
                Ok((encode_baseline(&q)?, Some(q)))
            }
        }
    }
    /// Bitkosten-Modell für die Trellis-Quantisierung bei diesen Tabellen,
    /// aus dem ganzen Bild – Probekacheln und Vollkodierung entscheiden so
    /// gleich. `None`, wenn Trellis aus ist oder der Weg es nicht kennt.
    fn rate(&self, p: &EncodeParams, lambda: f64) -> Result<Option<Rate>, Error> {
        match self {
            Source::Coefs(c) if lambda > 0.0 => Ok(Some(Rate {
                model: rate_model(c, p.tables, p.scale_milli, p.chroma_scale_milli)?,
                lambda: lambda as f32,
            })),
            _ => Ok(None),
        }
    }
}

/// Trellis-Einstellung eines Kodierdurchgangs.
struct Rate {
    model: RateModel,
    lambda: f32,
}

/// Probekachel: Ausschnitt mit Rand und die Lage der Kachel darin.
struct Probe {
    /// Original (für das Maß).
    crop: Image8,
    /// Eingabe des Kodierers.
    enc: Source,
    inner: Rect,
    /// Zuschlag für glatte Kacheln (siehe `Thresholds::bonus`).
    bonus: f64,
    /// Originalseite von SSIMULACRA2, einmal berechnet für alle Suchschritte.
    reference: Option<ssim2::Reference>,
}

fn make_probe(img: &Image8, src: &Source, (x, y, w, h): Rect, bonus: f64) -> Probe {
    let (ax, ay) = src.align();
    let x0 = x.saturating_sub(MARGIN) / ax * ax;
    let y0 = y.saturating_sub(MARGIN) / ay * ay;
    let x1 = (x + w + MARGIN).min(img.width);
    let y1 = (y + h + MARGIN).min(img.height);
    let crop = img.crop(x0, y0, x1 - x0, y1 - y0);
    let inner = (x - x0, y - y0, w, h);
    Probe {
        reference: tile_reference(&crop, inner),
        enc: src.crop(x0, y0, x1 - x0, y1 - y0),
        crop,
        inner,
        bonus,
    }
}

/// Ergebnis der Suche für eine Abtastung.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub bytes: Vec<u8>,
    /// Koeffizienten von `bytes` (nur beim Koeffizienten-Weg).
    pub coefs: Option<CoefImage>,
    pub scale_milli: u32,
    pub chroma_scale_milli: u32,
    pub sampling: Sampling,
    /// Rohwerte des Wahrnehmungsmaßes (ohne Zuschläge).
    pub verdict: Verdict,
    /// Hält die Schwellen? `false`: Ziel bei höchster erlaubter Qualität
    /// nicht erreicht, Kandidat ist die beste erlaubte Qualität.
    pub meets_target: bool,
    /// Qualitätskontrolle (nur wenn gemessen): Farbabweichung und PSNR.
    pub color: Option<ColorDiff>,
    pub psnr_y: Option<f64>,
}

/// Besteht ein Urteil die Schwellen? `v` muss die Zuschläge schon enthalten,
/// `color_p99` ist das 99-%-Quantil der Farbabweichung (ΔE 2000).
pub fn passes(v: &Verdict, color_p99: f64, cfg: &Config) -> bool {
    let t = &cfg.thresholds;
    v.mean >= t.global && v.p5 >= t.tiles && (t.color_p99 == 0.0 || color_p99 <= t.color_p99)
}

/// Farbbilder liegen als YCbCr vor (siehe `chroma::to_ycbcr`), Graubilder direkt.
fn encode_src(src: &Image8, p: &EncodeParams) -> Result<Vec<u8>, Error> {
    if src.channels == 3 {
        encode_ycbcr(src, p)
    } else {
        encode(src, p)
    }
}

fn decode(bytes: &[u8]) -> Result<Image8, Error> {
    Ok(tiu_compressed_jpg_io::load_bytes(bytes)?.image)
}

/// Urteil (mit Zuschlägen) über die Probekacheln und deren Gesamtgröße
/// (Maß für die Dateigröße beim Vergleich der Chroma-Verhältnisse).
fn probe(
    tiles: &[Probe],
    params: EncodeParams,
    rate: Option<&Rate>,
    color: bool,
) -> Result<Probed, Error> {
    let res: Result<Vec<(f64, usize, Vec<f64>)>, Error> = tiles
        .par_iter()
        .map(|p| {
            let bytes = p.enc.encode(&params, rate)?;
            let dec = decode(&bytes)?;
            let de = if color {
                block_de(&p.crop, &dec, p.inner)
            } else {
                Vec::new()
            };
            Ok((
                tile_score_with(p.reference.as_ref(), &dec, p.inner) - p.bonus,
                bytes.len(),
                de,
            ))
        })
        .collect();
    let res = res?;
    let scores: Vec<f64> = res.iter().map(|r| r.0).collect();
    let mut de: Vec<f64> = res.iter().flat_map(|r| r.2.iter().copied()).collect();
    Ok(Probed {
        verdict: Verdict::from_scores(&scores),
        color_p99: quantile(&mut de, 0.99),
        bytes: res.iter().map(|r| r.1).sum(),
    })
}

/// Ergebnis einer Probe: Urteil (mit Zuschlägen), Farbabweichung, Größe.
struct Probed {
    verdict: Verdict,
    color_p99: f64,
    bytes: usize,
}

impl Probed {
    fn passes(&self, cfg: &Config) -> bool {
        passes(&self.verdict, self.color_p99, cfg)
    }
}

/// Chroma-Skalierung zu einer Luma-Skalierung und einem Verhältnis.
fn chroma_scale(luma: u32, ratio: f64) -> u32 {
    ((luma as f64 * ratio).round() as u32).max(1)
}

/// Ergebnis der Probensuche für ein Chroma-Verhältnis.
struct RatioResult {
    ratio: f64,
    reachable: bool,
    scale: u32,
    probe_bytes: usize,
}

/// Binärsuche der größten Luma-Skalierung, die auf den Probekacheln besteht.
/// `hint`: Ergebnis eines anderen Farbverhältnisses als Startwert.
fn search_ratio(
    src: &Source,
    crops: &[Probe],
    cfg: &Config,
    params: &(dyn Fn(u32, f64) -> EncodeParams + Sync),
    ratio: f64,
    hint: Option<u32>,
    cancel: &CancelToken,
) -> Result<RatioResult, Error> {
    // Hohe Qualität = kleine Skalierung.
    let floor = quality_to_scale(cfg.quality_max as f64);
    let ceil = quality_to_scale(cfg.quality_min as f64);
    let color = cfg.thresholds.color_p99 > 0.0;
    let test = |s: u32| -> Result<Probed, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let p = params(s, ratio);
        let rate = src.rate(&p, cfg.trellis)?;
        probe(crops, p, rate.as_ref(), color)
    };
    let unreachable = |bytes| RatioResult {
        ratio,
        reachable: false,
        scale: floor,
        probe_bytes: bytes,
    };
    // Klammer (good besteht, bad nicht) bestimmen. Mit Schätzwert: schmales
    // Fenster ±20 % prüfen und nur bei Bedarf erweitern – spart Probeschritte.
    let (mut good, mut good_bytes, mut bad);
    match hint.map(|h| ((h * 4 / 5).max(floor), (h * 5 / 4).min(ceil))) {
        Some((lo, hi)) if lo < hi => {
            let p_lo = test(lo)?;
            if p_lo.passes(cfg) {
                good = lo;
                good_bytes = p_lo.bytes;
                let p_hi = test(hi)?;
                if !p_hi.passes(cfg) {
                    bad = hi;
                } else if hi >= ceil {
                    return Ok(RatioResult {
                        ratio,
                        reachable: true,
                        scale: hi,
                        probe_bytes: p_hi.bytes,
                    });
                } else {
                    good = hi;
                    good_bytes = p_hi.bytes;
                    let p_ceil = test(ceil)?;
                    if p_ceil.passes(cfg) {
                        return Ok(RatioResult {
                            ratio,
                            reachable: true,
                            scale: ceil,
                            probe_bytes: p_ceil.bytes,
                        });
                    }
                    bad = ceil;
                }
            } else {
                let p_floor = test(floor)?;
                if !p_floor.passes(cfg) {
                    return Ok(unreachable(p_floor.bytes));
                }
                good = floor;
                good_bytes = p_floor.bytes;
                bad = lo;
            }
        }
        _ => {
            let first = test(floor)?;
            if !first.passes(cfg) {
                return Ok(unreachable(first.bytes));
            }
            good = floor;
            good_bytes = first.bytes;
            let low = test(ceil)?;
            if low.passes(cfg) {
                return Ok(RatioResult {
                    ratio,
                    reachable: true,
                    scale: ceil,
                    probe_bytes: low.bytes,
                });
            }
            bad = ceil;
        }
    }
    // Binärsuche auf ganzen Promille: good besteht, bad nicht.
    while bad - good > 1 {
        let mid = good + (bad - good) / 2;
        let m = test(mid)?;
        if m.passes(cfg) {
            good = mid;
            good_bytes = m.bytes;
        } else {
            bad = mid;
        }
    }
    Ok(RatioResult {
        ratio,
        reachable: true,
        scale: good,
        probe_bytes: good_bytes,
    })
}

/// Sucht für eine Abtastung den kleinsten gültigen Kandidaten. Für jedes
/// Chroma-Verhältnis aus `cfg.chroma_ratios` wird die Luma-Skalierung
/// gesucht; gewählt wird das Verhältnis mit den kleinsten Probekacheln.
/// Verfehlt selbst die höchste erlaubte Qualität die Schwellen, wird diese
/// geliefert (`meets_target = false`).
///
/// `restore_chroma`: Die Eingabe war ein JPEG mit derselben Unterabtastung –
/// dessen Farbebenen werden zurückgewonnen statt erneut weichgezeichnet.
/// `coefs`: Koeffizienten des Eingabe-JPEGs (gleiche Abtastung wie
/// `sampling`); dann wird neu quantisiert statt aus Pixeln kodiert.
pub fn search(
    img: &Image8,
    cfg: &Config,
    sampling: Sampling,
    restore_chroma: bool,
    coefs: Option<CoefImage>,
    cancel: &CancelToken,
) -> Result<Candidate, Error> {
    let src = match coefs {
        Some(c) => Source::Coefs(Box::new(c)),
        None => {
            let pixels = if img.channels == 3 {
                to_ycbcr(img, sampling, restore_chroma)
            } else {
                img.clone()
            };
            if cfg.trellis > 0.0 {
                // Trellis braucht die ungerundeten DCT-Werte: einmal selbst
                // transformieren, danach wie bei JPEG-Eingaben (M4d).
                Source::Coefs(Box::new(fdct::forward(&pixels, sampling)))
            } else {
                Source::Pixels(pixels)
            }
        }
    };
    let all = tile_grid(img.width, img.height, cfg.thresholds.tile_size as usize);
    let t = &cfg.thresholds;
    let bonus_all: Vec<f64> = all.par_iter().map(|&r| t.bonus(texture(img, r))).collect();
    let picked = select_tiles(img, &all, PROBE_TILES);
    let crops: Vec<Probe> = picked
        .par_iter()
        .map(|&r| make_probe(img, &src, r, t.bonus(texture(img, r))))
        .collect();
    // Graubilder haben keine Farbe: ein Verhältnis genügt.
    let ratios: Vec<f64> = if img.channels == 1 {
        vec![1.0]
    } else {
        cfg.chroma_ratios.clone()
    };
    let params = |scale_milli: u32, ratio: f64| EncodeParams {
        scale_milli,
        chroma_scale_milli: chroma_scale(scale_milli, ratio),
        tables: cfg.tables,
        sampling,
        progressive: false,
    };
    // Erst das Verhältnis nahe 1 über den ganzen Bereich suchen, dann die
    // übrigen parallel in einem schmalen Fenster um dessen Ergebnis.
    // Ausgewertet wird in fester Reihenfolge – deterministisch.
    let anchor = (0..ratios.len())
        .min_by(|&a, &b| (ratios[a] - 1.0).abs().total_cmp(&(ratios[b] - 1.0).abs()))
        .unwrap_or(0);
    let first = search_ratio(&src, &crops, cfg, &params, ratios[anchor], None, cancel)?;
    let hint = first.reachable.then_some(first.scale);
    let mut others: Vec<Option<Result<RatioResult, Error>>> = ratios
        .par_iter()
        .enumerate()
        .map(|(k, &ratio)| {
            (k != anchor).then(|| search_ratio(&src, &crops, cfg, &params, ratio, hint, cancel))
        })
        .collect();
    others[anchor] = Some(Ok(first));
    let results: Vec<Result<RatioResult, Error>> = others.into_iter().flatten().collect();
    let mut best: Option<RatioResult> = None;
    for r in results {
        let r = r?;
        let better = match &best {
            None => true,
            Some(b) => {
                (r.reachable, std::cmp::Reverse(r.probe_bytes))
                    > (b.reachable, std::cmp::Reverse(b.probe_bytes))
            }
        };
        if better {
            best = Some(r);
        }
    }
    let Some(chosen) = best else {
        return Err(Error::InvalidConfig("chroma_ratios is empty".into()));
    };
    let ratio = chosen.ratio;

    // Vollkodierung und Prüfung aller Kacheln
    let floor = quality_to_scale(cfg.quality_max as f64);
    let full = |scale: u32| -> Result<Candidate, Error> {
        let p = EncodeParams {
            progressive: cfg.progressive,
            ..params(scale, ratio)
        };
        let rate = src.rate(&p, cfg.trellis)?;
        let (bytes, coefs) = src.encode_keep(&p, rate.as_ref())?;
        let dec = decode(&bytes)?;
        // Wahrnehmungsmaß, Farbabweichung und PSNR gleichzeitig
        let (scores, (color, psnr)) = rayon::join(
            || tile_scores(img, &dec, &all),
            || {
                rayon::join(
                    || {
                        (cfg.thresholds.color_p99 > 0.0 || cfg.quality_report)
                            .then(|| color_diff(img, &dec))
                    },
                    || cfg.quality_report.then(|| psnr_y(img, &dec)),
                )
            },
        );
        let (raw, adjusted) = verdict_with_bonus(&scores, &bonus_all);
        Ok(Candidate {
            bytes,
            coefs,
            scale_milli: scale,
            chroma_scale_milli: p.chroma_scale_milli,
            sampling,
            verdict: raw,
            meets_target: passes(&adjusted, color.map_or(0.0, |c| c.p99), cfg),
            color: color.filter(|_| cfg.quality_report),
            psnr_y: psnr,
        })
    };
    let mut scale = chosen.scale;
    // zuletzt durchgefallene Skalierung (für die Feinsuche danach)
    let mut failed: Option<u32> = None;
    for _ in 0..=MAX_RETRIES {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let c = full(scale)?;
        if c.meets_target || scale <= floor {
            let Some(mut bad) = failed.filter(|_| c.meets_target) else {
                return Ok(c);
            };
            // Der 8-%-Schritt war womöglich zu groß: Mitte zwischen bestanden
            // und durchgefallen (höchstens zweimal) – kleinere Datei, gleiche
            // Schwellen.
            let mut good = c;
            for _ in 0..FINE_STEPS {
                let mid = good.scale_milli + (bad - good.scale_milli) / 2;
                if mid <= good.scale_milli || bad - good.scale_milli < 4 {
                    break;
                }
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let m = full(mid)?;
                if m.meets_target {
                    good = m;
                } else {
                    bad = mid;
                }
            }
            return Ok(good);
        }
        failed = Some(scale);
        scale = (scale * 92 / 100).max(floor);
    }
    // nach MAX_RETRIES: beste erlaubte Qualität
    full(floor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verlauf (Himmel) oben, helligkeitsverrauschte Textur unten.
    fn photo_like(w: usize, h: usize) -> Image8 {
        let mut s = 7u32;
        let mut d = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                if y < h / 2 {
                    d.extend_from_slice(&[(40 + x * 60 / w) as u8, (90 + y * 80 / h) as u8, 200]);
                } else {
                    s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let n = (s >> 27) as u8; // 0..31
                    let base = 90 + ((x / 7 + y / 5) % 9) as u8 * 6;
                    d.extend_from_slice(&[base + n, base - 10 + n, base - 30 + n]);
                }
            }
        }
        Image8::new(w, h, 3, d).unwrap()
    }

    /// Einfache Schwellen ohne Zuschlag und Farbwächter (Mechanik der Suche).
    fn plain_cfg() -> Config {
        let mut cfg = Config::default();
        cfg.thresholds.tile_size = 64;
        cfg.thresholds.global = 85.0;
        cfg.thresholds.tiles = 80.0;
        cfg.thresholds.smooth_bonus = 0.0;
        cfg.thresholds.color_p99 = 0.0;
        cfg.chroma_ratios = vec![1.0];
        cfg
    }

    #[test]
    fn search_meets_thresholds_and_stricter_means_bigger() {
        let img = photo_like(320, 256);
        let mut cfg = plain_cfg();
        let c = search(&img, &cfg, Sampling::S420, false, None, &CancelToken::new()).unwrap();
        assert!(c.meets_target);
        cfg.thresholds.global = 89.0;
        cfg.thresholds.tiles = 85.0;
        let strict = search(&img, &cfg, Sampling::S420, false, None, &CancelToken::new()).unwrap();
        assert!(strict.bytes.len() > c.bytes.len());
        assert!(strict.scale_milli < c.scale_milli);
    }

    #[test]
    fn color_guard_keeps_chroma_finer() {
        let img = photo_like(320, 256);
        let mut cfg = plain_cfg();
        cfg.chroma_ratios = vec![0.5, 0.75, 1.0];
        let free = search(&img, &cfg, Sampling::S420, false, None, &CancelToken::new()).unwrap();
        cfg.thresholds.color_p99 = 0.3;
        let guarded = search(&img, &cfg, Sampling::S420, false, None, &CancelToken::new()).unwrap();
        let dec = decode(&guarded.bytes).unwrap();
        if guarded.meets_target {
            assert!(tiu_compressed_jpg_metric::color_diff(&img, &dec).p99 <= 0.3);
        }
        assert!(guarded.chroma_scale_milli <= free.chroma_scale_milli);
    }

    #[test]
    fn deterministic() {
        let img = photo_like(200, 120);
        let mut cfg = Config::default();
        cfg.thresholds.tile_size = 64;
        let a = search(&img, &cfg, Sampling::S444, false, None, &CancelToken::new()).unwrap();
        let b = search(&img, &cfg, Sampling::S444, false, None, &CancelToken::new()).unwrap();
        assert_eq!(a.bytes, b.bytes);
    }

    #[test]
    fn probe_tiles_match_full_encode() {
        // Kachel einzeln kodiert = gleiche Pixel wie im ganzen Bild
        let img = photo_like(256, 128);
        let p = EncodeParams {
            scale_milli: 400,
            chroma_scale_milli: 400,
            tables: tiu_compressed_jpg_core::TableSet::Robidoux,
            sampling: Sampling::S420,
            progressive: false,
        };
        // Pixel als Quelle und – wie bei JPEG-Eingaben – Koeffizienten
        let ycc = to_ycbcr(&img, Sampling::S420, true);
        let camera = EncodeParams {
            scale_milli: 100,
            chroma_scale_milli: 100,
            ..p
        };
        let coefs =
            tiu_compressed_jpg_codec::coeff::decode(&encode_src(&ycc, &camera).unwrap()).unwrap();
        for src in [Source::Pixels(ycc), Source::Coefs(Box::new(coefs))] {
            let full = decode(&src.encode(&p, None).unwrap()).unwrap();
            let probe = make_probe(&img, &src, (128, 64, 64, 32), 0.0);
            let part = decode(&probe.enc.encode(&p, None).unwrap()).unwrap();
            let (x, y, w, h) = probe.inner;
            assert_eq!(full.crop(128, 64, 64, 32).data, part.crop(x, y, w, h).data);
        }
    }
}
