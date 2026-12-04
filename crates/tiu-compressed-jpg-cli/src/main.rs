//! Kommandozeile `tiu-compressed-jpg`: Bilder komprimieren, Profile als TOML ausgeben.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use clap::{Parser, Subcommand};
use tiu_compressed_jpg_core::{CancelToken, Config};
use tiu_compressed_jpg_engine::{
    BatchEvent, DEFAULT_PROFILE, Engine, FileReport, Outcome, PROFILES,
};

#[derive(Parser)]
#[command(
    name = "tiu-compressed-jpg",
    version,
    about = "Smart perceptual JPEG optimization: smallest JPEG without visible loss, same pixel size."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compress images to “TIU Compressed JPG/<name>_c.jpg” in the folder of each original.
    /// PDFs become a folder “TIU Compressed JPG/<name>/” with one JPEG per page.
    Compress {
        /// Image or PDF files, or folders (searched recursively).
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Built-in profile.
        #[arg(short, long, default_value = DEFAULT_PROFILE, value_parser = PROFILES)]
        profile: String,
        /// Own configuration (TOML, see `dump-config`); overrides --profile.
        #[arg(short, long)]
        config: Option<PathBuf>,
        /// Output file, or page folder for a PDF (only with a single input).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Remove metadata except color profile and orientation.
        #[arg(long)]
        strip_metadata: bool,
        /// Skip the quality check (ΔE and PSNR of the result).
        #[arg(long)]
        no_quality_check: bool,
    },
    /// Print a built-in profile with all parameters as TOML.
    DumpConfig {
        #[arg(default_value = DEFAULT_PROFILE, value_parser = PROFILES)]
        profile: String,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

/// Eine Zeile je Datei (bei mehreren gleichzeitig in Abschlussreihenfolge).
fn print_report(input: &std::path::Path, r: &FileReport, secs: f64) {
    if let (
        Some(p),
        Outcome::Written {
            output,
            output_bytes,
        },
    ) = (r.pdf, &r.outcome)
    {
        let dpi = if p.dpi_max - p.dpi_min < 1.0 {
            format!("{:.0} dpi", p.dpi_max)
        } else {
            format!("{:.0}–{:.0} dpi", p.dpi_min, p.dpi_max)
        };
        let check = match (r.color, r.psnr_y) {
            (Some(c), Some(db)) => format!(", worst page ΔE99 {:.2}, PSNR-Y {db:.1} dB", c.p99),
            _ => String::new(),
        };
        println!(
            "{} -> {}: {} page(s) at {dpi}, {}{check}, {secs:.1} s",
            input.display(),
            output.display(),
            p.count,
            human(*output_bytes),
        );
        for w in &r.warnings {
            println!("  note: {w}");
        }
        return;
    }
    let mut parts: Vec<String> = Vec::new();
    match (r.quality, r.sampling, r.verdict) {
        (Some(q), Some(sm), Some(v)) => parts.push(format!(
            "q {q:.1} (color {:.1}), {sm}, SSIMULACRA2 mean {:.1} / p5 {:.1}",
            r.chroma_quality.unwrap_or(q),
            v.mean,
            v.p5
        )),
        (_, Some("lossless"), _) => parts.push("lossless re-pack".into()),
        _ => {}
    }
    if let (Some(c), Some(db)) = (r.color, r.psnr_y) {
        parts.push(format!(
            "ΔE99 {:.2} ({:?}), PSNR-Y {db:.1} dB ({:?})",
            c.p99,
            tiu_compressed_jpg_engine::rating::rate_color(c.p99),
            tiu_compressed_jpg_engine::rating::rate_psnr(db)
        ));
    }
    let details = parts.join(", ");
    match &r.outcome {
        Outcome::Written {
            output,
            output_bytes,
        } => println!(
            "{} -> {}: {} -> {} (-{:.0} %), {details}, {secs:.1} s",
            input.display(),
            output.display(),
            human(r.input_bytes),
            human(*output_bytes),
            100.0 * (1.0 - *output_bytes as f64 / r.input_bytes.max(1) as f64),
        ),
        Outcome::AlreadyOptimal => println!(
            "{}: already optimal, nothing written ({details})",
            input.display()
        ),
    }
    for w in &r.warnings {
        println!("  note: {w}");
    }
}

fn human(b: u64) -> String {
    if b >= 1 << 20 {
        format!("{:.2} MB", b as f64 / (1 << 20) as f64)
    } else {
        format!("{:.0} KB", b as f64 / 1024.0)
    }
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    match cli.cmd {
        Cmd::DumpConfig { profile } => {
            let cfg = tiu_compressed_jpg_engine::profile(&profile)?;
            print!("{}", toml::to_string(&cfg)?);
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Compress {
            inputs,
            profile,
            config,
            output,
            strip_metadata,
            no_quality_check,
        } => {
            let mut cfg: Config = match config {
                Some(p) => {
                    let text = std::fs::read_to_string(&p)
                        .with_context(|| format!("reading {}", p.display()))?;
                    tiu_compressed_jpg_engine::parse_config(&text)?
                }
                None => tiu_compressed_jpg_engine::profile(&profile)?,
            };
            cfg.strip_metadata |= strip_metadata;
            if no_quality_check {
                cfg.quality_report = false;
            }
            let files = tiu_compressed_jpg_io::expand_inputs(inputs);
            if files.is_empty() {
                anyhow::bail!("no supported images or PDFs found");
            }
            if output.is_some() && files.len() > 1 {
                anyhow::bail!("--output needs exactly one input file");
            }
            let engine = Engine::new(cfg)?;
            let cancel = CancelToken::new();
            let outputs = match &output {
                Some(o) => vec![o.clone()],
                None => tiu_compressed_jpg_io::compressed_paths(&files),
            };
            let jobs: Vec<(PathBuf, PathBuf)> = files.iter().cloned().zip(outputs).collect();
            let failed = std::sync::atomic::AtomicUsize::new(0);
            let started: Vec<std::sync::Mutex<Option<std::time::Instant>>> =
                jobs.iter().map(|_| std::sync::Mutex::new(None)).collect();
            engine.compress_many(&jobs, &cancel, &|ev| match ev {
                BatchEvent::Started(i) => {
                    if let Ok(mut t) = started[i].lock() {
                        *t = Some(std::time::Instant::now());
                    }
                }
                BatchEvent::Page(..) => {}
                BatchEvent::Finished(i, r) => {
                    let secs = started[i]
                        .lock()
                        .ok()
                        .and_then(|t| *t)
                        .map_or(0.0, |t| t.elapsed().as_secs_f64());
                    let input = &jobs[i].0;
                    match r {
                        Ok(r) => print_report(input, &r, secs),
                        Err(e) => {
                            failed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            eprintln!("{}: {e}", input.display());
                        }
                    }
                }
            });
            let failed = failed.into_inner();
            Ok(if failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
    }
}
