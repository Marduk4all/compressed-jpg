//! Ergebnisliste: Die Spaltenbreiten müssen bei jeder Fenstergröße zur Ruhe
//! kommen – auch nach dem Verkleinern (kein Hin- und Herspringen).
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tiu_compressed_jpg_engine::{FileReport, Outcome};
use tiu_compressed_jpg_gui::app::{App, Entry, Status};
use tiu_compressed_jpg_metric::ColorDiff;

fn entry(name: &str, written: bool) -> Entry {
    let input = PathBuf::from(format!("/fotos/{name}"));
    let outcome = if written {
        Outcome::Written {
            output: input.with_extension("out.jpg"),
            output_bytes: 2_330_000,
        }
    } else {
        Outcome::AlreadyOptimal
    };
    Entry {
        input: input.clone(),
        status: Status::Done(Box::new(FileReport {
            input,
            input_bytes: 8_093_696,
            outcome,
            width: 10,
            height: 10,
            quality: None,
            chroma_quality: None,
            sampling: None,
            verdict: None,
            color: Some(ColorDiff {
                mean: 0.1,
                p99: 0.5,
                max: 0.9,
                over1: 0.0,
                over23: 0.0,
            }),
            psnr_y: Some(44.0),
            source_quality: None,
            pdf: None,
            recompressed: true,
            warnings: Vec::new(),
        })),
    }
}

#[test]
fn result_list_comes_to_rest_at_every_width() {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 1400.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| {
            let mut app = App::new_default();
            app.entries = vec![
                entry(
                    "ein_sehr_langer_dateiname_zum_testen_der_spaltenbreite_seite_03_c.jpg",
                    true,
                ),
                entry("kurz.jpg", false),
            ];
            app
        });
    h.run_steps(6);
    let mut moving = Vec::new();
    // schrittweise verkleinern und wieder vergrößern
    let widths = (480..=1100)
        .rev()
        .step_by(10)
        .chain((480..=1100).step_by(70));
    for width in widths {
        h.set_size(egui::vec2(width as f32, 1400.0));
        h.run_steps(8);
        let mut seen = Vec::new();
        for _ in 0..6 {
            h.step();
            let size = h.get_by_label("Size").rect();
            let legend = h.get_by_label("borderline").rect();
            seen.push((size.left().round() as i32, legend.top().round() as i32));
        }
        if seen.windows(2).any(|w| w[0] != w[1]) {
            moving.push((width, seen));
        }
    }
    assert!(moving.is_empty(), "layout keeps moving: {moving:?}");
}
