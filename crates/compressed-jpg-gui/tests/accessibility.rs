//! Barrierefreiheit (FRAMEWORK.md §6): Jedes Bedienelement hat einen Namen für
//! Screenreader (AccessKit). egui_kittest prüft das bei jedem Schritt und bricht sonst ab.
//! Geprüft wird in beiden Sprachen.
//! Herkunft: Vorlage `Dokumentation/vorlagen/gui/accessibility-test.rs` (MIT OR Apache-2.0).

use compressed_jpg_gui::app::App;
use compressed_jpg_gui::i18n::Lang;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn harness(lang: Lang) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(760.0, 1200.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| {
            let mut app = App::new_default();
            app.lang = lang;
            app
        })
}

#[test]
fn every_control_has_an_accessible_name() {
    for lang in [Lang::En, Lang::De] {
        let mut h = harness(lang);
        h.run_steps(2);
        // Feineinstellungen aufklappen: auch dort braucht jedes Element einen Namen
        h.get_by_label(lang.t("Feineinstellungen", "Fine tuning"))
            .click();
        h.run_steps(2);
        for label in [
            lang.t(
                "Qualität im Mittel (SSIMULACRA2)",
                "Mean quality (SSIMULACRA2)",
            ),
            lang.t(
                "Farbgrenze ΔE (99 % der Blöcke)",
                "Color limit ΔE (99 % of blocks)",
            ),
            lang.t("Bilder gleichzeitig", "Images at once"),
            lang.t("Farbauflösung", "Color resolution"),
        ] {
            assert!(
                h.query_all_by_label_contains(label).next().is_some(),
                "{lang:?}: {label} nicht gefunden"
            );
        }
        for label in [
            lang.t("Bilder laden …", "Load images …"),
            lang.t("Komprimieren", "Compress"),
            lang.t(
                "Metadaten entfernen (Farbprofil und Ausrichtung bleiben)",
                "Remove metadata (color profile and orientation are kept)",
            ),
            lang.t(
                "Qualitätskontrolle: Farbabweichung (ΔE) und PSNR messen",
                "Quality check: measure color difference (ΔE) and PSNR",
            ),
            "Website",
            "DE",
            "EN",
        ] {
            assert!(
                h.query_all_by_label_contains(label).next().is_some(),
                "{lang:?}: {label} nicht gefunden"
            );
        }
    }
}
