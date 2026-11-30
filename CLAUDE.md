# Compressed JPG – Projektregeln

Es gilt das Framework: `/Volumes/2TB extern/Claude Projekte/Dokumentation/FRAMEWORK.md`
(Kopiervorlagen: `…/Dokumentation/vorlagen/`). Alles dort ist verbindlich; hier steht nur Projektspezifisches.
Abweichungen vom Framework nur hier, mit Begründung.

Wahrnehmungsgesteuerte JPEG-Optimierung für Fotos (ähnlich JPEGmini): kleinstmögliches JPEG ohne sichtbaren Verlust, Pixelmaße unverändert, offline.
Gesamtplan und Meilensteine: `PLAN.md` (verbindlich; Abweichungen dort nachtragen). Entscheidungen: `docs/adr/`.

## Steckbrief
- Name / Slug: `Compressed JPG` / `compressed-jpg` · Untertitel: „Smart Perceptual JPEG Optimization“ / „Intelligente JPEG-Optimierung“
- Palette: wie Compressed PDF – ACCENT `#B71C2C` (Karmin), ACCENT2 `#E85D3A` (Zinnober); `theme.rs` unverändert übernommen – eingetragen in FRAMEWORK.md §7
- Icon: Entwurf Q6 (dunkle Hydraulikpresse fährt auf den Schriftzug „JPG“ herunter, kräftige Bewegungslinien, Schrift in normalen Proportionen), `swift scripts/make-icon.swift --assets Q6`
- Ausgabe: Unterordner `Compressed JPG` im Ordner des Originals, Datei `<Name>_c.jpg` (`_c-2.jpg` …, nie überschreiben); Ordner `Compressed JPG` werden beim Einlesen übersprungen. Ablegen ins Fenster, aufs Programm-Icon und „Bilder laden …“ starten sofort.
- Repo (öffentlich): https://github.com/Marduk4all/compressed-jpg · Website (erst Phase 2): https://marduk4all.github.io/compressed-jpg/
- **Phase: 1 – Entwicklung.** Website und ausführliche Doku erst nach ausdrücklicher Freigabe (FRAMEWORK.md §10). Nach Freigabe hier auf „Phase 2 – veröffentlicht“ ändern.

## Fachliche Grundsätze
- **Pixelmaße nie ändern**, nie drehen (Orientierungs-Tag bleibt), ICC-Profil immer übernehmen. Tests erzwingen das.
- Qualität wird **je Bild gesucht**: mehrfach kodieren, Wahrnehmungsmaß (SSIMULACRA2 je Kachel, Mittel + 5-%-Perzentil) gegen das dekodierte Original, kleinster Kandidat über der Schwelle gewinnt. Glatte Kacheln müssen um `smooth_bonus` besser sein (Maskierung; kalibriert gegen JPEGmini, PLAN.md „Stand M2“). Schwellen nur mit `compressed-jpg-eval`-Lauf und Sichtprüfung ändern.
- **Farbe eigens prüfen:** SSIMULACRA2 gewichtet Farbe schwach. Farb-Wächter `color_p99` (ΔE 2000) und getrennte Chroma-Skalierung (`chroma_ratios`, nie > 1) gehören zusammen; bei JPEG-Eingaben gleicher Unterabtastung werden die Farbebenen zurückgewonnen (`codec::chroma`).
- Ausgabe nie größer als das Original; unter `min_saving_percent` → „bereits optimal“, keine Datei.
- Bei JPEG-Eingabe nie oberhalb der geschätzten Original-Qualität suchen.
- Selbst geschrieben statt Abhängigkeit: Metadaten-Marker (APP1/APP2/APP13), Trellis-Quantisierung und Koeffizienten-Transcoder (M4) – es gibt dafür nichts Brauchbares in reinem Rust.
- Externe Werkzeuge (`cjpeg`, `jpegtran`, `djpeg` aus Homebrew, JPEGmini.app) nur als Testorakel und Vergleich, nie im Produkt.

## Struktur
- `crates/compressed-jpg-core` – `Config`/`Thresholds`/`Subsampling`, `CancelToken`, `Error` (keine I/O)
- `crates/compressed-jpg-io` – `decode` (JPEG über jpeg-decoder, PNG, TIFF, WebP, GIF, BMP selbst), `jpeg_markers` (Tabellen, Abtastung, APP-Segmente, MPF-Anhang), `exif` (Ausrichtung), `write` (Metadaten einsetzen, `*.part` → umbenennen), `compressed_path`, `expand_inputs`
- `crates/compressed-jpg-codec` – `encode`/`encode_ycbcr` (jpeg-encoder mit eigenen, in Promille skalierten Tabellen, Luma und Chroma getrennt), `tables`, `chroma` (Farbebenen eines unterabgetasteten JPEGs zurückgewinnen), `estimate_quality`; Transcoder ab M4
- `crates/compressed-jpg-metric` – SSIMULACRA2 je Kachel (`tile_grid`, `select_tiles`, `tile_scores`, `verdict_with_bonus`), `texture` (Feinstruktur für den Glattflächen-Zuschlag), `activity`, `color` (ΔE 2000 auf 8×8-Blöcken, Farb-Wächter)
- `crates/compressed-jpg-engine` – eingebaute Profile `profiles/*.toml` (`lossless`, `best`, `standard`, `small`), `search` (Qualitätssuche auf Probekacheln + Vollprüfung), `rating` (Ampel-Grenzen ΔE/PSNR), `Engine::compress_file`/`compress_to_bytes`; Beispiele `probe`, `crops` (Entwicklerwerkzeuge bis M2)
- `crates/compressed-jpg-cli` – Binary `compressed-jpg` (`compress`, `dump-config`)
- `crates/compressed-jpg-gui` – Oberfläche (`app`: Arbeits-Thread, Ergebnisliste mit Ampel für ΔE/PSNR, Feineinstellungen; `compare`: Vorher/Nachher-Fenster; `settings`: `settings.toml` im Konfig-Ordner; `open_files`: Drop aufs Programm-Icon; `header`, `theme`, `i18n`, `flags`); Tests `accessibility.rs`, `worker.rs` (Ende-zu-Ende inkl. Vergleich)
- `tools/compressed-jpg-eval` – Korpus-Bewertung und Vergleich mit JPEGmini (`run`, `ab`), nie ausgeliefert, nicht in `default-members`

## Abweichungen vom Framework
- **Ausgabeort/-name:** Das Framework sieht `<Name>-<partizip>.<ext>` neben dem Original vor; auf Wunsch des Inhabers (2026-11-30) landen die Ergebnisse gesammelt im Unterordner `Compressed JPG` als `<Name>_c.jpg` – Originale und Ergebnisse bleiben so getrennt.
- **Kopfzeile:** größer als die Framework-Vorgabe (Wunsch des Inhabers, 2026-11-30): Icon 56 px, Titel 28 pt mit Version daneben, Untertitel in eigener Zeile darunter (statt Icon 30 px und Untertitel in derselben Zeile).
- **Palette:** Das Framework verlangt für eine neue Produktfamilie eine neue Farbe; auf ausdrücklichen Wunsch des Inhabers (2026-11-30) nutzt Compressed JPG dieselbe rote Palette wie Compressed PDF (gleiche „Compressed“-Familie, Icon unterscheidet sich durch den Schriftzug „JPG“).
- `homepage` ist in Phase 1 nicht gesetzt: identisch mit `repository` löst Cargos Warnung `redundant_homepage` aus. In Phase 2 in `[workspace.package]` und den Crates ergänzen.
- Einziges `unsafe`: `crates/compressed-jpg-gui/src/open_files.rs`, Modul `macos` (Apple-Event „Dokumente öffnen“ für Dateien auf dem Programm-Icon; aus Compressed PDF). Lints der GUI-Crate daher `unsafe_code = "deny"` statt `forbid`.

## Befehle (zusätzlich zu den Pflicht-Befehlen aus FRAMEWORK.md §3)
- CLI: `cargo run --release -p compressed-jpg-cli -- compress <dateien|ordner> [-p standard] [--strip-metadata]` · `… -- dump-config standard`
- GUI: `cargo run --release -p compressed-jpg-gui` · macOS-Programm: `scripts/macos-app.sh`
- Screenshots: `cargo run --release -p compressed-jpg-gui --example screenshots -- docs/images` (Phase 1: nach `out/screens`); Vergleichsfenster mit echten Dateien: `CJPG_COMPARE=original,ergebnis` voranstellen (nur Sichtprüfung, private Fotos nie nach docs/images)
- Icon: `swift scripts/make-icon.swift` (Entwürfe nach `out/icons`) · `swift scripts/make-icon.swift --assets Q6` · Social Preview: `swift scripts/social-preview.swift` (Phase 2)
- Lizenzen: `scripts/licenses.sh`
- Bewertung: `cargo run --release -p compressed-jpg-eval -- run corpus/private -p standard -o results/x [--matched] [--tiles] [--save-images]` · `… -- ab results/a results/b` (Ergebnisse in `/results/`, ignoriert)
- Einzelvergleich: `cargo run --release -p compressed-jpg-engine --example crops|diff|matched|probe|color -- …`

## Testdaten
- Vergleichsbilder (Original + JPEGmini-Ergebnis) nur in `corpus/private/` (ignoriert): `<name>.<ext>` und `<name>.jpegmini.jpg`. Derzeit Symlinks auf `/Volumes/2TB extern/Claude Projekte/temp/Bilder/{Original,jpgMINI}/` (22 Fotos, 18 mit JPEGmini-Fassung; wo JPEGmini nichts geändert hat, gibt es keinen Link).
- Bekannt: `zune-jpeg` 0.5.15 dekodiert 4:2:0-Ausgaben von `jpeg-encoder` falsch – für JPEG nur `jpeg-decoder` verwenden.
- **Plattformgleichheit:** `jpeg-decoder` immer mit Feature `platform_independent` – sonst nutzt es auf x86 SSSE3 für IDCT/Farbumrechnung und liefert andere Pixel als auf ARM (gemessen: JPEG-Eingang auf Intel ≠ Apple Silicon). Die CI vergleicht ein synthetisches Testbild (`--example testbild`) auf Linux, Windows, macOS arm64 und x86_64 bytegenau (Job `plattformvergleich`).
- Unit-Tests nur mit synthetischen Bildern. Öffentliche Beispiele nur fiktiv in `docs/sample/` (Phase 2).

## Verwandte Projekte
- Leveled Audio – `/Volumes/2TB extern/Claude Projekte/2026 Test`
- Ducked Audio – `/Volumes/2TB extern/Claude Projekte/2026 Ducker`
- Compressed PDF – `/Volumes/2TB extern/Claude Projekte/2026 Compressed PDF` (Referenz für GUI, Website, Workflows)
