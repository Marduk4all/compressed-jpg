//! Hauptfenster: großes Drop-Feld (bzw. „Dateien laden …“), Profilwahl,
//! Ergebnisliste mit Qualitätskontrolle (Ampel für ΔE und PSNR), untere
//! Leiste mit Hauptknopf bzw. Abbrechen. Die Kompression läuft in einem
//! Arbeits-Thread; das Fenster bleibt bedienbar.
//! Herkunft: Compressed PDF, `crates/compressed-pdf-gui/src/app.rs` (MIT OR Apache-2.0).

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, RichText, Stroke};
use tiu_compressed_jpg_core::{CancelToken, Config, Subsampling};
use tiu_compressed_jpg_engine::rating::{self, Rating};
use tiu_compressed_jpg_engine::{
    BatchEvent, DEFAULT_PROFILE, Engine, FileReport, Outcome, PROFILES, PdfPages,
};
use tiu_compressed_jpg_io::{EXTENSIONS, compressed_paths, expand_inputs};

use crate::compare::Compare;
use crate::i18n::{Lang, profile_label};
use crate::settings;
use crate::theme::{self, section};

/// Name des Programms (Fenstertitel, App-Bundle).
pub const APP_NAME: &str = "TIU Compressed JPG";
/// Fenstertitel: Programmname plus Verfahren.
pub const WINDOW_TITLE: &str = "TIU Compressed JPG – Smart Perceptual JPEG Optimization";
/// Programmversion (aus `[workspace.package] version`), in Kopfzeile und Fenstertitel.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Projekt-Website – in Phase 1 das Repository (FRAMEWORK.md §10).
pub const WEBSITE: &str = "https://marduk4all.github.io/tiu-compressed-jpg/";

pub enum Status {
    Waiting,
    Running,
    /// PDF in Arbeit: fertige Seiten, Seitenzahl.
    Pages(usize, usize),
    /// Fertig (geschrieben oder „bereits optimal“), mit Bericht.
    Done(Box<FileReport>),
    Failed(String),
    Cancelled,
}

/// Nachrichten des Arbeits-Threads.
enum Msg {
    Started(usize),
    Page(usize, usize, usize),
    Finished(usize, Result<Box<FileReport>, String>),
    BatchDone,
}

pub struct Entry {
    pub input: PathBuf,
    pub status: Status,
}

pub struct App {
    pub lang: Lang,
    pub config: Config,
    pub entries: Vec<Entry>,
    notice: Option<String>,
    rx: Option<Receiver<Msg>>,
    cancel: CancelToken,
    /// Flaggen der Sprachumschaltung (beim ersten Frame geladen).
    flags: Option<(f32, [egui::TextureHandle; 2])>,
    /// Programm-Icon für die Kopfzeile (beim ersten Frame geladen).
    logo: Option<(f32, egui::TextureHandle)>,
    /// Feineinstellungen vom Profil abweichend?
    pub custom: bool,
    /// Einstellungen speichern (nur im echten Programm, nicht in Tests).
    persist: bool,
    last_saved: Option<settings::Saved>,
    pub compare: Compare,
    /// Platz der Ergebnisliste neben der Spalte „Datei“ (aus dem letzten Bild).
    table_rest: f32,
}

fn default_config() -> Config {
    // Eingebaute Profile werden in den Engine-Tests geprüft; `Config::default()`
    // ist nur eine Absicherung ohne Panik.
    tiu_compressed_jpg_engine::profile(DEFAULT_PROFILE).unwrap_or_default()
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        crate::open_files::set_context(&cc.egui_ctx);
        let mut app = Self::new_default();
        if let Some(saved) = settings::load() {
            let (lang, cfg, custom) = settings::apply(&saved);
            app.lang = lang;
            app.config = cfg;
            app.custom = custom;
            app.last_saved = Some(saved);
        }
        app.persist = true;
        app
    }

    /// Ohne gespeicherte Einstellungen (Tests, Screenshots).
    pub fn new_default() -> Self {
        App {
            lang: Lang::default(),
            config: default_config(),
            entries: Vec::new(),
            notice: None,
            rx: None,
            cancel: CancelToken::new(),
            flags: None,
            logo: None,
            custom: false,
            persist: false,
            last_saved: None,
            compare: Compare::default(),
            table_rest: 420.0,
        }
    }

    pub fn add_files(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        let paths: Vec<PathBuf> = paths.into_iter().collect();
        if paths.is_empty() {
            return;
        }
        let files = expand_inputs(paths);
        self.notice = files.is_empty().then(|| {
            self.lang
                .t(
                    "Keine unterstützten Dateien (JPEG, PNG, TIFF, WebP, GIF, BMP, PDF).",
                    "No supported files (JPEG, PNG, TIFF, WebP, GIF, BMP, PDF).",
                )
                .to_string()
        });
        for f in files {
            if !self.entries.iter().any(|e| e.input == f) {
                self.entries.push(Entry {
                    input: f,
                    status: Status::Waiting,
                });
            }
        }
    }

    /// Laufende Bearbeitung abbrechen (wie der Knopf „Abbrechen“).
    pub fn cancel_run(&self) {
        self.cancel.cancel();
    }

    pub fn running(&self) -> bool {
        self.rx.is_some()
    }

    /// Wartende Dateien im Arbeits-Thread bearbeiten.
    fn start(&mut self, ctx: &egui::Context) {
        let jobs: Vec<(usize, PathBuf)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e.status, Status::Waiting))
            .map(|(i, e)| (i, e.input.clone()))
            .collect();
        if jobs.is_empty() || self.running() {
            return;
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.cancel = CancelToken::new();
        let (cancel, cfg, ctx) = (self.cancel.clone(), self.config.clone(), ctx.clone());
        std::thread::spawn(move || worker(cfg, jobs, tx, cancel, ctx));
    }

    /// Nachrichten des Arbeits-Threads übernehmen.
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Started(i) => self.entries[i].status = Status::Running,
                Msg::Page(i, done, count) => {
                    if count > 0 {
                        self.entries[i].status = Status::Pages(done, count);
                    }
                }
                Msg::Finished(i, r) => {
                    self.entries[i].status = match r {
                        Ok(rep) => Status::Done(rep),
                        Err(e) if e == "cancelled" => Status::Cancelled,
                        Err(e) => Status::Failed(e),
                    }
                }
                Msg::BatchDone => done = true,
            }
        }
        if done {
            self.rx = None;
            let cancelled = self.cancel.is_cancelled();
            for e in &mut self.entries {
                if matches!(e.status, Status::Running | Status::Pages(..))
                    || (cancelled && matches!(e.status, Status::Waiting))
                {
                    e.status = Status::Cancelled;
                }
            }
            // Während der Bearbeitung hinzugekommene Dateien gleich anschließen
            if !cancelled {
                self.start(ctx);
            }
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        if let Some(files) = rfd::FileDialog::new()
            .set_title(l.t("Bilder oder PDFs laden", "Load images or PDFs"))
            .add_filter(l.t("Bilder und PDFs", "Images and PDFs"), &EXTENSIONS)
            .pick_files()
        {
            self.add_and_start(ctx, files);
        }
    }

    /// Dateien/Ordner hinzufügen und sofort bearbeiten (Ablegen, Dialog, Icon).
    pub fn add_and_start(&mut self, ctx: &egui::Context, paths: impl IntoIterator<Item = PathBuf>) {
        self.add_files(paths);
        self.start(ctx);
    }

    fn ui_drop_zone(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let width = ui.available_width();
        let frame = egui::Frame::new()
            .fill(if hovering {
                theme::DROP_HOVER
            } else {
                theme::DROP
            })
            .stroke(Stroke::new(
                if hovering { 3.0 } else { 2.0 },
                if hovering {
                    theme::ACCENT
                } else {
                    theme::ACCENT.gamma_multiply(0.45)
                },
            ))
            .corner_radius(egui::CornerRadius::same(14))
            .inner_margin(egui::Margin::symmetric(16, 22));
        let mut pick = false;
        let resp = frame
            .show(ui, |ui| {
                ui.set_min_width(width - 36.0);
                ui.set_min_height(170.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    drop_icon(ui);
                    ui.label(
                        RichText::new(if hovering {
                            l.t("Jetzt loslassen", "Release to add")
                        } else {
                            l.t(
                                "Bilder oder PDFs hierher ziehen",
                                "Drop images or PDFs here",
                            )
                        })
                        .size(20.0)
                        .strong()
                        .color(theme::ACCENT),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(l.t(
                            "JPEG, PNG, TIFF, WebP, GIF, BMP, PDF · auch ganze Ordner",
                            "JPEG, PNG, TIFF, WebP, GIF, BMP, PDF · whole folders too",
                        ))
                        .weak(),
                    );
                    ui.add_space(10.0);
                    pick |= ui
                        .add(theme::primary_button(
                            l.t("Dateien laden …", "Load files …"),
                            true,
                        ))
                        .clicked();
                });
            })
            .response;
        let resp = resp
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if pick || resp.clicked() {
            let ctx = ui.ctx().clone();
            self.pick_files(&ctx);
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(l.t(
                "Startet sofort. Ergebnis: Unterordner „TIU Compressed JPG“ neben dem Original, Datei <Name>_c.jpg – gleiche Pixelmaße, das Original bleibt unverändert. PDFs: je ein Ordner <Name> mit einem JPG pro Seite in der Auflösung des Originals.",
                "Starts right away. Result: subfolder “TIU Compressed JPG” next to the original, file <name>_c.jpg – same pixel size, the original stays untouched. PDFs: one folder <name> each with one JPG per page at the original resolution.",
            ))
            .small()
            .weak(),
        );
        if let Some(n) = &self.notice {
            ui.colored_label(theme::WARN, n);
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.horizontal(|ui| {
            let name = ui.label(l.t("Profil", "Profile")).id;
            let current = self.config.profile.clone().unwrap_or_default();
            let mut chosen = current.clone();
            let shown = if self.custom {
                format!(
                    "{} ({})",
                    profile_label(l, &current),
                    l.t("angepasst", "adjusted")
                )
            } else {
                profile_label(l, &current).to_string()
            };
            egui::ComboBox::from_id_salt("main_profile")
                .width(360.0)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for p in PROFILES {
                        ui.selectable_value(&mut chosen, p.to_string(), profile_label(l, p));
                    }
                })
                .response
                .labelled_by(name);
            if chosen != current
                && let Ok(mut c) = tiu_compressed_jpg_engine::profile(&chosen)
            {
                c.strip_metadata = self.config.strip_metadata;
                c.quality_report = self.config.quality_report;
                self.config = c;
                self.custom = false;
            }
        });
        ui.checkbox(
            &mut self.config.strip_metadata,
            l.t(
                "Metadaten entfernen (Farbprofil und Ausrichtung bleiben)",
                "Remove metadata (color profile and orientation are kept)",
            ),
        );
        ui.checkbox(
            &mut self.config.quality_report,
            l.t(
                "Qualitätskontrolle: Farbabweichung (ΔE) und PSNR messen",
                "Quality check: measure color difference (ΔE) and PSNR",
            ),
        )
        .on_hover_text(l.t(
            "Vergleicht jedes Ergebnis mit dem Original und zeigt die Werte mit Ampel an. \
             Kostet etwa 5 % Rechenzeit; ausschalten, wenn es schneller gehen soll. \
             Die Farbprüfung bei der Suche selbst bleibt aktiv.",
            "Compares every result with the original and shows the values with a traffic light. \
             Costs about 5 % extra time; switch off to go faster. \
             The color check during the search itself stays active.",
        ));
        egui::CollapsingHeader::new(l.t("Feineinstellungen", "Fine tuning"))
            .id_salt("fine_tuning")
            .show(ui, |ui| self.ui_fine(ui));
    }

    /// Feineinstellungen: jede Änderung macht das Profil zu „angepasst“.
    fn ui_fine(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let before = self.config.clone();
        // „angepasst“ nur durch Bedienung – keine Rast-Schritte bei Gleitkomma,
        // die den Wert schon beim Anzeigen verändern (1,2 → 1,2000000000000002).
        let mut changed = false;
        egui::Grid::new("fine").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            let mut row = |ui: &mut egui::Ui, label: &str, tip: &str, w: egui::Slider| {
                let name = ui.label(label).on_hover_text(tip).id;
                changed |= ui.add(w).labelled_by(name).on_hover_text(tip).changed();
                ui.end_row();
            };
            let t = &mut self.config.thresholds;
            row(
                ui,
                l.t("Qualität im Mittel (SSIMULACRA2)", "Mean quality (SSIMULACRA2)"),
                l.t(
                    "Mindestwert über alle Kacheln. Höher = bessere Qualität, größere Dateien.",
                    "Minimum over all tiles. Higher = better quality, larger files.",
                ),
                egui::Slider::new(&mut t.global, 60.0..=95.0).fixed_decimals(1),
            );
            row(
                ui,
                l.t("Qualität der schlechtesten Stellen", "Quality of the worst spots"),
                l.t(
                    "Mindestwert für die schlechtesten 5 % der Kacheln.",
                    "Minimum for the worst 5 % of the tiles.",
                ),
                egui::Slider::new(&mut t.tiles, 55.0..=95.0).fixed_decimals(1),
            );
            row(
                ui,
                l.t("Zuschlag für glatte Flächen", "Extra for smooth areas"),
                l.t(
                    "So viel besser müssen Himmel, Haut und Verläufe sein – dort fallen Blockränder sofort auf.",
                    "How much better skies, skin and gradients must be – block edges show there at once.",
                ),
                egui::Slider::new(&mut t.smooth_bonus, 0.0..=20.0).fixed_decimals(1),
            );
            row(
                ui,
                l.t("Farbgrenze ΔE (99 % der Blöcke)", "Color limit ΔE (99 % of blocks)"),
                l.t(
                    "Höchste erlaubte Farbabweichung. 0 schaltet den Farb-Wächter aus.",
                    "Largest allowed color difference. 0 switches the color guard off.",
                ),
                egui::Slider::new(&mut t.color_p99, 0.0..=3.0).fixed_decimals(2),
            );
            row(
                ui,
                l.t("Mindestersparnis in %", "Minimum saving in %"),
                l.t(
                    "Spart das Ergebnis weniger, bleibt das Original und es wird nichts geschrieben.",
                    "If the result saves less, the original stays and nothing is written.",
                ),
                egui::Slider::new(&mut self.config.min_saving_percent, 0.0..=20.0).fixed_decimals(1),
            );
            row(
                ui,
                l.t("Bilder gleichzeitig", "Images at once"),
                l.t(
                    "Mehr als 2 bringt kaum Zeit, braucht aber mehr Speicher (≈ 0,7 GB je großem Foto).",
                    "More than 2 hardly saves time but needs more memory (≈ 0.7 GB per large photo).",
                ),
                egui::Slider::new(&mut self.config.parallel_files, 1..=4),
            );
            let name = ui.label(l.t("Farbauflösung", "Color resolution")).id;
            let opts = [
                (Subsampling::Auto, l.t("automatisch (wie Original)", "automatic (as original)")),
                (Subsampling::S444, "4:4:4"),
                (Subsampling::S422, "4:2:2"),
                (Subsampling::S420, "4:2:0"),
            ];
            let cur = opts
                .iter()
                .find(|o| o.0 == self.config.subsampling)
                .map_or("", |o| o.1);
            egui::ComboBox::from_id_salt("subsampling")
                .selected_text(cur)
                .show_ui(ui, |ui| {
                    for (v, label) in opts {
                        ui.selectable_value(&mut self.config.subsampling, v, label);
                    }
                })
                .response
                .labelled_by(name);
            ui.end_row();
        });
        if changed
            || self.config.subsampling != before.subsampling
            || self.config.parallel_files != before.parallel_files
        {
            self.custom = true;
        }
        if self.custom
            && ui
                .button(l.t("Profilwerte wiederherstellen", "Restore profile values"))
                .clicked()
        {
            let name = self.config.profile.clone().unwrap_or_default();
            if let Ok(mut c) = tiu_compressed_jpg_engine::profile(&name) {
                c.strip_metadata = self.config.strip_metadata;
                c.quality_report = self.config.quality_report;
                self.config = c;
                self.custom = false;
            }
        }
    }

    fn ui_results(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        if self.entries.is_empty() {
            ui.weak(l.t("Noch keine Bilder.", "No images yet."));
            return;
        }
        let color_tip = l.t(
            "Farbabweichung ΔE 2000 gegenüber dem Original, gemessen auf 8×8-Pixel-Blöcken: \
             Wert, den 99 % der Blöcke nicht überschreiten. Grün ≤ 1,5 (kaum zu sehen), \
             gelb ≤ 2,3 (Merklichkeitsschwelle), rot darüber.",
            "Color difference ΔE 2000 to the original, measured on 8×8 pixel blocks: \
             value that 99 % of the blocks stay below. Green ≤ 1.5 (hardly visible), \
             yellow ≤ 2.3 (just noticeable difference), red above.",
        );
        let psnr_tip = l.t(
            "PSNR der Helligkeit gegenüber dem Original (dB, höher ist besser). Reines Pixelmaß: \
             zählt auch unsichtbare Änderungen im Bildrauschen, verrauschte Fotos liegen daher niedriger. \
             Grün ≥ 36 dB, gelb ≥ 32 dB, rot darunter.",
            "Luma PSNR to the original (dB, higher is better). Pure pixel measure: it also counts \
             invisible changes in image noise, so noisy photos score lower. \
             Green ≥ 36 dB, yellow ≥ 32 dB, red below.",
        );
        let again_tip = l.t(
            "Diese Datei wurde schon mit TIU Compressed JPG komprimiert. Jeder weitere \
             Durchlauf verliert Qualität, und die Verluste addieren sich. ΔE und \
             PSNR vergleichen nur mit dieser Datei, nicht mit dem Original.",
            "This file has already been compressed with TIU Compressed JPG. Every further \
             pass loses quality, and the losses add up. ΔE and PSNR compare with \
             this file only, not with the original.",
        );
        let mut open_compare: Option<(PathBuf, PathBuf)> = None;
        // Spalte „Datei“: so breit wie der längste Name, höchstens so breit, wie
        // das Fenster neben den übrigen Spalten Platz lässt (sonst Umbruch).
        let longest = self
            .entries
            .iter()
            .filter_map(|e| e.input.file_name())
            .map(|n| text_width(ui, &n.to_string_lossy()))
            .fold(MIN_NAME_WIDTH, f32::max);
        let name_width = longest.min((ui.available_width() - self.table_rest).max(MIN_NAME_WIDTH));
        // Reicht selbst die schmalste Spalte nicht, lässt sich die Liste seitlich
        // schieben, statt das Fenster zu sprengen.
        let mut second_column = 0.0;
        let table = egui::ScrollArea::horizontal()
            .id_salt("result_table")
            .show(ui, |ui| {
                egui::Grid::new("files")
                    .striped(true)
                    .num_columns(5)
                    .spacing([TABLE_SPACING, 6.0])
                    .show(ui, |ui| {
                        // Die übrigen Spalten brechen nie um: ihre Breite hängt so nicht
                        // von der Spalte „Datei“ ab (sonst springen die Breiten hin und her).
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        ui.label(RichText::new(l.t("Datei", "File")).strong());
                        second_column = ui
                            .label(RichText::new(l.t("Größe", "Size")).strong())
                            .rect
                            .left();
                        ui.label(RichText::new("ΔE").strong())
                            .on_hover_text(color_tip);
                        ui.label(RichText::new("PSNR").strong())
                            .on_hover_text(psnr_tip);
                        ui.label("");
                        ui.end_row();
                        for e in &self.entries {
                            let name = e
                                .input
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            let again = matches!(&e.status, Status::Done(r) if r.recompressed);
                            ui.vertical(|ui| {
                                ui.set_width(name_width);
                                ui.add(egui::Label::new(name).wrap())
                                    .on_hover_text(e.input.display().to_string());
                                if again {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(l.t(
                                                "Achtung: schon komprimiert",
                                                "Warning: already compressed",
                                            ))
                                            .small()
                                            .strong()
                                            .color(WARN_TEXT),
                                        )
                                        .wrap(),
                                    )
                                    .on_hover_text(again_tip);
                                }
                            });
                            match &e.status {
                                Status::Waiting => {
                                    ui.weak(l.t("wartet", "waiting"));
                                    ui.label("");
                                    ui.label("");
                                }
                                Status::Pages(done, count) => {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(format!(
                                            "{} {done} / {count}",
                                            l.t("Seiten:", "Pages:")
                                        ));
                                    });
                                    ui.label("");
                                    ui.label("");
                                }
                                Status::Running => {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(l.t("läuft …", "running …"));
                                    });
                                    ui.label("");
                                    ui.label("");
                                }
                                Status::Done(r) => {
                                    let written = match &r.outcome {
                                        Outcome::Written { output_bytes, .. } => {
                                            Some(*output_bytes)
                                        }
                                        Outcome::AlreadyOptimal => None,
                                    };
                                    let detail = match (r.quality, r.sampling, r.verdict) {
                                        (Some(q), Some(sm), Some(v)) => format!(
                                            "{} {} ({} {}), {sm}\nSSIMULACRA2: {} {} / 5 % {}",
                                            l.t("Qualität", "Quality"),
                                            l.num(q, 1),
                                            l.t("Farbe", "color"),
                                            l.num(r.chroma_quality.unwrap_or(q), 1),
                                            l.t("Mittel", "mean"),
                                            l.num(v.mean, 1),
                                            l.num(v.p5, 1)
                                        ),
                                        _ => String::new(),
                                    };
                                    match written {
                                        Some(out) => {
                                            ui.horizontal(|ui| {
                                                if let Some(p) = r.pdf {
                                                    let label =
                                                        ui.label(pdf_summary(l, p.count, out));
                                                    if let Outcome::Written { output, .. } =
                                                        &r.outcome
                                                    {
                                                        label.on_hover_text(pdf_detail(
                                                            l, p, output,
                                                        ));
                                                    }
                                                    return;
                                                }
                                                ui.label(format!(
                                                    "{} -> {}",
                                                    human(l, r.input_bytes),
                                                    human(l, out)
                                                ));
                                                let saved = 100.0
                                                    * (1.0
                                                        - out as f64 / r.input_bytes.max(1) as f64);
                                                ui.label(
                                                    // Neutral statt Akzentrot: Rot ist in der
                                                    // Liste der Warnstufe vorbehalten.
                                                    RichText::new(format!(
                                                        "−{} %",
                                                        l.num(saved, 0)
                                                    ))
                                                    .strong()
                                                    .color(ui.visuals().strong_text_color()),
                                                );
                                            })
                                            .response
                                            .on_hover_text(&detail);
                                            match r.color {
                                                Some(c) => light(
                                                    ui,
                                                    rating::rate_color(c.p99),
                                                    &l.num(c.p99, 2),
                                                    &format!(
                                                        "{color_tip}\n\n{} {} · max {}",
                                                        l.t("Mittel", "mean"),
                                                        l.num(c.mean, 2),
                                                        l.num(c.max, 2)
                                                    ),
                                                ),
                                                None => {
                                                    ui.weak("–");
                                                }
                                            }
                                            match r.psnr_y {
                                                Some(db) => light(
                                                    ui,
                                                    rating::rate_psnr(db),
                                                    &format!("{} dB", l.num(db, 1)),
                                                    psnr_tip,
                                                ),
                                                None => {
                                                    ui.weak("–");
                                                }
                                            }
                                        }
                                        None => {
                                            ui.colored_label(
                                                theme::OK,
                                                l.t(
                                                    "bereits optimal – nichts geschrieben",
                                                    "already optimal – nothing written",
                                                ),
                                            )
                                            .on_hover_text(&detail);
                                            ui.weak("–");
                                            ui.weak("–");
                                        }
                                    }
                                }
                                Status::Failed(m) => {
                                    ui.vertical(|ui| {
                                        ui.set_width(ERROR_WIDTH);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "{} {m}",
                                                    l.t("Fehler:", "Error:")
                                                ))
                                                .color(theme::ERROR),
                                            )
                                            .wrap(),
                                        );
                                    });
                                    ui.label("");
                                    ui.label("");
                                }
                                Status::Cancelled => {
                                    ui.weak(l.t("abgebrochen", "cancelled"));
                                    ui.label("");
                                    ui.label("");
                                }
                            }
                            match &e.status {
                                Status::Done(r) if r.pdf.is_some() => {
                                    ui.label("");
                                }
                                Status::Done(r) => match &r.outcome {
                                    Outcome::Written { output, .. } => {
                                        if ui
                                            .button(l.t("Vergleichen", "Compare"))
                                            .on_hover_text(l.t(
                                                "Original und Ergebnis an derselben Stelle ansehen",
                                                "View original and result at the same spot",
                                            ))
                                            .clicked()
                                        {
                                            open_compare = Some((e.input.clone(), output.clone()));
                                        }
                                    }
                                    Outcome::AlreadyOptimal => {
                                        ui.label("");
                                    }
                                },
                                _ => {
                                    ui.label("");
                                }
                            }
                            ui.end_row();
                        }
                    })
                    .response
                    .rect
            })
            .inner;
        let rest = table.right() - second_column + TABLE_SPACING;
        if (rest - self.table_rest).abs() > 0.5 {
            self.table_rest = rest;
            ui.ctx().request_repaint();
        }
        if let Some((input, output)) = open_compare {
            let ctx = ui.ctx().clone();
            self.compare.open(&ctx, input, output);
        }
        if self.config.quality_report {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (r, de, en) in [
                    (Rating::Good, "in Ordnung", "fine"),
                    (Rating::Borderline, "grenzwertig", "borderline"),
                    (Rating::Warning, "Warnung", "warning"),
                ] {
                    dot(ui, r);
                    ui.label(RichText::new(l.t(de, en)).small().weak());
                    ui.add_space(8.0);
                }
            });
        }
    }

    fn ui_bar(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.horizontal(|ui| {
            let total = self.entries.len();
            let waiting = self
                .entries
                .iter()
                .filter(|e| matches!(e.status, Status::Waiting | Status::Cancelled))
                .count();
            // Fertig = geschrieben oder „bereits optimal“; Ersparnis nur aus geschriebenen
            let (mut done, mut before, mut after) = (0usize, 0u64, 0u64);
            for e in &self.entries {
                if let Status::Done(r) = &e.status {
                    done += 1;
                    // PDF → Seitenbilder ist keine Ersparnis und zählt nicht mit
                    if r.pdf.is_none()
                        && let Outcome::Written { output_bytes, .. } = r.outcome
                    {
                        before += r.input_bytes;
                        after += output_bytes;
                    }
                }
            }
            if total == 0 {
                ui.label(RichText::new(l.t("Bereit.", "Ready.")).strong());
            } else {
                ui.label(
                    RichText::new(format!("{} {done} / {total}", l.t("Fertig:", "Done:"))).strong(),
                );
                if before > 0 {
                    let saved = before.saturating_sub(after);
                    ui.separator();
                    ui.label(
                        RichText::new(format!("{} {}", l.t("Gespart:", "Saved:"), human(l, saved)))
                            .strong()
                            .color(theme::OK),
                    )
                    .on_hover_text(format!(
                        "{} -> {} (−{} %)",
                        human(l, before),
                        human(l, after),
                        l.num(100.0 * saved as f64 / before as f64, 0)
                    ));
                    ui.label(
                        RichText::new(format!(
                            "(−{} %)",
                            l.num(100.0 * saved as f64 / before as f64, 0)
                        ))
                        .weak(),
                    );
                }
                if waiting > 0 && !self.running() {
                    ui.separator();
                    ui.weak(format!("{} {waiting}", l.t("noch offen:", "still open:")));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.running() {
                    if ui
                        .add(theme::primary_button(l.t("Abbrechen", "Cancel"), true))
                        .clicked()
                    {
                        self.cancel.cancel();
                    }
                    ui.spinner();
                    return;
                }
                // Kein Dauer-Knopf „Komprimieren“: Ablegen startet sofort. Nur nach
                // einem Abbruch lassen sich die übrigen Dateien fortsetzen.
                let cancelled = self
                    .entries
                    .iter()
                    .filter(|e| matches!(e.status, Status::Cancelled | Status::Waiting))
                    .count();
                if cancelled > 0
                    && ui
                        .add(theme::primary_button(
                            l.t("Abgebrochene fortsetzen", "Resume cancelled"),
                            true,
                        ))
                        .on_hover_text(format!(
                            "{} {cancelled}",
                            l.t("Noch nicht bearbeitet:", "Not yet processed:")
                        ))
                        .clicked()
                {
                    for e in &mut self.entries {
                        if matches!(e.status, Status::Cancelled) {
                            e.status = Status::Waiting;
                        }
                    }
                    let ctx = ui.ctx().clone();
                    self.start(&ctx);
                }
                if total > 0 && ui.button(l.t("Liste leeren", "Clear list")).clicked() {
                    self.entries.clear();
                    self.notice = None;
                }
            });
        });
    }
}

/// Ergebniszeile einer PDF.
fn pdf_summary(l: Lang, count: usize, bytes: u64) -> String {
    let pages = if count == 1 {
        l.t("Seite", "page")
    } else {
        l.t("Seiten", "pages")
    };
    format!("{count} {pages} · {}", human(l, bytes))
}

/// Auflösung und Zielordner einer PDF.
fn pdf_detail(l: Lang, p: PdfPages, folder: &std::path::Path) -> String {
    let dpi = if p.dpi_max - p.dpi_min < 1.0 {
        l.num(p.dpi_max, 0)
    } else {
        format!("{}–{}", l.num(p.dpi_min, 0), l.num(p.dpi_max, 0))
    };
    format!(
        "{} {dpi} dpi\n{} {}\n{}",
        l.t("Auflösung:", "Resolution:"),
        l.t("Ordner:", "Folder:"),
        folder.display(),
        l.t(
            "ΔE und PSNR zeigen die schlechteste Seite.",
            "ΔE and PSNR show the worst page.",
        )
    )
}

/// Abstand der Spalten der Ergebnisliste.
const TABLE_SPACING: f32 = 16.0;
/// Umbruchbreite von Fehlermeldungen in der Ergebnisliste.
const ERROR_WIDTH: f32 = 280.0;
/// Schmalste Spalte „Datei“.
const MIN_NAME_WIDTH: f32 = 120.0;

/// Breite eines Texts in der normalen Schrift, einzeilig.
fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
        .size()
        .x
        .ceil()
        + 1.0
}

fn human(l: Lang, b: u64) -> String {
    if b >= 1 << 20 {
        format!("{} MB", l.num(b as f64 / (1 << 20) as f64, 1))
    } else {
        format!("{} KB", l.num(b as f64 / 1024.0, 0))
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        // Auf das Programm-Icon gezogen / per Kommandozeile übergeben: sofort starten.
        let opened = crate::open_files::take();
        if !opened.is_empty() {
            self.add_and_start(&ctx, opened);
        }
        self.compare.show(&ctx, self.lang);
        if self.persist {
            let now = settings::capture(self.lang, &self.config, self.custom);
            if self.last_saved.as_ref() != Some(&now) {
                if let Err(e) = settings::save(&now) {
                    self.notice = Some(format!(
                        "{}: {e}",
                        self.lang
                            .t("Einstellungen nicht gespeichert", "Settings not saved")
                    ));
                }
                self.last_saved = Some(now);
            }
        }
        let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_and_start(&ctx, dropped);
        }
        let bar = egui::Frame::side_top_panel(ui.style())
            .fill(theme::BAR)
            .stroke(Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.35)));
        egui::Panel::bottom("bar")
            .min_size(52.0)
            .frame(bar)
            .show(ui, |ui| {
                ui.add_space(6.0);
                self.ui_bar(ui);
                ui.add_space(6.0);
            });
        crate::header::header(ui, &mut self.lang, &mut self.logo, &mut self.flags);
        let l = self.lang;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                section(ui, "1", l.t("Bilder", "Images"));
                self.ui_drop_zone(ui);
                ui.add_space(8.0);
                section(ui, "2", l.t("Einstellungen", "Settings"));
                self.ui_settings(ui);
                ui.add_space(8.0);
                section(ui, "3", l.t("Ergebnis", "Result"));
                self.ui_results(ui);
            });
        });
    }
}

fn worker(
    cfg: Config,
    jobs: Vec<(usize, PathBuf)>,
    tx: Sender<Msg>,
    cancel: CancelToken,
    ctx: egui::Context,
) {
    let send = |m: Msg| {
        let _ = tx.send(m);
        ctx.request_repaint();
    };
    match Engine::new(cfg) {
        Err(e) => {
            for (i, _) in &jobs {
                send(Msg::Finished(*i, Err(e.to_string())));
            }
        }
        Ok(engine) => {
            let inputs: Vec<PathBuf> = jobs.iter().map(|j| j.1.clone()).collect();
            let pairs: Vec<(PathBuf, PathBuf)> = inputs
                .iter()
                .cloned()
                .zip(compressed_paths(&inputs))
                .collect();
            let tx = std::sync::Mutex::new(tx.clone());
            engine.compress_many(&pairs, &cancel, &|ev| {
                let m = match ev {
                    BatchEvent::Started(k) => Msg::Started(jobs[k].0),
                    BatchEvent::Page(k, done, count) => Msg::Page(jobs[k].0, done, count),
                    BatchEvent::Finished(k, r) => {
                        Msg::Finished(jobs[k].0, r.map_err(|e| e.to_string()))
                    }
                };
                if let Ok(tx) = tx.lock() {
                    let _ = tx.send(m);
                }
                ctx.request_repaint();
            });
        }
    }
    send(Msg::BatchDone);
}

fn rating_color(r: Rating) -> egui::Color32 {
    match r {
        Rating::Good => theme::OK,
        Rating::Borderline => theme::WARN,
        Rating::Warning => theme::ERROR,
    }
}

/// Farbiger Punkt der Ampel.
fn dot(ui: &mut egui::Ui, r: Rating) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), 5.0, rating_color(r));
}

/// Dunkleres Bernstein für Warntext: Gelb wäre auf hellem Grund schlecht lesbar.
const WARN_TEXT: egui::Color32 = egui::Color32::from_rgb(0x8F, 0x5A, 0x00);

/// Messwert mit Ampelpunkt und Erklärung beim Darüberfahren.
fn light(ui: &mut egui::Ui, r: Rating, value: &str, tip: &str) {
    ui.horizontal(|ui| {
        dot(ui, r);
        let text = match r {
            Rating::Borderline => WARN_TEXT,
            _ => rating_color(r),
        };
        ui.label(RichText::new(value).color(text).strong());
    })
    .response
    .on_hover_text(tip);
}

/// Pfeil in eine Schale – Symbol im Drop-Feld.
fn drop_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 50.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let s = Stroke::new(4.0, theme::ACCENT);
    p.line_segment(
        [
            egui::pos2(c.x, rect.top() + 2.0),
            egui::pos2(c.x, c.y + 6.0),
        ],
        s,
    );
    p.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(c.x - 12.0, c.y - 2.0),
            egui::pos2(c.x + 12.0, c.y - 2.0),
            egui::pos2(c.x, c.y + 12.0),
        ],
        theme::ACCENT,
        Stroke::NONE,
    ));
    let (y, x0, x1) = (rect.bottom() - 4.0, rect.left() + 6.0, rect.right() - 6.0);
    p.line_segment([egui::pos2(x0, y - 12.0), egui::pos2(x0, y)], s);
    p.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], s);
    p.line_segment([egui::pos2(x1, y), egui::pos2(x1, y - 12.0)], s);
}
