//! Ausgabe: Metadaten der Eingabe in das neu kodierte JPEG einsetzen und die
//! Datei sicher schreiben (Ordner anlegen, `*.part`, dann umbenennen; nie
//! überschreiben).

use std::io::Write;
use std::path::{Path, PathBuf};

use tiu_compressed_jpg_core::{AppSegment, Error, Metadata};

use crate::{exif, jpeg_markers};

fn push_segment(out: &mut Vec<u8>, marker: u8, data: &[u8]) {
    // Ein Segment fasst höchstens 65 533 Nutzbytes.
    let len = data.len().min(65_533);
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((len + 2) as u16).to_be_bytes());
    out.extend_from_slice(&data[..len]);
}

/// ICC-Profil als APP2-Segmente („ICC_PROFILE“, ggf. in Teilen).
fn icc_segments(icc: &[u8]) -> Vec<AppSegment> {
    const CHUNK: usize = 65_519; // 65 533 − 14 Bytes Kopf
    let chunks: Vec<&[u8]> = icc.chunks(CHUNK).collect();
    let n = chunks.len().min(255);
    chunks
        .iter()
        .take(n)
        .enumerate()
        .map(|(k, c)| {
            let mut data = b"ICC_PROFILE\0".to_vec();
            data.extend_from_slice(&[(k + 1) as u8, n as u8]);
            data.extend_from_slice(c);
            AppSegment { marker: 0xE2, data }
        })
        .collect()
}

/// Kommentar (COM), den jedes verlustbehaftet erzeugte Ergebnis trägt – daran
/// wird ein erneutes Komprimieren erkannt.
const LOSSY_MARK: &[u8] = b"TIU Compressed JPG (lossy)";

fn is_mark(s: &AppSegment) -> bool {
    s.marker == 0xFE && s.data == LOSSY_MARK
}

/// Stammt das Bild aus einer verlustbehafteten Kompression dieses Programms?
pub fn is_marked(meta: &Metadata) -> bool {
    meta.segments.iter().any(is_mark)
}

/// Kennung ergänzen (nur einmal).
pub fn mark(meta: &mut Metadata) {
    if !is_marked(meta) {
        meta.segments.push(AppSegment {
            marker: 0xFE,
            data: LOSSY_MARK.to_vec(),
        });
    }
}

/// Segmente, die in die Ausgabe kommen.
fn output_segments(meta: &Metadata, strip: bool) -> Vec<AppSegment> {
    let mut segs: Vec<AppSegment> = if strip {
        // Nur Farbprofil (und unten die Ausrichtung) behalten – und ein
        // Adobe-Segment (APP14), falls vorhanden: es legt beim verlustfreien
        // Neuverpacken fest, wie die Farbkanäle zu deuten sind.
        meta.segments
            .iter()
            .filter(|s| jpeg_markers::is_icc(s) || s.marker == 0xEE || is_mark(s))
            .cloned()
            .collect()
    } else {
        meta.segments.clone()
    };
    let has_exif = segs.iter().any(jpeg_markers::is_exif);
    if !has_exif {
        let exif_tiff = match (strip, &meta.exif, meta.orientation) {
            (false, Some(e), _) => Some(e.clone()),
            (_, _, Some(o)) if o != 1 => Some(exif::minimal_with_orientation(o)),
            _ => None,
        };
        if let Some(t) = exif_tiff {
            let mut data = b"Exif\0\0".to_vec();
            data.extend_from_slice(&t);
            segs.insert(0, AppSegment { marker: 0xE1, data });
        }
    }
    if !segs.iter().any(jpeg_markers::is_icc)
        && let Some(icc) = &meta.icc
    {
        segs.extend(icc_segments(icc));
    }
    segs
}

/// Setzt die Metadaten in ein frisch kodiertes JPEG ein. Die eigenen
/// APP-Segmente des Kodierers (JFIF) werden ersetzt, wenn die Eingabe
/// EXIF oder JFIF mitbringt; sonst bleibt das JFIF-Segment des Kodierers.
pub fn with_metadata(encoded: &[u8], meta: &Metadata, strip: bool) -> Result<Vec<u8>, Error> {
    let bad = || Error::Unsupported("encoder produced an invalid JPEG".into());
    if encoded.get(0..2) != Some(&[0xFF, 0xD8]) {
        return Err(bad());
    }
    let segs = output_segments(meta, strip);
    // Eigene APPn-Segmente des Kodierers überspringen
    let mut i = 2;
    let mut encoder_app = Vec::new();
    while let (Some(&0xFF), Some(&m)) = (encoded.get(i), encoded.get(i + 1)) {
        if !(0xE0..=0xEF).contains(&m) {
            break;
        }
        let len = ((*encoded.get(i + 2).ok_or_else(bad)? as usize) << 8)
            | *encoded.get(i + 3).ok_or_else(bad)? as usize;
        encoder_app.push(encoded.get(i..i + 2 + len).ok_or_else(bad)?);
        i += 2 + len;
    }
    let mut out =
        Vec::with_capacity(encoded.len() + segs.iter().map(|s| s.data.len() + 4).sum::<usize>());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let has_header = segs
        .iter()
        .any(|s| jpeg_markers::is_exif(s) || (s.marker == 0xE0 && s.data.starts_with(b"JFIF\0")));
    if !has_header {
        for a in &encoder_app {
            out.extend_from_slice(a);
        }
    }
    for s in &segs {
        push_segment(&mut out, s.marker, &s.data);
    }
    out.extend_from_slice(&encoded[i..]);
    Ok(out)
}

/// Schreibt `bytes` nach `path`: erst `*.part`, dann umbenennen. Eine
/// vorhandene Zieldatei wird nie überschrieben.
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    if path.exists() {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{} already exists", path.display()),
        )));
    }
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    let r = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&part, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    r.map_err(Error::Io)
}

/// Neuer Ordner für die Seiten einer PDF: Die Bilder entstehen in einem
/// `*.part`-Ordner, der erst am Ende umbenannt wird – bei Abbruch oder Fehler
/// bleibt nichts Halbes zurück. Ein vorhandenes Ziel wird nie überschrieben.
pub struct PageFolder {
    target: PathBuf,
    part: PathBuf,
    done: bool,
}

impl PageFolder {
    pub fn create(target: &Path) -> Result<Self, Error> {
        if target.exists() {
            return Err(exists(target));
        }
        let mut name = target.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.part", std::process::id()));
        let part = target.with_file_name(name);
        if let Some(dir) = part.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::create_dir(&part)?;
        Ok(PageFolder {
            target: target.to_path_buf(),
            part,
            done: false,
        })
    }

    /// Datei in den Ordner schreiben.
    pub fn add(&self, name: &std::ffi::OsStr, data: &[u8]) -> Result<(), Error> {
        std::fs::write(self.part.join(name), data)?;
        Ok(())
    }

    /// Ordner an sein Ziel schieben.
    pub fn commit(mut self) -> Result<(), Error> {
        if self.target.exists() {
            return Err(exists(&self.target));
        }
        std::fs::rename(&self.part, &self.target)?;
        self.done = true;
        Ok(())
    }
}

impl Drop for PageFolder {
    fn drop(&mut self) {
        if !self.done {
            // Nur der selbst angelegte Arbeitsordner
            let _ = std::fs::remove_dir_all(&self.part);
        }
    }
}

fn exists(target: &Path) -> Error {
    Error::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        format!("{} already exists", target.display()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_survives_stripping_and_is_set_once() {
        let mut meta = Metadata::default();
        assert!(!is_marked(&meta));
        mark(&mut meta);
        mark(&mut meta);
        assert_eq!(meta.segments.len(), 1);
        let jpeg = with_metadata(&[0xFF, 0xD8, 0xFF, 0xD9], &meta, true).unwrap();
        assert!(jpeg.windows(LOSSY_MARK.len()).any(|w| w == LOSSY_MARK));
    }

    fn fake_jpeg() -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        push_segment(&mut v, 0xE0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0");
        v.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x02, 0xFF, 0xD9]);
        v
    }

    #[test]
    fn exif_replaces_encoder_jfif() {
        let meta = Metadata {
            segments: vec![
                AppSegment {
                    marker: 0xE1,
                    data: b"Exif\0\0MM".to_vec(),
                },
                AppSegment {
                    marker: 0xE2,
                    data: b"ICC_PROFILE\0\x01\x01abc".to_vec(),
                },
            ],
            ..Metadata::default()
        };
        let out = with_metadata(&fake_jpeg(), &meta, false).unwrap();
        assert!(!out.windows(4).any(|w| w == b"JFIF"));
        assert!(out.windows(4).any(|w| w == b"Exif"));
        assert!(out.ends_with(&[0xFF, 0xDB, 0x00, 0x02, 0xFF, 0xD9]));
    }

    #[test]
    fn strip_keeps_icc_and_orientation_only() {
        let meta = Metadata {
            segments: vec![
                AppSegment {
                    marker: 0xE1,
                    data: b"Exif\0\0secret".to_vec(),
                },
                AppSegment {
                    marker: 0xE2,
                    data: b"ICC_PROFILE\0\x01\x01abc".to_vec(),
                },
                AppSegment {
                    marker: 0xFE,
                    data: b"comment".to_vec(),
                },
            ],
            orientation: Some(6),
            ..Metadata::default()
        };
        let out = with_metadata(&fake_jpeg(), &meta, true).unwrap();
        assert!(!out.windows(6).any(|w| w == b"secret"));
        assert!(!out.windows(7).any(|w| w == b"comment"));
        assert!(out.windows(11).any(|w| w == b"ICC_PROFILE"));
        let exif_at = out.windows(6).position(|w| w == b"Exif\0\0").unwrap();
        assert_eq!(exif::orientation(&out[exif_at + 6..]), Some(6));
    }

    #[test]
    fn icc_from_png_is_written_and_jfif_kept() {
        let meta = Metadata {
            icc: Some(vec![7; 70_000]),
            ..Metadata::default()
        };
        let out = with_metadata(&fake_jpeg(), &meta, false).unwrap();
        assert!(out.windows(4).any(|w| w == b"JFIF"));
        assert_eq!(out.windows(12).filter(|w| w == b"ICC_PROFILE\0").count(), 2);
    }

    #[test]
    fn write_new_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("cjpg-write-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("neu").join("a.jpg");
        write_new(&p, b"one").unwrap();
        assert!(write_new(&p, b"two").is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"one");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
