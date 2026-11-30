//! Screenshots der Oberfläche (Deutsch und Englisch), wie bei Compressed PDF.
//! Rendert die echte GUI ohne Fenster (egui_kittest + wgpu) und schreibt PNGs.
//! Herkunft: Compressed PDF, `crates/compressed-pdf-gui/examples/screenshots.rs` (MIT OR Apache-2.0).
//!
//! Aufruf: cargo run --release -p compressed-jpg-gui --example screenshots -- [Zielordner]
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use compressed_jpg_engine::{FileReport, Outcome};
use compressed_jpg_gui::app::{App, Entry, Status};
use compressed_jpg_gui::i18n::Lang;
use compressed_jpg_gui::theme;
use compressed_jpg_metric::{ColorDiff, Verdict};
use egui_kittest::Harness;

/// Optional: Vergleichsfenster mit echten Dateien (`CJPG_COMPARE=original,ergebnis`).
/// Nur für die Sichtprüfung – private Fotos gehören nicht nach docs/images.
fn compare_shot(out: &std::path::Path) {
    let Ok(v) = std::env::var("CJPG_COMPARE") else {
        return;
    };
    let Some((a, b)) = v.split_once(',') else {
        return;
    };
    let (a, b) = (PathBuf::from(a), PathBuf::from(b));
    for (lang, tag) in [(Lang::De, "de"), (Lang::En, "en")] {
        let (a, b) = (a.clone(), b.clone());
        let mut h = Harness::builder()
            .with_size([680.0, 620.0])
            .with_pixels_per_point(2.0)
            .wgpu()
            .with_accessibility_check(false)
            .build_eframe(move |cc| {
                cc.egui_ctx.set_visuals(theme::visuals());
                let mut app = App::new_default();
                app.lang = lang;
                app.compare.open(&cc.egui_ctx, a.clone(), b.clone());
                app
            });
        let start = std::time::Instant::now();
        while start.elapsed().as_secs() < 20 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let name = format!("gui-compare-{tag}.png");
        h.render().unwrap().save(out.join(&name)).unwrap();
        println!("{}", out.join(name).display());
    }
}

fn main() {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "docs/images".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    compare_shot(&out);
    for (lang, tag) in [(Lang::De, "de"), (Lang::En, "en")] {
        for with_results in [false, true] {
            let mut h = Harness::builder()
                .with_size([680.0, if with_results { 800.0 } else { 600.0 }])
                .with_pixels_per_point(2.0)
                .wgpu()
                .with_accessibility_check(false)
                .build_eframe(move |cc| {
                    cc.egui_ctx.set_visuals(theme::visuals());
                    let mut app = App::new_default();
                    app.lang = lang;
                    if with_results {
                        app.entries = demo_entries();
                    }
                    app
                });
            for _ in 0..4 {
                h.step();
            }
            let name = format!(
                "gui-{}-{tag}.png",
                if with_results { "result" } else { "start" }
            );
            h.render().unwrap().save(out.join(&name)).unwrap();
            println!("{}", out.join(name).display());
        }
    }
}

/// Beispielwerte zur Darstellung (angelehnt an echte Messungen, keine Fotos des Projekts).
fn demo_entries() -> Vec<Entry> {
    let rep = |name: &str, input: u64, out: Option<u64>, q: f64, de: f64, psnr: f64| {
        let path = PathBuf::from(format!("/photos/{name}"));
        Box::new(FileReport {
            input: path.clone(),
            input_bytes: input,
            outcome: match out {
                Some(o) => Outcome::Written {
                    output: path.with_file_name("Compressed JPG/x_c.jpg"),
                    output_bytes: o,
                },
                None => Outcome::AlreadyOptimal,
            },
            width: 6000,
            height: 4000,
            quality: Some(q),
            chroma_quality: Some(q),
            sampling: Some("4:2:2"),
            verdict: Some(Verdict {
                mean: 86.0,
                p5: 82.0,
                min: 79.0,
            }),
            color: Some(ColorDiff {
                mean: de / 4.0,
                p99: de,
                max: de * 1.8,
                over1: 0.5,
                over23: 0.0,
            }),
            psnr_y: Some(psnr),
            source_quality: Some(97),
            warnings: Vec::new(),
        })
    };
    let e = |n: &str, status: Status| Entry {
        input: PathBuf::from(format!("/photos/{n}")),
        status,
    };
    vec![
        e(
            "portrait.jpg",
            Status::Done(rep(
                "portrait.jpg",
                8_093_696,
                Some(2_330_000),
                92.0,
                0.48,
                48.3,
            )),
        ),
        e(
            "museum.jpg",
            Status::Done(rep(
                "museum.jpg",
                12_803_072,
                Some(5_400_000),
                81.3,
                1.11,
                36.7,
            )),
        ),
        e(
            "night-street.jpg",
            Status::Done(rep(
                "night-street.jpg",
                9_120_000,
                Some(3_100_000),
                80.1,
                1.9,
                33.4,
            )),
        ),
        e(
            "scan-red-stamp.png",
            Status::Done(rep(
                "scan-red-stamp.png",
                4_100_000,
                Some(610_000),
                70.0,
                2.9,
                31.0,
            )),
        ),
        e(
            "already-small.jpg",
            Status::Done(rep("already-small.jpg", 1_200_000, None, 98.0, 0.3, 45.0)),
        ),
        e("beach.jpg", Status::Running),
        e("mountains.tif", Status::Waiting),
    ]
}
