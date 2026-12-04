# TIU Compressed JPG – Projektregeln

Es gilt das Framework: `/Volumes/2TB extern/Claude Projekte/Dokumentation/FRAMEWORK.md`
(Kopiervorlagen: `…/Dokumentation/vorlagen/`). Alles dort ist verbindlich; hier steht nur Projektspezifisches.
Abweichungen vom Framework nur hier, mit Begründung.

Wahrnehmungsgesteuerte JPEG-Optimierung für Fotos: kleinstmögliches JPEG ohne sichtbaren Verlust, Pixelmaße unverändert, offline.
Gesamtplan und Meilensteine: `PLAN.md` (verbindlich; Abweichungen dort nachtragen). Entscheidungen: `docs/adr/`.

## Steckbrief
- Name / Slug: `TIU Compressed JPG` / `tiu-compressed-jpg` · Untertitel (in beiden Sprachen englisch): „Smart Perceptual JPEG Optimization“
- Palette: wie Compressed PDF – ACCENT `#B71C2C` (Karmin), ACCENT2 `#E85D3A` (Zinnober); `theme.rs` unverändert übernommen – eingetragen in FRAMEWORK.md §7
- Icon: Entwurf Q6 (dunkle Hydraulikpresse fährt auf den Schriftzug „JPG“ herunter, kräftige Bewegungslinien, Schrift in normalen Proportionen), `swift scripts/make-icon.swift --assets Q6`
- Ausgabe: Unterordner `TIU Compressed JPG` im Ordner des Originals, Datei `<Name>_c.jpg` (`_c-2.jpg` …, nie überschreiben); Ordner `TIU Compressed JPG` werden beim Durchsuchen von Ordnern übersprungen; direkt übergebene Ergebnisse werden angenommen (Wunsch des Inhabers, 2026-12-04). Ablegen ins Fenster, aufs Programm-Icon und „Bilder laden …“ starten sofort.
- Repo (öffentlich): https://github.com/Marduk4all/tiu-compressed-jpg · Website: https://marduk4all.github.io/tiu-compressed-jpg/
- **Phase: 2 – veröffentlicht** (Freigabe durch den Inhaber 2026-12-01): Website `site/` + `pages.yml`, README/GUIDE/ANLEITUNG vollständig. Auf Website und in der Nutzer-Doku keine Vergleiche mit oder Nennungen von Konkurrenzprodukten (Wunsch des Inhabers); im ganzen Repo heißt das Vergleichsprogramm nur „Referenz“.

## Fachliche Grundsätze
- **PDF-Eingabe** (ADR-0010): Ordner `TIU Compressed JPG/<Name>/` mit `<Name>_NN.jpg` je Seite, Auflösung wie im Original (`io::pdf`). `io::pdf_jpeg` umgeht den zune-jpeg-Fehler im Renderer – erst entfernen, wenn hayro ≥ zune-jpeg 0.5.16 nutzt. PDF-Darstellung mit Sichtprüfung gegen macOS-Vorschau ändern.
- **Mehrfaches Komprimieren:** verlustbehaftete Ergebnisse tragen den Kommentar „TIU Compressed JPG (lossy)“; erneute Eingabe wird nur gewarnt, nicht gesperrt (Entscheidung des Inhabers, 2026-12-04). Messung: 5 Durchläufe `standard` fallen gegen das Original von SSIMULACRA2 85 auf 61, jeder meldet grün.
- **Pixelmaße nie ändern**, nie drehen (Orientierungs-Tag bleibt), ICC-Profil immer übernehmen. Tests erzwingen das.
- Qualität wird **je Bild gesucht**: mehrfach kodieren, Wahrnehmungsmaß (SSIMULACRA2 je Kachel, Mittel + 5-%-Perzentil) gegen das dekodierte Original, kleinster Kandidat über der Schwelle gewinnt. Glatte Kacheln müssen um `smooth_bonus` besser sein (Maskierung, PLAN.md „Stand M2“). Schwellen seit M4h: `small` 79/75, `standard` 84/80, `best` 88/85 – `standard` hält bei allen Vergleichsfotos die Kachelwerte der Referenz (PLAN.md „Stand M4h“); Effizienzgewinne des Kodierers gehen in Dateigröße, nicht in Qualitätsabbau. Schwellen nur mit `tiu-compressed-jpg-eval`-Lauf und Sichtprüfung ändern.
- **Farbe eigens prüfen:** SSIMULACRA2 gewichtet Farbe schwach. Farb-Wächter `color_p99` (ΔE 2000) und getrennte Chroma-Skalierung (`chroma_ratios`, nie > 1) gehören zusammen; bei JPEG-Eingaben gleicher Unterabtastung werden die Farbebenen zurückgewonnen (`codec::chroma`).
- **Tabellenform `psnr-hvs`** in allen Profilen (M4e): am Korpus 4–9 % kleiner als `ms-ssim`; Wahl der Form oder Neigung je Bild lohnt nicht (PLAN.md „Stand M4e“).
- **Trellis** (`trellis` in `Config`) ist in allen Profilen **aus** (M4g): glättet feines Korn sichtbar bei 400 %, SSIMULACRA2 merkt es kaum; mit `psnr-hvs` nur 0,4–1,6 % Gewinn. Code bleibt (Fehlermaß `(x − l·q)·q̄/q²`, Rate-Modell aus dem ganzen Bild). Detailverlust in feiner Textur mit `--example detail` und `--example zoom` prüfen, nicht nur mit SSIMULACRA2.
- Ausgabe nie größer als das Original; unter `min_saving_percent` → „bereits optimal“, keine Datei.
- Bei JPEG-Eingabe nie oberhalb der geschätzten Original-Qualität suchen.
- Selbst geschrieben statt Abhängigkeit: Metadaten-Marker (APP1/APP2/APP13), Trellis-Quantisierung und Koeffizienten-Transcoder (M4) – es gibt dafür nichts Brauchbares in reinem Rust.
- Externe Werkzeuge (`cjpeg`, `jpegtran`, `djpeg` aus Homebrew, Referenz-Optimierer) nur als Testorakel und Vergleich, nie im Produkt.

## Struktur
- `crates/tiu-compressed-jpg-core` – `Config`/`Thresholds`/`Subsampling`, `CancelToken`, `Error` (keine I/O)
- `crates/tiu-compressed-jpg-io` – `decode` (JPEG über jpeg-decoder, PNG, TIFF, WebP, GIF, BMP selbst), `pdf` (Seiten rendern mit hayro), `pdf_jpeg`, `jpeg_markers` (Tabellen, Abtastung, APP-Segmente, MPF-Anhang), `exif` (Ausrichtung), `write` (Metadaten einsetzen, `*.part` → umbenennen), `compressed_path`, `expand_inputs`
- `crates/tiu-compressed-jpg-codec` – `encode`/`encode_ycbcr` (jpeg-encoder mit eigenen, in Promille skalierten Tabellen, Luma und Chroma getrennt), `tables`, `chroma` (Farbebenen eines unterabgetasteten JPEGs zurückgewinnen), `estimate_quality`; `coeff` (DCT-Koeffizienten lesen, Baseline/progressiv schreiben), `requant` (Neuquantisierung im DCT-Raum, `rate_model`), `trellis` (Rate-Distortion-Wahl der AC-Koeffizienten), `fdct` (eigene Vorwärts-DCT in Achteln für Pixel-Eingaben mit Trellis; Farbunterabtastung und Rundung bewusst wie jpeg-encoder)
- `crates/tiu-compressed-jpg-metric` – SSIMULACRA2 je Kachel (`tile_grid`, `select_tiles`, `tile_scores`, `verdict_with_bonus`; `ssim2`: Originalseite zwischengespeichert, bitgleich zur Crate – Hilfsfunktionen daraus unverändert übernommen, nur zusammen mit der Crate-Version ändern), `texture` (Feinstruktur für den Glattflächen-Zuschlag), `activity`, `color` (ΔE 2000 auf 8×8-Blöcken, Farb-Wächter)
- `crates/tiu-compressed-jpg-engine` – eingebaute Profile `profiles/*.toml` (`lossless`, `best`, `standard`, `small`), `search` (Qualitätssuche auf Probekacheln + Vollprüfung), `rating` (Ampel-Grenzen ΔE/PSNR), `Engine::compress_file`/`compress_to_bytes`; Beispiele `probe`, `crops` (Entwicklerwerkzeuge bis M2)
- `crates/tiu-compressed-jpg-cli` – Binary `tiu-compressed-jpg` (`compress`, `dump-config`)
- `crates/tiu-compressed-jpg-gui` – Oberfläche (`app`: Arbeits-Thread, Ergebnisliste mit Ampel für ΔE/PSNR, Feineinstellungen; `compare`: Vorher/Nachher-Fenster; `settings`: `settings.toml` im Konfig-Ordner; `open_files`: Drop aufs Programm-Icon; `header`, `theme`, `i18n`, `flags`); Tests `accessibility.rs`, `worker.rs` (Ende-zu-Ende inkl. Vergleich)
- `tools/tiu-compressed-jpg-eval` – Korpus-Bewertung und Vergleich mit der Referenz (`run`, `ab`), nie ausgeliefert, nicht in `default-members`

## Abweichungen vom Framework
- **Ausgabeort/-name:** Das Framework sieht `<Name>-<partizip>.<ext>` neben dem Original vor; auf Wunsch des Inhabers (2026-11-30) landen die Ergebnisse gesammelt im Unterordner `TIU Compressed JPG` als `<Name>_c.jpg` – Originale und Ergebnisse bleiben so getrennt.
- **Palette:** Das Framework verlangt für eine neue Produktfamilie eine neue Farbe; auf ausdrücklichen Wunsch des Inhabers (2026-11-30) nutzt TIU Compressed JPG dieselbe rote Palette wie Compressed PDF (gleiche „Compressed“-Familie, Icon unterscheidet sich durch den Schriftzug „JPG“).
- **Untertitel:** Das Framework sieht ihn auf Englisch und Deutsch vor; auf Wunsch des Inhabers (2026-12-04) bleibt er auch in der deutschen Oberfläche und auf der deutschen Website englisch. Die Erklärung beim Darüberfahren bleibt übersetzt.
- Einziges `unsafe`: `crates/tiu-compressed-jpg-gui/src/open_files.rs`, Modul `macos` (Apple-Event „Dokumente öffnen“ für Dateien auf dem Programm-Icon; aus Compressed PDF). Lints der GUI-Crate daher `unsafe_code = "deny"` statt `forbid`.

## Befehle (zusätzlich zu den Pflicht-Befehlen aus FRAMEWORK.md §3)
- CLI: `cargo run --release -p tiu-compressed-jpg-cli -- compress <dateien|ordner> [-p standard] [--strip-metadata]` · `… -- dump-config standard`
- GUI: `cargo run --release -p tiu-compressed-jpg-gui` · macOS-Programm: `scripts/macos-app.sh`
- Screenshots: `cargo run --release -p tiu-compressed-jpg-gui --example screenshots -- docs/images`; Vergleichsfenster mit echten Dateien: `CJPG_COMPARE=original,ergebnis` voranstellen (nur Sichtprüfung, private Fotos nie nach docs/images)
- Icon: `swift scripts/make-icon.swift` (Entwürfe nach `out/icons`) · `swift scripts/make-icon.swift --assets Q6` · Social Preview: `swift scripts/social-preview.swift` · Beispielfoto und Vergleichsbild: `--example sample_photo` (Aufruf in `scripts/comparison-image.swift`), dann `swift scripts/comparison-image.swift`
- Lizenzen: `scripts/licenses.sh`
- Bewertung: `cargo run --release -p tiu-compressed-jpg-eval -- run corpus/private -p standard -o results/x [--matched] [--tiles] [--save-images]` · `… -- ab results/a results/b` (Ergebnisse in `/results/`, ignoriert)
- Einzelvergleich: `cargo run --release -p tiu-compressed-jpg-engine --example crops|diff|matched|probe|color|detail|zoom|tilesize -- …`

## Testdaten
- Vergleichsbilder (Original + Ergebnis des Referenz-Optimierers) nur in `corpus/private/` (ignoriert): `<name>.<ext>` und `<name>.ref.jpg`. Derzeit Symlinks auf `/Volumes/2TB extern/Claude Projekte/temp/Bilder/{Original,…}/` (22 Fotos, 18 mit Referenz-Fassung; wo die Referenz nichts geändert hat, gibt es keinen Link).
- Bekannt: `zune-jpeg` 0.5.15 dekodiert 4:2:0-Ausgaben von `jpeg-encoder` falsch – für JPEG nur `jpeg-decoder` verwenden.
- **Plattformgleichheit:** `jpeg-decoder` immer mit Feature `platform_independent` – sonst nutzt es auf x86 SSSE3 für IDCT/Farbumrechnung und liefert andere Pixel als auf ARM (gemessen: JPEG-Eingang auf Intel ≠ Apple Silicon). Die CI vergleicht ein synthetisches Testbild (`--example testbild`) auf Linux, Windows, macOS arm64 und x86_64 bytegenau (Job `plattformvergleich`).
- Unit-Tests nur mit synthetischen Bildern. Öffentliche Beispiele nur fiktiv in `docs/sample/` (erzeugtes Foto `sample-photo.jpg` + Ergebnis `sample-photo_c.jpg`; nach Änderungen an der Engine neu erzeugen, Zahlen auf Website/README nachziehen).

## Verwandte Projekte
- TIU Audio Leveler – `/Volumes/2TB extern/Claude Projekte/2026 Leveled Audio`
- TIU Audio Ducker – `/Volumes/2TB extern/Claude Projekte/2026 Ducked Audio`
- Compressed PDF – `/Volumes/2TB extern/Claude Projekte/2026 Compressed PDF` (Referenz für GUI, Website, Workflows)
