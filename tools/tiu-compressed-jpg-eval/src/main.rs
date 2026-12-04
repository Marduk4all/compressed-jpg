//! Bewertungswerkzeug (nie ausgeliefert): komprimiert einen Korpus im Speicher,
//! vergleicht mit Referenz-Ergebnissen eines anderen Optimierers (`<name>.ref.jpg`) und schreibt
//! `results.json` + `report.md`; `ab` vergleicht zwei Läufe.
//!
//!   tiu-compressed-jpg-eval run corpus/private -p standard -o results/base [--matched] [--tiles] [--save-images]
//!   tiu-compressed-jpg-eval ab results/base results/neu

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use tiu_compressed_jpg_codec::{EncodeParams, Sampling, encode};
use tiu_compressed_jpg_core::{CancelToken, Image8};
use tiu_compressed_jpg_engine::{DEFAULT_PROFILE, Engine, PROFILES};
use tiu_compressed_jpg_metric::{Verdict, activity, texture, tile_grid, tile_scores};

#[derive(Parser)]
#[command(name = "tiu-compressed-jpg-eval")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compress every original in a folder and compare with the references.
    Run {
        dir: PathBuf,
        #[arg(short, long, default_value = DEFAULT_PROFILE, value_parser = PROFILES)]
        profile: String,
        /// Own configuration (TOML); overrides --profile.
        #[arg(short, long)]
        config: Option<PathBuf>,
        #[arg(short, long)]
        out: PathBuf,
        /// Also encode with our tables at exactly the reference file size.
        #[arg(long)]
        matched: bool,
        /// Write per-tile scores (CSV) for the masking analysis.
        #[arg(long)]
        tiles: bool,
        /// Keep our compressed files.
        #[arg(long)]
        save_images: bool,
    },
    /// Compare two runs.
    Ab { a: PathBuf, b: PathBuf },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Score {
    bytes: u64,
    mean: f64,
    p5: f64,
    min: f64,
    psnr_y: f64,
    /// Farbabweichung (CIEDE2000, 8×8-Blöcke): Mittel und 99-%-Quantil.
    #[serde(default)]
    de_mean: f64,
    #[serde(default)]
    de_p99: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    name: String,
    width: usize,
    height: usize,
    input_bytes: u64,
    /// Unser Ergebnis; `written = false` heißt „bereits optimal“ (Original bleibt).
    ours: Option<Score>,
    written: bool,
    quality: Option<f64>,
    #[serde(default)]
    chroma_quality: Option<f64>,
    seconds: f64,
    reference: Option<Score>,
    /// Unsere Kodierung bei der Dateigröße der Referenz.
    matched: Option<Score>,
    error: Option<String>,
}

fn psnr_y(a: &Image8, b: &Image8) -> f64 {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let y = |p: &[u8; 3]| 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
    let se: f64 = a
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .zip(b.data.as_chunks::<3>().0)
        .map(|(p, q)| (y(p) - y(q)).powi(2))
        .sum();
    let mse = se / (a.width * a.height) as f64;
    if mse == 0.0 {
        99.0
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}

fn score(
    orig: &Image8,
    bytes: &[u8],
    rects: &[(usize, usize, usize, usize)],
) -> Result<(Score, Vec<f64>)> {
    let img = tiu_compressed_jpg_io::load_bytes(bytes)?.image;
    anyhow::ensure!(
        (img.width, img.height) == (orig.width, orig.height),
        "pixel size changed"
    );
    let scores = tile_scores(orig, &img, rects);
    let v = Verdict::from_scores(&scores);
    let de = tiu_compressed_jpg_metric::color_diff(orig, &img);
    Ok((
        Score {
            bytes: bytes.len() as u64,
            mean: v.mean,
            p5: v.p5,
            min: v.min,
            psnr_y: psnr_y(orig, &img),
            de_mean: de.mean,
            de_p99: de.p99,
        },
        scores,
    ))
}

/// Unsere Kodierung mit höchstens `target` Bytes (inkl. Metadaten).
fn matched(
    loaded: &tiu_compressed_jpg_io::Loaded,
    cfg: &tiu_compressed_jpg_core::Config,
    target: u64,
) -> Result<Vec<u8>> {
    let sampling = loaded
        .jpeg
        .as_ref()
        .and_then(|j| Sampling::from_factors(*j.sampling.first()?, *j.sampling.get(1)?))
        .unwrap_or(Sampling::S420);
    let build = |s: u32| -> Result<Vec<u8>> {
        let p = EncodeParams {
            scale_milli: s,
            chroma_scale_milli: s,
            tables: cfg.tables,
            sampling,
            progressive: cfg.progressive,
        };
        Ok(tiu_compressed_jpg_io::with_metadata(
            &encode(&loaded.image, &p)?,
            &loaded.meta,
            false,
        )?)
    };
    let (mut lo, mut hi) = (10u32, 5000u32);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if build(mid)?.len() as u64 <= target {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    build(hi)
}

fn originals(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let n = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            tiu_compressed_jpg_io::supported(p)
                && !n.ends_with(".ref.jpg")
                && !tiu_compressed_jpg_io::is_output(p)
                && !n.starts_with('.')
        })
        .collect();
    v.sort();
    Ok(v)
}

fn reference(orig: &Path) -> Option<PathBuf> {
    let stem = orig.file_stem()?.to_string_lossy().into_owned();
    let p = orig.with_file_name(format!("{stem}.ref.jpg"));
    p.exists().then_some(p)
}

fn mb(b: u64) -> String {
    format!("{:.2}", b as f64 / 1_048_576.0)
}

fn run(args: Cmd) -> Result<()> {
    let Cmd::Run {
        dir,
        profile,
        config,
        out,
        matched: do_matched,
        tiles,
        save_images,
    } = args
    else {
        unreachable!()
    };
    let cfg = match config {
        Some(p) => tiu_compressed_jpg_engine::parse_config(&std::fs::read_to_string(&p)?)?,
        None => tiu_compressed_jpg_engine::profile(&profile)?,
    };
    std::fs::create_dir_all(&out)?;
    if save_images || tiles {
        std::fs::create_dir_all(out.join("images"))?;
    }
    let engine = Engine::new(cfg.clone())?;
    let cancel = CancelToken::new();
    let mut records = Vec::new();
    for input in originals(&dir)? {
        let name = input
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        eprint!("{name} … ");
        let t = Instant::now();
        let r = (|| -> Result<Record> {
            let loaded = tiu_compressed_jpg_io::load(&input)?;
            let rects = tile_grid(
                loaded.image.width,
                loaded.image.height,
                cfg.thresholds.tile_size as usize,
            );
            let (rep, bytes) = engine.compress_to_bytes(&input, &cancel)?;
            let seconds = t.elapsed().as_secs_f64();
            let mut csv_cols: Vec<Vec<f64>> =
                vec![rects.iter().map(|&r| activity(&loaded.image, r)).collect()];
            let ours = match &bytes {
                Some(b) => {
                    let (s, sc) = score(&loaded.image, b, &rects)?;
                    csv_cols.push(sc);
                    if save_images {
                        std::fs::write(out.join("images").join(format!("{name}.jpg")), b)?;
                    }
                    Some(s)
                }
                None => None,
            };
            let mut rf = None;
            let mut mt = None;
            if let Some(refp) = reference(&input) {
                let rb = std::fs::read(&refp)?;
                let (s, sc) = score(&loaded.image, &rb, &rects)?;
                csv_cols.push(sc);
                if do_matched {
                    let m = matched(&loaded, &cfg, s.bytes)?;
                    mt = Some(score(&loaded.image, &m, &rects)?.0);
                }
                rf = Some(s);
            }
            if tiles {
                let mut csv = String::from("x,y,w,h,activity,texture,ours,reference\n");
                for (k, r) in rects.iter().enumerate() {
                    let col = |c: usize| {
                        csv_cols
                            .get(c)
                            .map(|v| format!("{:.3}", v[k]))
                            .unwrap_or_default()
                    };
                    let _ = writeln!(
                        csv,
                        "{},{},{},{},{},{:.3},{},{}",
                        r.0,
                        r.1,
                        r.2,
                        r.3,
                        col(0),
                        texture(&loaded.image, *r),
                        col(1),
                        col(2)
                    );
                }
                std::fs::write(out.join("images").join(format!("{name}.tiles.csv")), csv)?;
            }
            Ok(Record {
                name: name.clone(),
                width: rep.width,
                height: rep.height,
                input_bytes: rep.input_bytes,
                written: bytes.is_some(),
                ours,
                quality: rep.quality,
                chroma_quality: rep.chroma_quality,
                seconds,
                reference: rf,
                matched: mt,
                error: None,
            })
        })();
        let rec = r.unwrap_or_else(|e| Record {
            name: name.clone(),
            width: 0,
            height: 0,
            input_bytes: 0,
            ours: None,
            written: false,
            quality: None,
            chroma_quality: None,
            seconds: 0.0,
            reference: None,
            matched: None,
            error: Some(format!("{e:#}")),
        });
        eprintln!("{:.1} s", t.elapsed().as_secs_f64());
        records.push(rec);
    }
    std::fs::write(
        out.join("results.json"),
        serde_json::to_string_pretty(&records)?,
    )?;
    let md = report(&records, &cfg);
    std::fs::write(out.join("report.md"), &md)?;
    print!("{md}");
    Ok(())
}

fn report(rs: &[Record], cfg: &tiu_compressed_jpg_core::Config) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "Profil {:?}, Schwellen Mittel ≥ {} / p5 ≥ {}, Tabellen {:?}\n",
        cfg.profile, cfg.thresholds.global, cfg.thresholds.tiles, cfg.tables
    );
    let _ = writeln!(
        s,
        "| Bild | Original MB | wir MB | q Luma/Chroma | Mittel / p5 | PSNR-Y | ΔE Ø / 99 % | Referenz MB | Mittel / p5 | PSNR-Y | ΔE Ø / 99 % | wir/Ref | gleiche Größe: Mittel / p5 / PSNR-Y |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let (mut so, mut sw, mut sj, mut sw_ref) = (0u64, 0u64, 0u64, 0u64);
    for r in rs {
        if let Some(e) = &r.error {
            let _ = writeln!(s, "| {} | Fehler: {e} |||||||||| ", r.name);
            continue;
        }
        let ours_b = r.ours.as_ref().map_or(r.input_bytes, |o| o.bytes);
        so += r.input_bytes;
        sw += ours_b;
        let o = r
            .ours
            .as_ref()
            .map_or("bereits optimal | – | –".into(), |o| {
                format!(
                    "{:.1} / {:.1} | {:.2} | {:.2} / {:.2}",
                    o.mean, o.p5, o.psnr_y, o.de_mean, o.de_p99
                )
            });
        let (j, ratio) = match &r.reference {
            Some(j) => {
                sj += j.bytes;
                sw_ref += ours_b;
                (
                    format!(
                        "{} | {:.1} / {:.1} | {:.2}",
                        mb(j.bytes),
                        j.mean,
                        j.p5,
                        j.psnr_y
                    ),
                    format!("{:.0} %", 100.0 * ours_b as f64 / j.bytes as f64),
                )
            }
            None => ("– | – | – | –".into(), "–".into()),
        };
        let m = r.matched.as_ref().map_or("–".into(), |m| {
            format!("{:.1} / {:.1} / {:.2}", m.mean, m.p5, m.psnr_y)
        });
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            r.name,
            mb(r.input_bytes),
            mb(ours_b),
            match (r.quality, r.chroma_quality) {
                (Some(q), Some(c)) => format!("{q:.1} / {c:.1}"),
                (Some(q), None) => format!("{q:.1}"),
                _ => "–".into(),
            },
            o,
            j,
            ratio,
            m
        );
    }
    let _ = writeln!(
        s,
        "\nSumme: Original {} MB → wir {} MB. Bilder mit Referenz: wir {} MB, Referenz {} MB ({:.0} %).",
        mb(so),
        mb(sw),
        mb(sw_ref),
        mb(sj),
        if sj > 0 {
            100.0 * sw_ref as f64 / sj as f64
        } else {
            0.0
        }
    );
    s
}

fn ab(a: &Path, b: &Path) -> Result<()> {
    let load = |p: &Path| -> Result<Vec<Record>> {
        Ok(serde_json::from_str(
            &std::fs::read_to_string(p.join("results.json"))
                .with_context(|| p.display().to_string())?,
        )?)
    };
    let (ra, rb) = (load(a)?, load(b)?);
    println!("| Bild | A MB | B MB | Δ | A Mittel/p5 | B Mittel/p5 |");
    println!("|---|---|---|---|---|---|");
    let (mut ta, mut tb) = (0u64, 0u64);
    for x in &ra {
        let Some(y) = rb.iter().find(|y| y.name == x.name) else {
            continue;
        };
        let ba = x.ours.as_ref().map_or(x.input_bytes, |o| o.bytes);
        let bb = y.ours.as_ref().map_or(y.input_bytes, |o| o.bytes);
        ta += ba;
        tb += bb;
        let q = |r: &Record| {
            r.ours
                .as_ref()
                .map_or("–".into(), |o| format!("{:.1} / {:.1}", o.mean, o.p5))
        };
        println!(
            "| {} | {} | {} | {:+.1} % | {} | {} |",
            x.name,
            mb(ba),
            mb(bb),
            100.0 * (bb as f64 / ba as f64 - 1.0),
            q(x),
            q(y)
        );
    }
    println!(
        "\nSumme A {} MB, B {} MB ({:+.1} %)",
        mb(ta),
        mb(tb),
        100.0 * (tb as f64 / ta.max(1) as f64 - 1.0)
    );
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        c @ Cmd::Run { .. } => run(c),
        Cmd::Ab { a, b } => ab(&a, &b),
    }
}
