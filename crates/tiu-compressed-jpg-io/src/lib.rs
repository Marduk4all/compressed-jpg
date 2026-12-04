//! Ein- und Ausgabe: Bilder laden (JPEG, PNG, TIFF, WebP, GIF, BMP) und
//! PDF-Seiten rendern, Metadaten übernehmen, Ausgabepfad
//! `TIU Compressed JPG/<Name>_c.jpg` (PDF: Ordner `TIU Compressed JPG/<Name>/` mit
//! einem Bild je Seite) im Ordner des Originals, sicheres Schreiben.

use std::path::{Path, PathBuf};

pub mod decode;
pub mod exif;
pub mod jpeg_markers;
pub mod pdf;
mod pdf_jpeg;
pub mod write;

pub use decode::{Loaded, load, load_bytes};
pub use write::{PageFolder, is_marked, mark, with_metadata, write_new};

/// Dateiendungen, die als Eingabe angenommen werden (klein geschrieben).
pub const EXTENSIONS: [&str; 10] = [
    "jpg", "jpeg", "jpe", "png", "tif", "tiff", "webp", "gif", "bmp", "pdf",
];

/// Unterordner neben dem Original, in den die Ergebnisse geschrieben werden.
pub const OUTPUT_DIR: &str = "TIU Compressed JPG";

/// Anhang an den Dateinamen der Ergebnisse: `foto.png` → `foto_c.jpg`.
pub const SUFFIX: &str = "_c";

/// Hat die Datei eine unterstützte Endung?
pub fn supported(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Ist die Eingabe eine PDF (Ergebnis: ein Ordner mit einem Bild je Seite)?
pub fn is_pdf(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Liegt die Datei in einem Ergebnis-Ordner (`…/TIU Compressed JPG/…`)?
/// Solche Dateien sind eigene Ausgaben (für Bewertungswerkzeuge).
pub fn is_output(p: &Path) -> bool {
    let named = |d: Option<&Path>| {
        d.and_then(|d| d.file_name())
            .is_some_and(|n| n == OUTPUT_DIR)
    };
    // Seitenbilder liegen eine Ebene tiefer: `TIU Compressed JPG/<PDF>/…`.
    named(p.parent()) || (!is_pdf(p) && named(p.parent().and_then(Path::parent)))
}

fn output_candidate(input: &Path, n: u32) -> PathBuf {
    let dir = input.parent().unwrap_or(Path::new("")).join(OUTPUT_DIR);
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image".to_string());
    if is_pdf(input) {
        return if n == 1 {
            dir.join(stem)
        } else {
            dir.join(format!("{stem}-{n}"))
        };
    }
    if n == 1 {
        dir.join(format!("{stem}{SUFFIX}.jpg"))
    } else {
        dir.join(format!("{stem}{SUFFIX}-{n}.jpg"))
    }
}

/// Ausgabepfad: `ordner/foto.png` → `ordner/TIU Compressed JPG/foto_c.jpg`.
/// Bei PDFs der Seitenordner: `bericht.pdf` → `TIU Compressed JPG/bericht`.
/// Gibt es das Ziel schon, `foto_c-2.jpg` usw. – es wird nie überschrieben.
/// Der Unterordner wird erst beim Schreiben angelegt ([`write_new`]).
pub fn compressed_path(input: &Path) -> PathBuf {
    (1..)
        .map(|n| output_candidate(input, n))
        .find(|p| !p.exists())
        .unwrap_or_else(|| output_candidate(input, 1))
}

/// Ausgabepfade für einen ganzen Stapel: wie [`compressed_path`], aber auch
/// untereinander eindeutig (z. B. `foto.jpg` und `foto.png` im selben Ordner),
/// damit gleichzeitig bearbeitete Dateien sich nicht in die Quere kommen.
pub fn compressed_paths(inputs: &[PathBuf]) -> Vec<PathBuf> {
    let mut taken = std::collections::HashSet::new();
    inputs
        .iter()
        .map(|input| {
            (1..)
                .map(|n| output_candidate(input, n))
                .find(|p| !p.exists() && taken.insert(p.clone()))
                .unwrap_or_else(|| output_candidate(input, 1))
        })
        .collect()
}

/// Dateien und Ordner (rekursiv) zu einer sortierten Liste unterstützter
/// Eingaben auflösen. Beim Durchsuchen werden Ergebnis-Ordner übersprungen;
/// ausdrücklich übergebene Dateien und Ordner werden immer angenommen.
pub fn expand_inputs(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for p in entries {
            let hidden = p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if hidden {
                continue;
            }
            if p.is_dir() {
                // eigene Ergebnis-Ordner nicht erneut einlesen
                if p.file_name().is_some_and(|n| n != OUTPUT_DIR) {
                    walk(&p, out);
                }
            } else if supported(&p) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(&p, &mut out);
        } else if supported(&p) {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_names() {
        assert!(is_output(Path::new("a/TIU Compressed JPG/foto_c.jpg")));
        assert!(is_output(Path::new("TIU Compressed JPG/x.jpg")));
        assert!(!is_output(Path::new("a/foto_c.jpg")));
        assert!(!is_output(Path::new("foto.jpg")));
    }

    #[test]
    fn supported_extensions_ignore_case() {
        assert!(supported(Path::new("A.JPG")));
        assert!(supported(Path::new("b.WebP")));
        assert!(supported(Path::new("c.PDF")));
        assert!(!supported(Path::new("c.heic")));
        assert!(!supported(Path::new("noext")));
    }

    #[test]
    fn compressed_path_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("cjpg-io-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join(OUTPUT_DIR);
        let input = dir.join("foto.png");
        assert_eq!(compressed_path(&input), out.join("foto_c.jpg"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("foto_c.jpg"), b"x").unwrap();
        assert_eq!(compressed_path(&input), out.join("foto_c-2.jpg"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pdf_gets_its_own_folder() {
        let got = compressed_paths(&["x/a.pdf".into(), "x/a.PDF".into()]);
        assert_eq!(
            got,
            vec![
                Path::new("x").join(OUTPUT_DIR).join("a"),
                Path::new("x").join(OUTPUT_DIR).join("a-2"),
            ]
        );
        assert!(is_output(Path::new("x/TIU Compressed JPG/a/a_01.jpg")));
    }

    #[test]
    fn batch_paths_are_unique() {
        let dir = std::env::temp_dir().join(format!("cjpg-batch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join(OUTPUT_DIR);
        let got = compressed_paths(&[dir.join("a.jpg"), dir.join("a.png"), dir.join("b.tif")]);
        assert_eq!(
            got,
            vec![
                out.join("a_c.jpg"),
                out.join("a_c-2.jpg"),
                out.join("b_c.jpg")
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn expand_walks_folders_and_skips_outputs() {
        let dir = std::env::temp_dir().join(format!("cjpg-expand-{}", std::process::id()));
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        for f in ["b.jpg", "a.png", "notes.txt", ".hidden.jpg"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::write(sub.join("c.tif"), b"x").unwrap();
        // eigene Ergebnisse (auch in Unterordnern) werden übersprungen
        for d in [dir.join(OUTPUT_DIR), sub.join(OUTPUT_DIR)] {
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("a_c.jpg"), b"x").unwrap();
        }
        let got = expand_inputs([dir.clone()]);
        assert_eq!(
            got,
            vec![dir.join("a.png"), dir.join("b.jpg"), sub.join("c.tif")]
        );
        // ausdrücklich übergeben: auch ein Ergebnis wird angenommen
        let again = dir.join(OUTPUT_DIR).join("a_c.jpg");
        assert_eq!(expand_inputs([again.clone()]), vec![again]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
