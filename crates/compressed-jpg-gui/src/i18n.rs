//! Sprache der Oberfläche: Englisch (Start) oder Deutsch, live umschaltbar
//! über die Flaggen-Knöpfe oben rechts (FRAMEWORK.md §6).
//! Herkunft: TIU Audio Ducker / Compressed PDF, `crates/*-gui/src/i18n.rs` (MIT OR Apache-2.0).

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// Startsprache ist immer Englisch.
    #[default]
    En,
    De,
}

impl Lang {
    /// Text in der gewählten Sprache – Reihenfolge immer (Deutsch, Englisch).
    pub fn t(self, de: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::De => de,
            Lang::En => en,
        }
    }

    /// Zahl mit Dezimalkomma (Deutsch) bzw. -punkt (Englisch).
    pub fn num(self, v: f64, decimals: usize) -> String {
        let s = format!("{v:.decimals$}");
        match self {
            Lang::De => s.replace('.', ","),
            Lang::En => s,
        }
    }
}

/// Anzeigename eines eingebauten Profils.
pub fn profile_label(l: Lang, key: &str) -> &'static str {
    match key {
        "lossless" => l.t(
            "Verlustfrei – pixelgenau, nur JPEGs neu verpacken",
            "Lossless – pixel-exact, repack JPEGs only",
        ),
        "best" => l.t(
            "Beste Qualität – unsichtbar auch bei 200 %",
            "Best quality – invisible even at 200 %",
        ),
        "standard" => l.t(
            "Standard – bei 100 % nicht unterscheidbar",
            "Standard – indistinguishable at 100 %",
        ),
        "small" => l.t(
            "Klein – Unterschiede nur im direkten Vergleich",
            "Small – differences only side by side",
        ),
        _ => l.t("Eigene Einstellungen", "Custom settings"),
    }
}
