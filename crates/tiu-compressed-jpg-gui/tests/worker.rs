//! Ende-zu-Ende in der Oberfläche: Bild ablegen (startet sofort), der
//! Arbeits-Thread komprimiert in den Unterordner „TIU Compressed JPG“, die Liste
//! zeigt Ersparnis, ΔE und PSNR, der Vergleich öffnet sich.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tiu_compressed_jpg_gui::app::{App, Status};

fn photo_png(dir: &std::path::Path) -> PathBuf {
    let (w, h) = (320u32, 240u32);
    let mut s = 5u32;
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = s >> 27;
            let v = (50 + x * 140 / w + y * 30 / h + n) as u8;
            px.extend_from_slice(&[v, v.saturating_sub(20), v.saturating_sub(45)]);
        }
    }
    let p = dir.join("foto.png");
    let f = std::fs::File::create(&p).unwrap();
    let mut enc = png::Encoder::new(f, w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
    p
}

#[test]
fn compress_in_background_and_show_quality() {
    let dir = std::env::temp_dir().join(format!("cjpg-gui-worker-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = photo_png(&dir);
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 1400.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| App::new_default());
    h.run_steps(2);
    // wie Ablegen ins Fenster oder aufs Icon: hinzufügen und sofort starten
    let ctx = h.ctx.clone();
    h.state_mut().add_and_start(&ctx, [input.clone()]);
    // Auf den Arbeits-Thread warten (höchstens 60 s)
    let start = std::time::Instant::now();
    loop {
        h.step();
        let finished = h
            .state()
            .entries
            .iter()
            .all(|e| matches!(e.status, Status::Done(_) | Status::Failed(_)));
        if finished && !h.state().running() {
            break;
        }
        assert!(start.elapsed().as_secs() < 60, "worker did not finish");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(2);
    match &h.state().entries[0].status {
        Status::Done(r) => {
            assert!(r.color.is_some() && r.psnr_y.is_some(), "{r:?}");
        }
        Status::Failed(e) => panic!("{e}"),
        _ => unreachable!(),
    }
    assert!(
        h.query_all_by_label_contains(" dB").next().is_some(),
        "PSNR column missing"
    );
    assert!(dir.join("TIU Compressed JPG").join("foto_c.jpg").exists());
    // Vergleich öffnen: Bilder laden im Hintergrund, dann Übersicht und Ausschnitte
    h.get_by_label("Compare").click();
    let start = std::time::Instant::now();
    while h.query_by_label("Overview").is_none() {
        h.step();
        assert!(start.elapsed().as_secs() < 30, "compare view did not load");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(2);
    assert!(h.query_all_by_label("Result").next().is_some());
    h.get_by_label("Difference ×8").click();
    h.run_steps(2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Abbrechen und mit „Resume cancelled“ fortsetzen.
#[test]
fn cancel_and_resume() {
    let dir = std::env::temp_dir().join(format!("cjpg-gui-resume-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = photo_png(&dir);
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 1400.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| App::new_default());
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().add_and_start(&ctx, [input.clone()]);
    h.state().cancel_run();
    let wait = |h: &mut Harness<'_, App>| {
        let start = std::time::Instant::now();
        while h.state().running() {
            h.step();
            assert!(start.elapsed().as_secs() < 60, "worker did not finish");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run_steps(2);
    };
    wait(&mut h);
    assert!(matches!(h.state().entries[0].status, Status::Cancelled));
    h.get_by_label("Resume cancelled").click();
    h.run_steps(1);
    wait(&mut h);
    assert!(matches!(h.state().entries[0].status, Status::Done(_)));
    // danach kein Fortsetzen-Knopf mehr
    assert!(h.query_by_label("Resume cancelled").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// PDF ablegen: Ordner mit einem Bild je Seite, Zeile zeigt die Seitenzahl.
#[test]
fn pdf_pages_in_background() {
    use tiu_compressed_jpg_io::pdf::testing::{TestPage, pdf};
    let dir = std::env::temp_dir().join(format!("cjpg-gui-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page = TestPage {
        width: 100,
        height: 60,
        content: "BT /F 16 Tf 8 20 Td (Test) Tj ET".into(),
        image: None,
    };
    let input = dir.join("brief.pdf");
    std::fs::write(&input, pdf(&[page.clone(), page])).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 1400.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| App::new_default());
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().add_and_start(&ctx, [input]);
    let start = std::time::Instant::now();
    loop {
        h.step();
        if matches!(
            h.state().entries[0].status,
            Status::Done(_) | Status::Failed(_)
        ) && !h.state().running()
        {
            break;
        }
        assert!(start.elapsed().as_secs() < 120, "worker did not finish");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.run_steps(2);
    assert!(
        h.query_all_by_label_contains("2 pages").next().is_some(),
        "page count missing"
    );
    let folder = dir.join("TIU Compressed JPG").join("brief");
    assert!(folder.join("brief_01.jpg").exists());
    assert!(folder.join("brief_02.jpg").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Ein eigenes Ergebnis noch einmal ablegen: Die Zeile warnt.
#[test]
fn own_result_shows_warning() {
    let dir = std::env::temp_dir().join(format!("cjpg-gui-again-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = photo_png(&dir);
    let mut h = Harness::builder()
        .with_size(egui::vec2(760.0, 1400.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| App::new_default());
    h.run_steps(2);
    let result = dir.join("TIU Compressed JPG").join("foto_c.jpg");
    for file in [input, result] {
        let ctx = h.ctx.clone();
        h.state_mut().add_and_start(&ctx, [file]);
        let start = std::time::Instant::now();
        loop {
            h.step();
            let done = h
                .state()
                .entries
                .iter()
                .all(|e| matches!(e.status, Status::Done(_) | Status::Failed(_)));
            if done && !h.state().running() {
                break;
            }
            assert!(start.elapsed().as_secs() < 60, "worker did not finish");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    h.run_steps(2);
    assert_eq!(
        h.query_all_by_label_contains("already compressed").count(),
        1
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
