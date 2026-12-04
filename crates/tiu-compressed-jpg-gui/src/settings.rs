//! Gespeicherte Einstellungen der Oberfläche (FRAMEWORK.md §2):
//! `<Konfig-Ordner>/tiu-compressed-jpg/settings.toml`.
//!
//! Gespeichert werden Sprache, Profilname und die Schalter. Die Profilwerte
//! selbst nur, wenn sie in den Feineinstellungen angepasst wurden – sonst
//! kommen sie beim Start frisch aus dem eingebauten Profil, damit neue
//! Programmversionen ihre abgestimmten Werte auch wirklich nutzen.
//! Herkunft des Pfad-Schemas: Compressed PDF, `crates/compressed-pdf-gui/src/settings.rs`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tiu_compressed_jpg_core::Config;

use crate::i18n::Lang;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// "en" oder "de".
    pub lang: String,
    pub profile: String,
    pub strip_metadata: bool,
    pub quality_report: bool,
    /// Vollständige Werte nur bei angepassten Feineinstellungen.
    #[serde(default)]
    pub custom: Option<Config>,
}

/// macOS `~/Library/Application Support`, Windows `%APPDATA%`, Linux
/// `$XDG_CONFIG_HOME` bzw. `~/.config` – jeweils `tiu-compressed-jpg/settings.toml`.
pub fn settings_path() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("tiu-compressed-jpg").join("settings.toml"))
}

/// Gespeicherten Zustand in Sprache und Konfiguration umsetzen.
pub fn apply(saved: &Saved) -> (Lang, Config, bool) {
    let lang = if saved.lang == "de" {
        Lang::De
    } else {
        Lang::En
    };
    let builtin = tiu_compressed_jpg_engine::profile(&saved.profile).ok();
    let (mut cfg, custom) = match &saved.custom {
        // Nur durch Rundung vom Profil abweichend → wie das Profil behandeln
        Some(c) if builtin.as_ref().is_some_and(|b| same_values(c, b)) => {
            (builtin.clone().unwrap_or_default(), false)
        }
        Some(c) if c.validate().is_ok() => (c.clone(), true),
        _ => (
            tiu_compressed_jpg_engine::profile(&saved.profile)
                .or_else(|_| {
                    tiu_compressed_jpg_engine::profile(tiu_compressed_jpg_engine::DEFAULT_PROFILE)
                })
                .unwrap_or_default(),
            false,
        ),
    };
    cfg.strip_metadata = saved.strip_metadata;
    cfg.quality_report = saved.quality_report;
    (lang, cfg, custom)
}

/// Gleiche Werte bis auf Gleitkomma-Rundung (und die Schalter, die getrennt
/// gespeichert werden)?
fn same_values(a: &Config, b: &Config) -> bool {
    let close = |x: f64, y: f64| (x - y).abs() < 1e-6;
    let (ta, tb) = (&a.thresholds, &b.thresholds);
    close(ta.global, tb.global)
        && close(ta.tiles, tb.tiles)
        && ta.tile_size == tb.tile_size
        && close(ta.smooth_bonus, tb.smooth_bonus)
        && close(ta.smooth_texture, tb.smooth_texture)
        && close(ta.rough_texture, tb.rough_texture)
        && close(ta.color_p99, tb.color_p99)
        && close(a.min_saving_percent, b.min_saving_percent)
        && a.lossless == b.lossless
        && a.quality_min == b.quality_min
        && a.quality_max == b.quality_max
        && a.subsampling == b.subsampling
        && a.progressive == b.progressive
        && a.tables == b.tables
        && a.chroma_ratios == b.chroma_ratios
        && a.parallel_files == b.parallel_files
        && a.threads == b.threads
        && close(a.trellis, b.trellis)
}

/// Zustand zum Speichern.
pub fn capture(lang: Lang, cfg: &Config, custom: bool) -> Saved {
    Saved {
        lang: match lang {
            Lang::De => "de".into(),
            Lang::En => "en".into(),
        },
        profile: cfg
            .profile
            .clone()
            .unwrap_or_else(|| tiu_compressed_jpg_engine::DEFAULT_PROFILE.into()),
        strip_metadata: cfg.strip_metadata,
        quality_report: cfg.quality_report,
        custom: custom.then(|| cfg.clone()),
    }
}

pub fn load() -> Option<Saved> {
    let text = std::fs::read_to_string(settings_path()?).ok()?;
    toml::from_str(&text).ok()
}

pub fn save(saved: &Saved) -> Result<(), String> {
    let p = settings_path().ok_or("no configuration directory")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = toml::to_string(saved).map_err(|e| e.to_string())?;
    // erst in eine Hilfsdatei, dann umbenennen: nie eine halbe Datei
    let tmp = p.with_extension("toml.part");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_plain_and_custom() {
        let mut cfg = tiu_compressed_jpg_engine::profile("small").unwrap();
        cfg.strip_metadata = true;
        let s = capture(Lang::De, &cfg, false);
        let text = toml::to_string(&s).unwrap();
        let back: Saved = toml::from_str(&text).unwrap();
        let (lang, c, custom) = apply(&back);
        assert_eq!(lang, Lang::De);
        assert!(!custom && c.strip_metadata);
        assert_eq!(c.profile.as_deref(), Some("small"));

        cfg.thresholds.global = 77.0;
        let s = capture(Lang::En, &cfg, true);
        let back: Saved = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        let (_, c, custom) = apply(&back);
        assert!(custom);
        assert_eq!(c.thresholds.global, 77.0);
    }

    #[test]
    fn rounding_noise_is_not_a_custom_setting() {
        let mut cfg = tiu_compressed_jpg_engine::profile("standard").unwrap();
        cfg.thresholds.color_p99 = 1.2000000000000002;
        let s = capture(Lang::En, &cfg, true);
        let (_, c, custom) = apply(&s);
        assert!(!custom);
        assert_eq!(c.thresholds.color_p99, 1.2);
    }

    #[test]
    fn unknown_profile_falls_back_to_default() {
        let s = Saved {
            lang: "xx".into(),
            profile: "gibt-es-nicht".into(),
            strip_metadata: false,
            quality_report: true,
            custom: None,
        };
        let (lang, c, _) = apply(&s);
        assert_eq!(lang, Lang::En);
        assert_eq!(c.profile.as_deref(), Some("standard"));
    }
}
