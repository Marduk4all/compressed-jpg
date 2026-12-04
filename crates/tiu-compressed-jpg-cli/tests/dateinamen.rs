//! Ende-zu-Ende über das Programm: Dateinamen mit Sonderzeichen, lange Pfade,
//! einzelne Dateien und ganze Ordner. Läuft in der CI auch unter Windows.
#![allow(clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// 24-Bit-BMP (synthetisch), das sich sicher deutlich verkleinern lässt.
fn bmp(w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut d = Vec::with_capacity(size as usize);
    d.extend_from_slice(b"BM");
    for v in [size, 0, 54, 40, w, h] {
        d.extend_from_slice(&v.to_le_bytes());
    }
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&24u16.to_le_bytes());
    for v in [0u32, row * h, 2835, 2835, 0, 0] {
        d.extend_from_slice(&v.to_le_bytes());
    }
    for y in 0..h {
        let start = d.len();
        for x in 0..w {
            d.extend_from_slice(&[(x * 2) as u8, (y * 2) as u8, (x + y) as u8]);
        }
        d.resize(start + row as usize, 0);
    }
    d
}

const NAMES: [&str; 12] = [
    "Müller Straße.bmp",
    "ÄÖÜ äöü ß.bmp",
    "Foto #1 100% [neu].bmp",
    "Komma, Semikolon; Apostroph's & Co.bmp",
    "(Klammern) {geschweift} =+@!$~^`.bmp",
    "doppelt..punkt .bmp",
    "naïve café – Gedankenstrich „Zitat“.bmp",
    "zerlegt a\u{308} o\u{308}.bmp",
    "東京 Ελληνικά Привет.bmp",
    "Emoji 📷🏍.bmp",
    "GROSS.BMP",
    "-beginnt mit Minus.bmp",
];

fn tempdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cjpg-namen-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn run(args: &[&std::ffi::OsStr]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_tiu-compressed-jpg"))
        .arg("compress")
        .args(args)
        .output()
        .expect("start");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.success(), text)
}

fn result_of(input: &Path) -> PathBuf {
    let stem = input.file_stem().expect("stem").to_string_lossy();
    input
        .parent()
        .expect("parent")
        .join("TIU Compressed JPG")
        .join(format!("{stem}_c.jpg"))
}

fn assert_result(input: &Path, log: &str) {
    let out = result_of(input);
    let d = std::fs::read(&out).unwrap_or_else(|e| panic!("{}: {e}\n{log}", out.display()));
    assert_eq!(&d[..2], &[0xFF, 0xD8], "{}", out.display());
}

#[test]
fn special_names_as_single_files_and_as_folder() {
    let root = tempdir("einzeln");
    let dir = root.join("Ordner Ümlaut & (Klammern) 東京");
    std::fs::create_dir_all(&dir).expect("dir");
    let files: Vec<PathBuf> = NAMES.iter().map(|n| dir.join(n)).collect();
    for f in &files {
        std::fs::write(f, bmp(96, 64)).expect("write");
    }
    // einzeln übergeben (wie Dateien auf das Programm ziehen)
    let args: Vec<&std::ffi::OsStr> = files.iter().map(|f| f.as_os_str()).collect();
    let (ok, log) = run(&args);
    assert!(ok, "{log}");
    for f in &files {
        assert_result(f, &log);
    }
    // als Ordner übergeben, in frischem Verzeichnis
    std::fs::remove_dir_all(dir.join("TIU Compressed JPG")).expect("clean");
    let (ok, log) = run(&[dir.as_os_str()]);
    assert!(ok, "{log}");
    for f in &files {
        assert_result(f, &log);
    }
    std::fs::remove_dir_all(&root).expect("clean");
}

#[test]
fn long_paths_beyond_260_characters() {
    let root = tempdir("lang");
    let mut dir = root.clone();
    for k in 0..4 {
        dir.push(format!(
            "sehr langer Ordnername mit Ümlauten Nummer {k} {}",
            "x".repeat(30)
        ));
    }
    std::fs::create_dir_all(&dir).expect("dir");
    let f = dir.join(format!("{}.bmp", "Bild ä ".repeat(15)));
    assert!(f.as_os_str().len() > 300);
    std::fs::write(&f, bmp(96, 64)).expect("write");
    let (ok, log) = run(&[f.as_os_str()]);
    assert!(ok, "{log}");
    assert_result(&f, &log);
    std::fs::remove_dir_all(&root).expect("clean");
}
