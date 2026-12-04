# PLAN – TIU Compressed JPG: wahrnehmungsgesteuerte JPEG-Optimierung in Rust

Stand: 2026-12-04 · Status: **M0–M3 umgesetzt (v0.1.0), M4a (verlustfreies Neuverpacken), M4b (progressiv aus Koeffizienten) und M4c (Neuquantisierung im DCT-Raum) umgesetzt (v0.2.0), M4d (Trellis-Quantisierung, JPEG- und Pixel-Eingaben) und M4e (Tabellenform psnr-hvs) umgesetzt (v0.3.0); Tabellen je Bild untersucht und verworfen; M4f Geschwindigkeit (−25 % Korpus, bytegleich, v0.3.1); M4g Trellis wieder aus (Detailverlust, v0.3.2); M4h Schwellen neu (standard 84/80, Qualität wie die Referenz, v0.3.3); M5 PDF zu JPG (v0.4.0); Umbenennung in TIU Compressed JPG (v0.5.0)** · Es gilt das Framework: `/Volumes/2TB extern/Claude Projekte/Dokumentation/FRAMEWORK.md` (Referenzprojekt: Compressed PDF)

Ziel: Bilder (JPEG, PNG, TIFF, WebP, …) als JPEG in **kleinstmöglicher Dateigröße** speichern, **ohne sichtbaren Detailverlust** und **ohne die Pixelmaße zu ändern** – vergleichbar mit kommerziellen Wahrnehmungs-Optimierern. Desktop-App (egui) + Kommandozeile, offline, reines Rust.

Name (Vorschlag): **TIU Compressed JPG** · Slug `tiu-compressed-jpg` · Binaries `tiu-compressed-jpg`, `tiu-compressed-jpg-gui`, `tiu-compressed-jpg-eval` · Bundle-ID `org.tiucompressedjpg.gui` · Untertitel EN/DE: „Smart Perceptual JPEG Optimization“ / „Intelligente wahrnehmungsgesteuerte JPEG-Optimierung“ · Fenstertitel `TIU Compressed JPG – Smart Perceptual JPEG Optimization` · Ausgabe `foto-compressed.jpg` neben dem Original.

**Freigabe 2026-11-30:** Alle Rückfragen F1–F9 in Abschnitt 1 sind **mit dem vorgeschlagenen Default entschieden**. Änderung dabei: Der deutsche Untertitel lautet kürzer „Intelligente JPEG-Optimierung“ (der lange passte nicht neben „Website“ in die Kopfzeile). Icon: Entwurf P1.

**Änderung 2026-12-04 (Wunsch des Inhabers):** Der Untertitel wird nicht mehr übersetzt; auch die deutsche Fassung zeigt „Smart Perceptual JPEG Optimization“.

**Stand M2 (2026-11-30) – adaptive Schwelle, kalibriert an 22 Fotos:**

Korpus: 22 Fotos von 9 Kameras (Sony, Leica, Panasonic, Canon, Olympus, Samsung), darunter 2 TIFF und 4 nachbearbeitete JPEGs (DxO, Radiant); 18 mit Referenz-Fassung eines kommerziellen Optimierers (bei den 2 TIFF und 2 Canon-EOS-R-JPEGs hat die Referenz nichts geändert).

Erkenntnis: Die Referenz verlangt bei glatten Motiven SSIMULACRA2 ≈ 92–93 und begnügt sich bei feiner Struktur/Rauschen mit 79–84. Je Kachel hängt der akzeptierte Wert eng an der **Feinstruktur** (mittlere Laplace-Energie der Helligkeit; Korrelation −0,8 je Bild) und kaum an der Helligkeits-Streuung (−0,58), weil große Kanten und Verläufe nicht maskieren. Daraus: **Zuschlag für glatte Kacheln** (`smooth_bonus`, voll bis Feinstruktur 0,5, läuft bis 3 aus). Die Schwellen gelten für „Wert − Zuschlag“.

Gewählt (Varianten A–E in `results/`, nicht versioniert): `standard` 79 / 75 + 13, `best` 85 / 82 + 12, `small` 74 / 70 + 12; `quality_max` 98 (sehr glatte Bilder brauchen das). Verfehlt ein Bild das Ziel selbst bei `quality_max`, wird es mit dieser Qualität geschrieben und ein Hinweis ausgegeben.

Summen (18 Bilder mit Referenz): `small` 47,4 MB (72 %), **`standard` 65,1 MB (98 % der Referenz, 66,3 MB)**, `best` 104,7 MB (158 %). Alle 22 Bilder: 304 MB → 73 MB mit `standard`. Sichtprüfung der schlechtesten Kacheln (Porträt mit feinen Haaren, verrauschte Museumsaufnahme) bei 2×: kein Unterschied zu Original oder Referenz erkennbar.

| Bild | Original MB | Referenz MB | wir MB | Referenz Mittel / p5 | wir Mittel / p5 |
|---|---|---|---|---|---|
| Porträt, glatter Hintergrund (Sony ILCE-7) | 7,72 | 2,52 | 2,02 | 93,1 / 92,1 | 91,5 / 90,3 |
| Kamerafoto, glatt (Samsung EK-GC100) | 2,38 | 0,90 | 0,93 | 92,9 / 90,5 | 91,9 / 89,6 |
| Produktfoto 1 (Leica SL) | 8,07 | 2,94 | 3,28 | 86,8 / 83,4 | 88,3 / 85,3 |
| Produktfoto 2 (Leica SL) | 10,23 | 2,71 | 2,97 | 87,2 / 84,1 | 87,9 / 84,5 |
| Museum 1, Innenraum, verrauscht (Panasonic DC-S9) | 11,79 | 3,11 | 3,4 | 82,7 / 79,9 | 82,7 / 80,2 |
| Museum 2 (Panasonic DC-S9) | 12,21 | 4,92 | 5,11 | 78,9 / 76,6 | 79,5 / 77,1 |
| Museum 3 (Panasonic DC-S9) | 12,13 | 5,66 | 5,94 | 81,2 / 75,7 | 81,6 / 75,4 |
| C17A2376.JPG | 7,44 | – (unverändert) | 3,68 | – | 92,0 / 91,1 |
| C17A2389.JPG | 5,76 | – (unverändert) | 2,65 | – | 91,6 / 90,4 |
| P1053683.JPG | 12,11 | 4,41 | 4,2 | 87,9 / 86,5 | 87,8 / 86,0 |
| P1053684.JPG | 12,11 | 6,33 | 4,76 | 89,7 / 88,1 | 87,5 / 86,2 |
| P1062411.JPG | 3,81 | 1,13 | 1,49 | 79,7 / 75,8 | 83,8 / 81,1 |
| P1062412.JPG | 3,66 | 1,06 | 0,96 | 87,7 / 82,7 | 86,7 / 82,6 |
| P1070161.JPG | 6,87 | 1,39 | 1,81 | 83,9 / 80,8 | 86,2 / 83,4 |
| P1090329_DxO.tif | 70,78 | – (unverändert) | 0,89 | – | 90,6 / 88,9 |
| P1090330_DxO.tif | 70,78 | – (unverändert) | 1,06 | – | 91,0 / 89,2 |
| P1090732_DxO.jpg | 7,21 | 1,29 | 0,92 | 91,8 / 90,7 | 89,1 / 87,3 |
| PA160342_Radiant.jpg | 6,99 | 5,06 | 5,12 | 83,7 / 81,4 | 84,5 / 82,6 |
| PA160354_Radiant.jpg | 6,22 | 3,96 | 4,14 | 81,8 / 80,3 | 83,5 / 81,4 |
| PA160378_Radiant.jpg | 7,43 | 5,36 | 5,28 | 83,2 / 80,1 | 82,2 / 77,6 |
| PA160379_Radiant.jpg | 7,67 | 5,61 | 5,71 | 83,2 / 80,2 | 82,7 / 78,4 |
| PA160380_Radiant.jpg | 10,71 | 7,92 | 7,02 | 85,4 / 83,6 | 81,4 / 78,3 |

**Geschwindigkeit (2026-11-30, Apple M1, 8 Kerne):** Ein 24-MP-Foto brauchte 5,6 s bei im Mittel 4,7 belegten Kernen. Zeitanteile: Laden 0,26 s (1 Kern), Farbumrechnung 0,17 s (1 Kern), Suche 2,8 s (3 Farbverhältnisse × ≈ 11 Probeschritte, parallel über 48 Kacheln), Vollprüfung je Versuch 1,07 s (Kodieren 0,29 s und Dekodieren 0,2 s auf 1 Kern). Umgesetzt, alles **bytegleich** zur vorherigen Ausgabe: Farbverhältnisse parallel gesucht, Farbumrechnung/Rückgewinnung zeilenweise parallel (gleiche Summierreihenfolge), Maß/ΔE/PSNR der Vollprüfung gleichzeitig, JPEG-Decoder mit `rayon`, **zwei Dateien gleichzeitig** (`parallel_files`, Ausgabenamen vorab stapelweit eindeutig). Ergebnis: Einzelbild ≈ −9 %, Stapel aus 8 Fotos 31,6 s → 27,5 s (−13 %; 3 gleichzeitig nur noch −15 %). Verworfen: Suche auf 1 % statt 1 ‰ genau (−3,5 % Zeit, +0,3 % Größe). Größere Sprünge nur über ein schnelleres SSIMULACRA2 (eigene SIMD-Umsetzung) oder weniger Nachbesserungen nach der Vollprüfung – beides ändert die Ausgabe und gehört zu M4.

**Stand M4a (2026-11-30) – verlustfreies Neuverpacken:** eigener Koeffizienten-Decoder (`codec::coeff::decode`: Baseline und progressiv, Restart-Marker, Verfeinerungsscans, 1 oder 3 Komponenten, 8 Bit) und Baseline-Writer mit optimalen Huffman-Tabellen (Annex K.2/K.3). Profil `lossless` packt JPEG-Eingaben damit neu – gleiche Koeffizienten und Tabellen, alle APP-Segmente außer MPF (inkl. Adobe-APP14), Kontrolle auf Pixelgleichheit. Geprüft an allen 20 Korpus-JPEGs und an progressiven `jpegtran`-Fassungen (Verfeinerungsscans): **pixelidentisch**, 1–27 % kleinere Bilddaten, 30 Byte kleiner als `jpegtran -optimize`. Progressive Fassungen von `jpegtran` sind noch 5–7 % kleiner → M4b. Prüfwerkzeug: `--example repack`.

**Stand M4b (2026-11-30) – progressiv aus Koeffizienten:** `codec::coeff::encode_progressive` schreibt SOF2 mit der Scan-Folge von libjpeg (`jpeg_simple_progression`: DC mit 1 Bit Vorlauf, Luma 1–5 / Chroma / Luma 6–63, Verfeinerungen inkl. EOB-Läufen und aufgeschobener Korrekturbits) und je Scan optimierten Huffman-Tabellen; bei 16-Bit-Quantisierungstabellen Baseline. Gewählt wird das kleinere von Baseline und progressiv. Geprüft an allen 20 Korpus-JPEGs: **pixelidentisch** (jpeg-decoder und `djpeg`), Bilddaten byte-genau so groß wie `jpegtran -progressive -optimize -copy none` (−22 Byte: kein JFIF-Kopf). Eingesetzt
- im Profil `lossless` (z. B. −9 % statt −5 %),
- **auch auf dem verlustbehafteten Weg:** die Ausgabe von `jpeg-encoder` wird über die Koeffizienten neu entropiekodiert – gleiche Pixel, 8–12 % kleiner. Korpus `standard`: 59,56 MB statt 65,6 MB, **90 % der Referenz** (vorher 99 %), alle Qualitätswerte unverändert.

**Stand M4c (2026-11-30) – Neuquantisierung im DCT-Raum:** Bei JPEG-Eingaben (gleiche Abtastung bzw. Graustufen, kein Adobe-APP14) sucht die Engine nicht mehr über Pixel, sondern rechnet die Koeffizienten des Originals direkt auf die skalierten Tabellen um (`codec::requant`): `c' = round(c · q_alt / q_neu)`, je Frequenz nie feiner als das Original, Probekacheln als MCU-ausgerichtete Koeffizienten-Ausschnitte. Wichtig: **genau halbe Werte zur Null hin runden** – mit kaufmännischem Runden (z. B. bei `q_neu = 2·q_alt` jeder ungerade Koeffizient) waren die Dateien 2–10 % größer als über Pixel; der wahre Wert liegt laplaceverteilt eher näher an null. Zusätzlich: nach einer Nachbesserung der Vollprüfung (Schritt −8 %) höchstens zwei Halbierungsschritte zwischen bestanden und durchgefallen (beide Wege; vorher teils deutlich über dem Ziel).
Korpus `standard` (A/B gegen M4b, `results/m4b-standard` → `m4c3-standard`): 66,95 → 63,26 MB (−5,5 %), Bilder mit Referenz **85 % der Referenz** (vorher 90 %); Farbe besser: ΔE Ø 0,18 statt 0,22, Radiant-Bilder ΔE Ø 0,05–0,08 statt 0,13–0,30 (wie die Referenz), ΔE 99 % höchstens 1,17. Einzelne Bilder (Canon R8, P1053684) werden über Pixel noch etwas kleiner – beide Wege je Bild zu versuchen kostet ≈ +50 % Zeit und bleibt offen. Stapel aus 8 Fotos: 31,1 → 33,8 s (Feinsuche). Prüfwerkzeug: `--example requant` (beide Wege bei gleicher Skalierung).

**Stand M4d (2026-12-01) – Trellis-Quantisierung:** `codec::trellis` wählt die Wechselkoeffizienten jedes Blocks Rate-Distortion-optimal statt sie zu runden (dynamische Programmierung über die Zickzack-Positionen wie mozjpeg; Kandidaten: gerundete Stufe und eine weniger, null über längere Nullläufe; Gleichanteil unverändert). Bitkosten aus den optimalen Huffman-Codelängen einer gewöhnlich gerundeten Kodierung desselben Bildes (`requant::rate_model`, Stichprobe jedes 7. Blocks) – einmal je Tabellenskalierung aus dem ganzen Bild, damit Probekacheln und Vollkodierung gleich entscheiden. Parameter `trellis` (λ) in `Config`, in `best`/`standard`/`small` 0,1.
- **Fehlermaß entscheidend:** Fehler in Quantisierungsstufen (`(x − l·q)/q`, wie üblich) brachte **nichts** (λ 0,02/0,05: ±0,0 %, λ 0,1: +1,8 %) – SSIMULACRA2 zählt den Trellis-Fehler genauso wie gröbere Tabellen, die Suche gleicht aus. Absoluter Pixelfehler: +50 % (kippt feine tiefe Frequenzen). Gewinn erst mit `(x − l·q) · q̄ / q²` (grob quantisierte hohe Frequenzen zählen weniger): Exponent 1,5: −1,7 %, **2: −3,5 % (λ 0,1) / −3,6 % (λ 0,2)**, 3: −2,4 %; λ 0,4: −1,7 %.
- Korpus `standard` (A/B `m4c3-standard` → `m4d-standard-final`): 63,26 → 61,05 MB (**−3,5 %**), je Foto bis −10,7 % (PA160380); 19 Kamera-JPEGs 155 → 59 MB (−62 %, je Foto 39–77 %). `best` −2,0 %, `small` −1,8 %. Farbe unverändert (ΔE 99 % höchstens 1,12), schlechteste Kacheln p5 ≥ 75,5. PSNR sinkt etwas (Minimum 32,9 dB statt 34,5; 5 statt 3 Fotos gelb, keins rot). Laufzeit Korpus 118 → 139 s (ohne Stichprobe 199 s). Sichtprüfung der schlechtesten Kacheln bei 2× (PA160380, P1062411): feines Korn minimal glatter, sonst nicht unterscheidbar.
- **Pixel-Eingaben (PNG, TIFF, JPEG mit anderer Abtastung):** Ungerundete DCT-Werte über eine Kodierung mit lauter Einsen zu gewinnen scheitert an der Ganzzahl-Rundung – genau an halben Stufen fehlt die Information (+9 % bei Rundung zur Null, +25 % aufgerundet). Daher eigene Vorwärts-DCT `codec::fdct` (f64 mit festen Kosinus-Konstanten, bytegleich auf allen Plattformen; Werte in Achteln wie jpeg-encoder intern). Zwei Feinheiten, ohne die der Weg schon ohne Trellis schlechter war: (1) Farbe **gerundet wie jpeg-encoder/libjpeg** unterabtasten (ganze Mittel, Bias je Spalte wechselnd) – exakte Mittel sparen 3 % Bits, kosten bei SSIMULACRA2 aber 0,3 Punkte; (2) **runden wie jpeg-encoder** (Kehrwert mit Korrektur, rundet ab ≈ 0,46 Stufen auf) – genaues Runden bei 0,5 spart Bits, verliert aber mehr Qualität. Damit ist der Weg ohne Trellis praktisch gleich dem über Pixel (816,8 statt 815,8 KB bei gleicher Qualität). Testsatz 2 TIFF + 6 Korpusfotos als PNG: **−2,6 %** (je Bild −7,8 bis +8,2 %), Farbe und schlechteste Kacheln unverändert. Ausreißer P1090329 (+8 %, sehr glatt, entrauscht): Die Probekacheln liegen dort 0,15–0,3 Punkte niedriger als über Pixel, die Suche bricht am Schwellenrand früher ab – kein Trellis-Effekt (gleiches Bild mit λ ≈ 0). Block-abhängiges λ (λ · E/(E + c), glatte Blöcke schonen, wie mozjpeg): kein Gewinn (−2,4 %).

**Stand M4e (2026-12-01) – Tabellen je Bild:** Korpus `standard` (mit Trellis) für alle vier Tabellenformen: `ms-ssim` 61,11 MB, `annex-k` 63,17, `robidoux` 61,55, **`psnr-hvs` 58,14 MB (−4,9 %)**, gewinnt bei 17 von 22 Fotos. Beste Form je Foto (Orakel): 57,97 MB – nur 0,2 % mehr bei vierfacher Suchzeit, daher keine Auswahl je Bild, sondern **`psnr-hvs` als Vorgabe aller Profile**. Gegenprobe: `best` −5,2 %, `small` −3,7 %, PNG/TIFF-Satz −8,7 %. Stufenlose Neigung über die Frequenz (`q · ((u+v+1)/8)^t`) auf `psnr-hvs`: t = −0,2 +3,3 %, +0,2 −0,9 %, +0,4 −1,1 % (ein Foto PSNR rot), beste Neigung je Foto −1,7 % – zu wenig für die doppelte bis dreifache Suchzeit, verworfen. In M2 war `ms-ssim` noch vorn (ohne Koeffizienten-Weg und Trellis).
- Qualität: alle Schwellen gehalten; ΔE 99 % höchstens 1,18 (vorher 1,12), p5 ≥ 75,0, PSNR ≥ 32,0 dB (7 statt 5 Fotos gelb, keins rot); `small`: 4 statt 2 Fotos unter 32 dB. Laufzeit 174 statt 196 s. 19 Kamera-JPEGs 155 → 56 MB (−64 %, je Foto 42–78 %); Beispielfoto 532 KB (−71 %).
- Sichtprüfung bei 2× (schlechteste Kacheln von P1090732, PA160354, P1053684): Laub, Kanten, Farbe gleich; bei der feinen Holzmaserung von P1053684 ist das Korn sichtbar etwas weicher (Kachel 80,5 → 75,8, innerhalb der Schwellen von `standard`). `psnr-hvs` nutzt die Maskierung durch Textur stärker aus als `ms-ssim`.

**Stand M4f (2026-12-01) – Geschwindigkeit:** Profil eines 12-MB-Fotos: Rechenzeit ≈ 4,5-mal so groß wie die Laufzeit auf 8 Kernen – im Schnitt nur gut die Hälfte der Kerne aktiv. Von der Rechenarbeit entfallen ≈ 55–75 % auf SSIMULACRA2, 15 % auf Trellis/Neuquantisierung, 10 % aufs Dekodieren. Alle Änderungen bytegleich (Summen ganzer Zahlen, geordnetes Einsammeln, bitgleiche Metrik):
1. **Kerne auslasten:** Rate-Modell und Neuquantisierung/Trellis je Block parallel, Symbolzählung des Baseline-Kodierers in Abschnitten (DC-Vorhersage am Abschnittsanfang = DC des vorigen Blocks), progressive Scans unabhängig voneinander, Baseline und progressiv gleichzeitig, Pixel und Koeffizienten der Eingabe gleichzeitig lesen; der Kandidat behält seine Koeffizienten (kein erneutes Dekodieren vor dem Neuverpacken).
2. **SSIMULACRA2 mit zwischengespeicherter Originalseite** (`metric::ssim2`): Verkleinerungen, XYB und Weichzeichnen des Originals einmal je Probekachel statt in jedem Suchschritt. Hilfsfunktionen und Gewichtung unverändert aus `ssimulacra2` 0.5.1 (BSD-2), `Blur` und Farbraum direkt aus der Crate; ein Test vergleicht alle Bits mit `compute_frame_ssimulacra2`.
- Gemessen ohne Fremdlast (frühere Zahlen 7,3 s / 180 s liefen neben einem zweiten Korpuslauf): Foto P1053683 5,29 → 3,95 s (−25 %); **Korpus `standard` 168 → 126 s (−25 %)**, Rechenzeit 754 → 681 s; Speicher-Spitze 1,52 → 1,87 GB (Probekachel-Zwischenspeicher ≈ 150 MB je Datei, dazu parallele Puffer). Alle 22 Ausgaben bytegleich zu v0.3.0.
- Geprüft und verworfen: optimierte progressive Scans (7 Varianten: beste feste −0,3 %, beste je Foto −0,6 %) und EXIF-Vorschaubild entfernen (4–17 KB je Foto, 0,2 % der Ausgabe; die 45–50 KB EXIF sind fast ganz Herstellerdaten).
- Weitere Hebel: SIMD für die Kandidatenseite von SSIMULACRA2 (bitgenau, aufwendig); Vollprüfung nur der Kacheln, die nicht schon als Probe bewertet sind.

**Stand M4g (2026-12-01) – Trellis wieder aus (Detailverlust):** Rückmeldung des Inhabers mit v0.3.1: Motorradfoto (3219×2146, Original Qualität 100) bei 400 % deutlich detailärmer als die Referenz – feines Korn auf Wasser/Schotter verwaschen. Messung „erhaltene Feinstruktur“ (`--example detail`: Laplace-Energie Kandidat/Original je strukturierter Kachel, 5-%-Perzentil): Referenz 0,91, v0.3.1 0,84; ohne Trellis 0,94 bei kleinerer Datei (1,65 statt 1,77 MB); strengere Schwellen 81/77 nur 0,85 bei +7 %. Sichtprüfung mit `--example zoom` (4×, nächster Nachbar) bestätigt: Trellis streicht die kleinen hochfrequenten Koeffizienten, aus denen das Korn besteht; SSIMULACRA2 bestraft das kaum (Maskierung). Korpus ohne Trellis (mit `psnr-hvs`): `standard` +0,4 %, `best` +1,6 %; Feinstruktur bei PA160354 (0,68 → 0,80), PA160380 (0,74 → 0,79), Museum 016 (0,72 → 0,79) wieder auf oder über der Referenz; ΔE, p5 unverändert, PSNR-Minimum 32,4 dB. **Trellis in allen Profilen aus** (Code bleibt, `trellis` in `Config`). Offen: Holzmaserung P1053684 bleibt weicher als die Referenz (0,38 gegenüber 0,50; `ms-ssim` nur 0,41 bei +20 %) – Grenze des Wahrnehmungsmaßes bei verrauschter Feintextur; ein eigener Detail-Wächter ließe sich nicht mit einem festen Wert kalibrieren (die Referenz selbst behält je nach Foto 0,39–1,0).

**Stand M4h (2026-12-01) – Schwellen neu (Qualität wie die Referenz):** Zweite Rückmeldung zum Motorradfoto (v0.3.2): Gesicht und Fußrasten bei 400 % weicher als die Referenz. Kachelmessung (`--example tilesize`, 256/128/64 px): nicht örtlich, sondern das ganze Bild – Referenz Mittel 84,3 / schlechteste Kachel 79,7, wir 79,7 / 73,6. Ursache: Die Schwellen 79/75 stammen aus M2 (damals gleich groß wie die Referenz); seit Neuquantisierung und `psnr-hvs` ergeben sie 15–27 % kleinere Dateien bei 4–5 Punkten weniger. Korpus-Kurve `standard` (Größe gegenüber Referenz / Fotos schlechter als die Referenz, > 0,5 Punkte bei Mittel oder p5): 79/75 78 % / 10 von 18 · 81/77 89 % / 3 · 82/78 96 % / 2 · 83/79 107 % / 1 · **84/80 119 % / 0**. Die Referenz wählt die Qualität je Foto sehr verschieden (glatte Fotos ≈ 93/92, Museum ≈ 81/75), eine feste Schwelle richtet sich nach den anspruchsvollsten. Entscheidung des Inhabers: **`standard` 84/80** (Motorradfoto 2,07 MB statt Referenz 2,27 MB, Kachelwerte 84,2/80,1 ≈ Referenz; Gesicht bei 400 % gleichwertig). Neue Abstufung: `small` 79/75 (bisheriges `standard`, Zuschlag 13, ΔE 1,2), `best` 88/85 (`lossless` für Nicht-JPEG ebenso). Korpus: `small` 58,4 MB, `standard` 93,6 MB (ΔE 99 % ≤ 0,93, p5 ≥ 80,6, PSNR ≥ 35,8 dB), `best` 124,1 MB (p5 ≥ 86,8, PSNR ≥ 40,4 dB). 19 Kamera-JPEGs 155 → 87 MB (−44 %, je Foto 10–64 %; zwei Gruppen: 11 Kamerafotos 49–64 %, 8 schon bearbeitete/stärker komprimierte 10–29 %); Beispielfoto 874 KB (−52 %). Werbeaussage „oft 50–75 % kleiner“ → „oft etwa halb so groß“.
- Noch offen: Fußrasten bei 84/80 sehr nah an der Referenz, feine Linien minimal weicher – vermutlich die steilere Tabellenform (`psnr-hvs` HF/LF ≈ 15:1, Referenz hier ≈ 7:1). Holzmaserung P1053684 bleibt knapp unter der Referenz.

**Release v0.1.0 (2026-11-30):** GitHub teilte seit dem Morgen keinen macOS-Rechner mehr zu (alle vier Repos, `macos-latest` und `macos-15`; GitHub meldete keine Störung). Release-Workflow daher so, dass macOS fehlen darf (`continue-on-error` für die Apple-Builds und den Universal-Job, Release-Job läuft mit vollständigen Linux/Windows-Paketen). Das macOS-Paket wurde lokal gebaut wie im Workflow (Universal arm64 + x86_64, App, Lizenzen, `COPYFILE_DISABLE=1 tar`), geprüft (nur Systembibliotheken, `plutil`, `codesign -v`, Testbild auf beiden Architekturen mit denselben SHA-256 wie Linux/Windows in der CI) und mit `gh release upload` angehängt; `SHA256SUMS.txt` um die macOS-Zeile ergänzt.

**Plattform-CI (2026-11-30):** GitHub Actions auf Linux, Windows (x64/ARM64-Build) und macOS (Universal) mit fmt, Clippy, Tests, cargo-deny, Prüfung auf Systembibliotheken; neuer Job `plattformvergleich`: synthetisches Testbild (`--example testbild`, PNG und JPEG 4:2:2) auf Linux (statische CLI unter Alpine), Windows x64, macOS arm64 und x86_64 komprimieren, Ergebnisse müssen bytegleich sein. Lokal gefunden und behoben: `jpeg-decoder` rechnete auf x86 mit SSSE3 anders als auf ARM → Feature `platform_independent` (Ausgaben auf Apple Silicon unverändert). Repo öffentlich als `Marduk4all/tiu-compressed-jpg` mit frischem erstem Commit (die lokale Vorgeschichte enthielt private Dateinamen; sie bleibt lokal im Zweig `lokal-verlauf`).

**Stand M3 abgeschlossen (2026-11-30):**
- **Einstellungen** werden gespeichert (`settings.toml` im Konfig-Ordner nach FRAMEWORK §2): Sprache, Profil, Schalter; Profilwerte nur bei angepassten Feineinstellungen, sonst immer frisch aus dem eingebauten Profil (neue Versionen bringen ihre abgestimmten Werte mit).
- **Feineinstellungen** (aufklappbar): Qualität im Mittel, schlechteste Stellen, Zuschlag glatte Flächen, Farbgrenze ΔE, Mindestersparnis, Bilder gleichzeitig, Farbauflösung; Profil zeigt dann „angepasst“, „Profilwerte wiederherstellen“.
- **Drop aufs Programm-Icon** (macOS, `open_files.rs` aus Compressed PDF): startet sofort. Geprüft mit `open -a "TIU Compressed JPG.app" foto.jpg` – Datei wurde komprimiert.
- **Vorher/Nachher-Fenster** je Ergebnis („Vergleichen“): Übersicht zum Wählen der Stelle, Ausschnitte in 100/200/400 % pixelgenau (Bildpixel = Bildschirmpixel), nebeneinander, Umschalten (Leertaste/Klick) oder Differenz ×8; Bilder laden im Hintergrund, nur der sichtbare Ausschnitt wird als Textur hochgeladen; passt sich der Fenstergröße an.
- **macOS-Programm** per `scripts/macos-app.sh` (Icon, Dokumenttypen, Ad-hoc-Signatur) – `plutil` und `codesign -v` ohne Fehler.
- GUI-Tests: Barrierefreiheit inkl. Feineinstellungen; Ende-zu-Ende komprimieren + Vergleich öffnen.
- **Ausgabe geändert (Wunsch des Inhabers, 2026-11-30):** Unterordner `TIU Compressed JPG` neben dem Original, Datei `<Name>_c.jpg` (statt `<Name>-compressed.jpg` daneben). Ergebnisordner werden beim Einlesen übersprungen, Stapel-Ausgabenamen sind vorab eindeutig. Ablegen ins Fenster und „Bilder laden …“ starten jetzt sofort (wie das Programm-Icon); während eines Laufs hinzugefügte Dateien schließen automatisch an. Geprüft: Ordner mit Unterordner aufs Programm-Icon → je Ordner ein `TIU Compressed JPG` mit `_c.jpg`. Entscheidung des Inhabers: Bei erneuter Ausführung werden die Originale wieder bearbeitet und als `_c-2.jpg`, `_c-3.jpg` … abgelegt (nichts wird übersprungen oder überschrieben).
- Programmversion in der Kopfzeile (`v0.1.0` neben dem Namen) und im Fenstertitel; Quelle `[workspace.package] version` (auch `CFBundleShortVersionString`). Start ohne Terminal: immer über `TIU Compressed JPG.app` (Doppelklick, Dock, Launchpad) – das nackte Binary `target/release/tiu-compressed-jpg-gui` öffnet im Finder ein Terminal und ist nur für die Entwicklung.

**Verkürzte Suche (2026-11-30):** Das Farbverhältnis 1,0 wird über den ganzen Bereich gesucht, die übrigen parallel in einem Fenster ±20 % um dessen Ergebnis (wird bei Bedarf erweitert). Prüfung: alle 22 Korpusbilder **bytegleich** zur vorherigen Ausgabe. Stapel aus 8 Fotos 27,5 s → 24,5 s; insgesamt seit Beginn der Optimierung 31,6 s → 24,5 s (−23 %), CPU-Zeit −12 %.

**Entscheidung GPU (2026-11-30):** keine Grafikkarte. Ergebnisse wären treiber- und modellabhängig (nicht mehr bytegleich über Rechner), die statische Linux-CLI und Rechner ohne passende GPU bräuchten einen zweiten Rechenweg, SSIMULACRA2 müsste mit anderem Weichzeichner nachgebaut und neu kalibriert werden – für ≈ 1,5–2× Tempo. Vorgabe des Inhabers: keine Kompromisse bei Qualität und Kompatibilität.

**Später (für ein stärkeres Modell) – Abnahmeregel für jeden Punkt:** `tiu-compressed-jpg-eval run` auf `corpus/private` ohne Rückschritt bei Größe, SSIMULACRA2 (Mittel/p5) und ΔE 99 % gegenüber dem letzten Stand; Ausgabe bytegleich über alle Plattformen (CI-Vergleich); Pflicht-Befehle grün.
1. **SSIMULACRA2 beschleunigen** (≈ 55 % der Rechenzeit): eigene SIMD-Umsetzung (NEON/SSE/AVX über `std::arch` oder portable SIMD), **bitgenau** zur Crate `ssimulacra2` 0.5 (gleiche Rechenreihenfolge), sonst nicht übernehmen.
2. **M4 Koeffizienten-Weg:** eigener JPEG-Entropie-Decoder bis zu den DCT-Koeffizienten; damit verlustfreies Neuverpacken (`lossless`-Profil), Neuquantisierung direkt im DCT-Raum (Farbtreue wie die Referenz bei PA160380, kein Rundungsverlust über Pixel), Trellis-Quantisierung, je Bild angepasste Tabellen.
3. **Plattformgleichheit absichern:** `powf`/`cbrt`/`exp` in eigenem Code und in `yuvxyb`/`ssimulacra2` können zwischen x86 und ARM abweichen – CI-Hashvergleich; bei Abweichung durch eigene, plattformunabhängige Rechenwege (Tabellen, IEEE-exakte Grundoperationen) ersetzen.
4. **GPU** nur, falls danach noch nötig, als eigene ADR und optionaler Zusatz mit identischer CPU-Rückfallebene.

**Stand M3, Teil 1 (2026-11-30) – Qualitätskontrolle in der GUI:**
- Ergebnisliste mit Spalten **Größe** (vorher -> nachher, Ersparnis), **ΔE** und **PSNR**, jeweils mit Ampel (grün in Ordnung, gelb grenzwertig, rot Warnung) und Erklärung beim Darüberfahren; beim Darüberfahren über die Größe: gewählte Qualität (Helligkeit/Farbe), Abtastung, SSIMULACRA2. Legende unter der Liste.
- Grenzen (`engine::rating`): ΔE 2000, 99 % der 8×8-Blöcke: grün ≤ 1,5, gelb ≤ 2,3 (Merklichkeitsschwelle), rot darüber. PSNR der Helligkeit: grün ≥ 36 dB, gelb ≥ 32 dB, rot darunter – großzügig, weil PSNR auch unsichtbare Änderungen im Rauschen zählt (Referenz: 35–51 dB auf dem Korpus).
- Schalter „Qualitätskontrolle“ unter Einstellungen (`quality_report`, CLI `--no-quality-check`). Gemessen kostet die Kontrolle nur 2–5 % (ΔE läuft für den Farb-Wächter ohnehin mit, PSNR < 0,2 s bei 30 MP); der Farb-Wächter der Suche bleibt immer aktiv.
- Kompression im **Arbeits-Thread**: Fenster bleibt bedienbar, Fortschritt je Datei, „Abbrechen“. GUI-Test `tests/worker.rs` (kittest) komprimiert ein Bild durch die Oberfläche.
- Offen in M3: Einstellungen speichern, Drop aufs Programm-Icon (macOS), Vorher/Nachher-Ansicht, Feineinstellungen, `macos-app.sh`.

**Stand M2b (2026-11-30) – Farbe getrennt behandelt:**
- **Farbtabelle getrennt skaliert:** Die Suche probiert die Verhältnisse Farbe/Helligkeit 0,5 · 0,75 · 1,0 (nie gröber als die Helligkeit; mit > 1 senkte die Suche die Farbe, bis nur noch der Wächter griff, und glatte Bilder wurden farblich schlechter) und nimmt das mit den kleinsten Probekacheln.
- **Farb-Wächter:** Eine Stufe gilt nur, wenn 99 % der 8×8-Blöcke höchstens `color_p99` ΔE 2000 abweichen (`standard` 1,2, `best` 0,8, `small` 1,6) – auf den Probekacheln und bei der Vollprüfung. Nötig, weil SSIMULACRA2 Farbe schwach gewichtet (frei gewählt sank die Farbqualität bis q 68).
- **Farbebenen zurückgewinnen** (`codec::chroma`): Bei 4:2:0/4:2:2-Eingaben ergab Dekodieren + erneutes Mitteln eine weichgezeichnete Farbe ([1/8, 3/4, 1/8] je Richtung) – selbst bei Qualität 98 war ΔE zu hoch. Dieser Filter wird jetzt exakt umgekehrt; der Kodierer bekommt YCbCr mit den zurückgewonnenen Farbwerten.
- Ergebnis `standard` (18 Bilder mit Referenz): 65,9 MB = **99 % der Referenz**, Farbabweichung 99 % ≤ **1,13** bei jedem Bild (Referenz bis 1,98; vorher bei uns bis 1,73), Strukturqualität unverändert. `small` 70 %, `best` 161 % (8 Bilder bleiben bei `best` unverändert, weil nicht ≥ 3 % kleiner möglich). Laufzeit ≈ 3 s je Foto (vorher 2 s), weiterhin bytegleich.
- Offen (M4): Bei PA160380 erreicht die Referenz ΔE 0,41 (wir 1,13), weil es die Farbtabelle des Originals fast unverändert übernimmt und direkt auf den DCT-Koeffizienten arbeitet. Unser Weg über dekodierte Pixel kostet dort Rundung; der geplante Koeffizienten-Weg (M4) kann das beheben.

Farbe (2026-11-30, `--example color`: CIEDE2000 auf 8×8-Block-Mittelwerten): SSIMULACRA2 rechnet im XYB-Farbraum (Helligkeit + zwei Gegenfarbkanäle) und bewertet je Kanal Mittelwert, Struktur und Kanten auf 6 Skalen – Farbabweichungen fließen also ein. Gemessen: bei 15 von 18 Bildern liegt unsere mittlere Farbabweichung unter oder gleich der der Referenz (Ø ΔE 0,04–0,46, höchstens 0,12 % der Blöcke über der Merklichkeitsschwelle 2,3). Ausnahme: die drei Radiant-Bilder PA160378–80 (Ø 0,32–0,46 statt 0,11–0,28): Die Referenz lässt dort die Chroma-Tabelle fast unverändert und spart nur bei der Helligkeit; unsere Tabellen skalieren Chroma und Luma gemeinsam. → M4: Chroma getrennt skalieren (eigene Suche oder festes Verhältnis) und optional ΔE-Wächter in der Suche.

Offen für M4: Bei gleicher Dateigröße ist die Referenz auf einigen Bildern etwas besser (z. B. PA160380: 85,4 statt 83,1; Museum 013: 82,7 statt 81,1) – vermutlich je Bild angepasste Quantisierungstabellen. Ansätze: Trellis-Quantisierung, Tabellenoptimierung je Bild. Der geplante eigene Blockartefakt-Detektor ist durch den Glattflächen-Zuschlag vorerst nicht nötig.

Werkzeug: `cargo run --release -p tiu-compressed-jpg-eval -- run corpus/private -p standard -o results/x [--matched] [--tiles] [--save-images]` → `report.md`, `results.json` (+ Kachel-CSV); `… -- ab results/a results/b`.

**Stand M1 (2026-11-30) – Ergebnisse und Entscheidungen:**

| Bild (Panasonic, 4:2:2, Qualität ≈ 98) | Original | Referenz | TIU Compressed JPG `standard` | SSIMULACRA2 Mittel / p5: Referenz → wir |
|---|---|---|---|---|
| P1062411 (3024 × 2016, Filz) | 3,81 MB | 1,13 MB | 1,58 MB | 79,7 / 75,8 → 85,2 / 82,5 |
| P1062412 (3024 × 2016) | 3,66 MB | 1,06 MB | 0,89 MB | 87,8 / 82,7 → 85,8 / 81,1 |
| P1053683 (5952 × 3968) | 12,11 MB | 4,41 MB | 3,42 MB | 87,9 / 86,5 → 85,2 / 82,6 |
| P1053684 (5952 × 3968) | 12,11 MB | 6,33 MB | 3,84 MB | 89,7 / 88,1 → 85,1 / 83,4 |
| **Summe** | 31,7 MB | 12,9 MB | **9,7 MB (−25 % ggü. Referenz)** | |

Laufzeit 1–2 s je Foto (Apple Silicon), Ausgabe bytegleich unabhängig von der Thread-Zahl. Bei 2×-Vergrößerung der jeweils schlechtesten Kachel sind Original, Referenz und wir praktisch nicht zu unterscheiden (`out/crops/`). Die Referenz wählt die Qualität je Bild unterschiedlich (p5 von 76 bis 88): Bei Texturen (Filz) nimmt es mehr Weichzeichnung in Kauf und ist dort kleiner, bei glatten Motiven größer. Bei gleichem p5 wie die Referenz sind wir 5–20 % kleiner.

Entscheidungen in M1:
- **JPEG-Decoder `jpeg-decoder`** statt `zune-jpeg`: zune-jpeg 0.5.15 dekodiert die 4:2:0-Dateien von `jpeg-encoder` (nicht verschachtelte Scans, Komponenten-ID 0) falsch; libjpeg und jpeg-decoder lesen sie korrekt. jpeg-decoder wird auch in Compressed PDF verwendet. (`zune-jpeg` kommt nur noch indirekt über `tiff` für JPEG-in-TIFF.)
- **„global“ = Mittel über die Kacheln** statt eines eigenen Vollbild-SSIMULACRA2 (spart eine zweite Vollberechnung; das Vollbildmaß bleibt für Berichte in M2).
- **Suche auf 48 Probekacheln** (nach Streuung verteilt), je mit 16 px Rand kodiert – die Koeffizienten sind identisch mit der Vollkodierung, der Rand fängt die Farbglättung des Decoders ab. Danach Vollkodierung und Prüfung aller Kacheln, bei Bedarf 8 % feinere Tabellen (bis zu 6 Mal).
- **Tabellen „ms-ssim“** (mozjpeg) als Vorgabe, Skalierung in Promille statt ganzer Qualitätsstufen. Die Abtastung von JPEG-Eingaben wird übernommen (wie bei der Referenz), sonst 4:2:0 und 4:4:4 probiert. Chroma-Unterabtastung mit Mittelung, optimierte Huffman-Tabellen, progressiv.
- **Schwellen** `best` 90/87, `standard` 85/80, `small` 80/74 (Mittel/p5) – vorläufig, Sichtprüfung in M2.
- **MPF-Vorschaubild** (≈ 1 MB, an Kamera-JPEGs angehängt) und das MPF-Segment entfallen (die Referenz lässt einen ins Leere zeigenden MPF-Verweis stehen). Adobe-APP14 entfällt. **EXIF-Vorschaubild bleibt vorerst** (Entfernen braucht einen IFD1-Umbau, später).
- Profil `lossless` meldet bei JPEG-Eingaben „not implemented yet (M4)“. Die GUI ruft die Kompression noch im GUI-Thread auf (Fenster blockiert 1–2 s je Bild) – Arbeits-Thread mit Fortschritt kommt in M3.
- Entwicklerwerkzeuge bis M2: `cargo run --release -p tiu-compressed-jpg-engine --example probe -- original.jpg [referenz.jpg]` (Tabellen/Skalierung abtasten) und `--example crops -- original a b out.png` (schlechteste Kacheln nebeneinander), `--example diff -- original präfix a.jpg [b.jpg …]` (PSNR, mittlere/maximale Abweichung, Anteil Pixel > 2/5/10, verstärktes Differenzbild) und `--example matched -- original referenz.jpg aus.jpg` (unsere Fassung mit gleicher Dateigröße wie die Referenz).
- **Pixelvergleich bei gleicher Dateigröße wie die Referenz:** PSNR (dB, wir / Referenz) P1062411 34,61 / 34,70 · P1062412 42,68 / 42,34 · P1053683 40,89 / 40,89 (wir 3 % kleiner) · P1053684 43,58 / 42,46. Unser Kodierer ist pro Byte mindestens gleichwertig; die Größenunterschiede in der Tabelle oben kommen allein aus der gewählten Zielqualität.

---

**Stand Umbenennung (2026-12-04, auf Wunsch des Inhabers):** Neuer Name für Programm, Projekt und Repo: **TIU Compressed JPG** (TIU = „Tools I Use“), Slug `tiu-compressed-jpg`, Bundle-ID `org.tiucompressedjpg.gui`, Ergebnisordner und JPEG-Kennung entsprechend. Keine Übernahme alter Einstellungen und kein Hinweis auf den früheren Namen (Wunsch des Inhabers). Version 0.5.0.

**Stand M5 (2026-12-04) – PDF zu JPG (auf Wunsch des Inhabers):** Jede PDF ergibt `TIU Compressed JPG/<Name>/<Name>_NN.jpg`, ein JPEG je Seite, in der Auflösung des Originals; Renderer `hayro` (neue Abhängigkeit, freigegeben). Begründung, Auflösungsregel, Decoder-Fehler samt Umgehung und Grenzen: `docs/adr/0010-pdf-input.md`. Offen: Plattformgleichheit für PDF nicht geprüft; reine Textseiten verfehlen oft das Ziel und werden mit `quality_max` geschrieben.

Direkt übergebene Ergebnisse werden erneut bearbeitet; weil sich Verluste addieren (Beispielfoto, `standard`: gegen das Original 85 → 61 nach fünf Durchläufen), tragen verlustbehaftete Ergebnisse eine Kennung (COM), und ein erneuter Durchlauf wird in App und Kommandozeile gewarnt.

## Inhalt

1. Rückfragen und Annahmen
2. Verfahren (wie Wahrnehmungs-Optimierer arbeiten und wie wir es umsetzen)
3. Crate-Auswahl und Eigenimplementierungen
4. Workspace- und Modulstruktur
5. Datenfluss einer Datei
6. GUI
7. Bewertung und Vergleich mit der Referenz
8. Meilensteine
9. Risiken

---

## 1. Rückfragen und Annahmen

| # | Frage | Warum wichtig | Vorgeschlagener Default |
|---|-------|---------------|-------------------------|
| F1 | **Name und Palette:** „TIU Compressed JPG“ passt zum Ordner und zur Benennungsregel, teilt aber das Partizip mit Compressed PDF. Neue Produktfamilie „Fotos“ → neue Farbe. | Name, Slug, Repo, Icon hängen daran. | Name **TIU Compressed JPG**. Palette ~~Ozeanblau/Himmelblau~~ → **geändert 2026-11-30: rote Palette wie Compressed PDF** (Wunsch des Inhabers). Icon: **Q6** – Hydraulikpresse fährt auf den Schriftzug „JPG“ herunter (Bewegungslinien; statt Foto-Symbol). In die Palettentabelle des Frameworks eintragen. |
| F2 | **Neue Abhängigkeiten** (Framework: nur nach Rückfrage): Bilddecoder und Qualitätsmaß. | Ohne Decoder keine PNG/TIFF/WebP-Eingabe; ohne Wahrnehmungsmaß keine automatische Qualitätswahl. | `zune-jpeg` (JPEG-Decoder, auch progressiv, liefert ICC/EXIF), `png`, `tiff` (wie Compressed PDF), `image-webp`, `gif` (optional), `jpeg-encoder` 0.7 (wie Compressed PDF, für M1), `ssimulacra2` (BSD-2, reines Rust, Wahrnehmungsmaß). Kein `image`-Sammelcrate, um fremden Code klein zu halten. Lizenz/Stand jeder Crate wird vor Aufnahme geprüft (`cargo deny`). |
| F3 | **HEIC/HEIF (iPhone-Fotos) und RAW:** Es gibt keinen brauchbaren reinen Rust-Decoder für HEIC (HEVC). | iPhone-Fotos sind ein häufiger Anwendungsfall. | **Nicht im MVP.** Später optional nur auf macOS über das System-Framework ImageIO (wie das Apple-Event-Modul in Compressed PDF: dünne `unsafe`-Schicht, in `CLAUDE.md` namentlich). RAW nicht. Nicht unterstützte Dateien werden gemeldet und übersprungen. |
| F4 | **Was, wenn das Ergebnis nicht kleiner wird** (Original ist schon stark komprimiert)? | Kommerzielle Optimierer melden dann „bereits optimiert“. | Ist die Ersparnis < 3 % (einstellbar), wird **keine** Datei geschrieben, Status „bereits optimal“. Ausgabe nie größer als das Original. |
| F5 | **Originale ersetzen?** Manche Optimierer überschreiben standardmäßig. | Framework: Original wird nie verändert. | Immer `<Name>-compressed.jpg` daneben, bei Kollision `-compressed-2.jpg` usw. Kein Überschreiben-Modus (Framework §1). |
| F6 | **Metadaten:** EXIF (Datum, Kamera, GPS), ICC-Farbprofil, XMP, IPTC. | ICC muss bleiben, sonst ändern sich Farben (Display-P3!). GPS ist privat. | ICC, EXIF (inkl. Orientierung), XMP, IPTC **unverändert übernehmen**; eingebettete EXIF-Vorschaubilder entfernen (spart oft 10–60 KB). Option „Metadaten entfernen (außer Farbprofil und Ausrichtung)“. Pixel werden **nie gedreht**: Orientierungs-Tag bleibt, Maße bleiben identisch. |
| F7 | **Eingaben mit Transparenz / 16 Bit / CMYK / Graustufen** | JPEG kann kein Alpha; CMYK-JPEGs sind selten. | Alpha → auf Weiß reduziert, mit Warnung. 16 Bit → 8 Bit. Graustufen → Graustufen-JPEG (1 Kanal, kleiner). CMYK-JPEG → bleibt CMYK (Koeffizienten-Weg, M4) oder wird übersprungen. |
| F8 | **Vorher/Nachher-Ansicht in der GUI:** Compressed PDF hat sie gestrichen; das Framework empfiehlt A/B, „wo es zum Produkt passt“. | Bei Fotos ist der Vergleich das Hauptargument. | Ja, aber schlank in M3: Klick auf eine Ergebniszeile öffnet einen Vergleich (Umschalten Original/Ergebnis per Taste oder Schieber, 100 %-Zoom, Ausschnitt verschiebbar). |
| F9 | **Format der Vergleichsbilder:** Du hast Vergleichsbilder (vermutlich Original + Ergebnis eines kommerziellen Optimierers). | Bestimmt den Aufbau von `tiu-compressed-jpg-eval`. | Ablage in `corpus/private/` (ignoriert), je Bild: `<name>.<ext>` (Original) und `<name>.ref.jpg`. Andere Namensschemata lassen sich per Regel abbilden – bitte Beispiel zeigen. Das Referenz-Programm ist auf diesem Mac installiert; fehlende Referenzen können damit erzeugt werden. |

Weitere Annahmen ohne Rückfrage:
- Deterministisch: gleiche Eingabe + Einstellungen → bytegleiches JPEG (Framework §1). Gilt auch für die Qualitätssuche (feste Reihenfolge, keine Zeit-Abbrüche).
- Ordner werden rekursiv eingelesen; bereits erzeugte `*-compressed.jpg` werden übersprungen.
- Mehrere Dateien parallel (rayon), eine fehlerhafte Datei bricht den Stapel nicht ab.

---

## 2. Verfahren

Ein Wahrnehmungs-Optimierer ist kein besserer Codec, sondern ein **Regelkreis**: Das Bild wird mehrfach mit unterschiedlicher Stärke kodiert, ein Wahrnehmungsmaß vergleicht jedes Ergebnis mit dem Original, gewählt wird die kleinste Datei, die die Qualitätsschwelle noch hält. Entscheidend ist, dass das Maß **lokal** urteilt (ein einzelner Himmel mit Banding oder ein Gesicht mit Blockartefakten verbietet die Stufe, auch wenn der Rest gut aussieht).

Unsere Bausteine, in der Reihenfolge ihres Nutzens:

1. **Qualitätssuche je Bild** (der Kern, ≈ 30–60 % Ersparnis gegenüber Kamera-JPEGs):
   - Parameter `q` (Skalierung der Quantisierungstabellen, 1–100).
   - Binärsuche/Goldene-Schnitt-Suche über `q` (≈ 6–8 Kodierungen), Startbereich 60–95.
   - Bei JPEG-Eingabe: Qualität des Originals aus seinen Quantisierungstabellen schätzen; Suche nie oberhalb dieser Qualität (sonst wird die Datei größer, ohne besser zu werden).
2. **Wahrnehmungsmaß mit lokalem Veto:**
   - Global: SSIMULACRA2 zwischen dekodiertem Original und Kandidat.
   - Lokal: Bild in Kacheln (z. B. 256 × 256) teilen, Maß je Kachel; entscheidend ist das 5-%-Perzentil der schlechtesten Kacheln, nicht der Mittelwert.
   - Zusätzlich ein Blockartefakt-Detektor für glatte Flächen (Kanten an 8×8-Grenzen in Bereichen geringer Varianz) – das ist die Schwachstelle reiner SSIM-Maße.
   - Schwellen je Profil (siehe unten), kalibriert am Vergleichskorpus gegen die Referenz.
3. **Entropie-Kodierung** (≈ 5–12 % ohne jeden Qualitätsverlust): optimierte Huffman-Tabellen, progressive Kodierung mit gut gewählten Scans. In M1 über `jpeg-encoder`, in M4 eigene Implementierung mit optimierten Scan-Skripten.
4. **Wahrnehmungsoptimierte Quantisierungstabellen** (≈ 5–10 %): statt der Annex-K-Tabellen von 1992 besser abgestimmte Tabellen (Ansatz wie mozjpeg/jpegli); getrennt für Luma und Chroma, eigene Skalierung für Chroma.
5. **Chroma-Unterabtastung je Bild entscheiden:** 4:2:0 kodiert Farbe in halber Auflösung (kleiner), zerstört aber rote Schrift, Logos, Grafiken. Beide Varianten in die Suche, das Maß entscheidet.
6. **Trellis-Quantisierung** (≈ 5–10 %, M4, Eigenimplementierung): Koeffizienten nicht stur runden, sondern Rate-Distortion-optimal wählen (nahe Null → Null, wenn das Bits spart und kaum Fehler kostet). Das ist der Hauptvorteil von mozjpeg; reines Rust gibt es dafür nicht brauchbar → selbst schreiben.
7. **Verlustfreier Weg für JPEG-Eingaben** (M4): DCT-Koeffizienten direkt aus der Datei lesen (eigener Entropie-Decoder) und nur neu entropiekodieren (wie `jpegtran -optimize -progressive`). Garantiert pixelidentisch, typisch 3–10 % kleiner. Wird gewählt, wenn die verlustbehaftete Suche keinen nennenswerten Gewinn bringt, und ist als Profil „Verlustfrei“ wählbar.

**Profile** (TOML, wie Compressed PDF, jeder Parameter einstellbar):

| Profil | Bedeutung | Schwelle (Startwert, wird kalibriert) |
|---|---|---|
| `lossless` | nur verlustfrei neu kodieren (nur JPEG-Eingaben; andere → `best`) | pixelidentisch |
| `best` | visuell verlustfrei auch bei 200 % Zoom | SSIMULACRA2 global ≥ 90, Kacheln ≥ 85 |
| `standard` (Vorgabe) | bei 100 % nicht unterscheidbar | ≥ 85 / ≥ 78 |
| `small` | kleinere Dateien, Unterschiede nur im direkten Vergleich | ≥ 78 / ≥ 70 |

---

## 3. Crate-Auswahl und Eigenimplementierungen

| Zweck | Wahl | Bemerkung |
|---|---|---|
| GUI, Dialoge, CLI, Fehler, Konfig, Parallelität | `eframe` 0.37, `rfd` 0.18, `clap` 4.6, `thiserror`/`anyhow`, `serde`/`toml`/`serde_json`, `rayon` | Framework-Standard |
| JPEG lesen | `zune-jpeg` | schnell, progressive JPEGs, CMYK; liefert ICC/EXIF |
| PNG / TIFF lesen | `png` 0.18, `tiff` 0.11 | wie Compressed PDF |
| WebP / GIF / BMP lesen | `image-webp`, `gif`; BMP selbst (≈ 150 Zeilen) | reines Rust |
| JPEG schreiben | M1: `jpeg-encoder` 0.7 (optimierte Huffman, progressiv, eigene Tabellen) · M4: eigener Encoder mit Trellis | Eigenbau, weil Trellis/Scan-Optimierung fehlt |
| Metadaten | **selbst**: JPEG-Marker (APP1 EXIF/XMP, APP2 ICC, APP13 IPTC) kopieren; EXIF-Vorschau aus IFD1 entfernen; ICC aus PNG (`iCCP`)/TIFF/WebP übernehmen | klein, voll unter Kontrolle |
| Wahrnehmungsmaß | `ssimulacra2` (BSD-2) | Alternative: eigenes Butteraugli-artiges Maß, falls Laufzeit zu hoch |
| Koeffizienten-Decoder (verlustfreier Weg) | **selbst** (Huffman, baseline + progressiv, Restart-Marker) | ≈ 800 Zeilen; `jpegtran`/`djpeg` (Homebrew) nur als Testorakel, nie ausgeliefert |

Entwicklungswerkzeuge zur Gegenprüfung (nie im Produkt): `cjpeg`/`jpegtran`/`djpeg` aus Homebrew, Referenz-Optimierer.

---

## 4. Workspace- und Modulstruktur

Angelegt mit `Dokumentation/neues-projekt.sh` (Achtung: Das Skript verlangt einen leeren Zielordner – `PLAN.md` vorher kurz verschieben).

```
tiu-compressed-jpg-cli ──┐
tiu-compressed-jpg-gui ──┴─> tiu-compressed-jpg-engine ──> tiu-compressed-jpg-codec ─┐
                          ├─> tiu-compressed-jpg-io ─────────────────────────┼─> tiu-compressed-jpg-core
                          └─> tiu-compressed-jpg-metric ─────────────────────┘
tiu-compressed-jpg-eval (tools/, nie ausgeliefert)
```

| Crate | Aufgabe |
|---|---|
| `-core` | `Image8` (RGB/Gray, 8 Bit), `Metadata`, `Config`/Profile, `CancelToken`, `Progress`, Fehlertypen. Keine I/O. |
| `-io` | Decoder (JPEG/PNG/TIFF/WebP/GIF/BMP), Metadaten lesen/schreiben, Ausgabepfad `<name>-compressed.jpg`, atomares Schreiben (`*.part` → umbenennen). |
| `-codec` | JPEG-Encoder-Schicht (M1 `jpeg-encoder`, M4 eigener mit Trellis), Quantisierungstabellen, Qualitätsschätzung aus Tabellen, Koeffizienten-Transcoder. |
| `-metric` | SSIMULACRA2 global + Kacheln, Blockartefakt-Detektor, `Verdict { global, tile_p5, blockiness, pass }`. |
| `-engine` | `job::run_job`: pro Datei laden → Kandidaten suchen → bestes Ergebnis schreiben → `FileReport`. Eingebaute Profile `profiles/*.toml`. Von CLI und GUI gemeinsam genutzt. |
| `-cli` | `tiu-compressed-jpg compress <dateien|ordner> [-p standard] [-o …] [--strip-metadata] [--report json]`, `dump-config`. |
| `-gui` | eframe/egui nach Framework §6 (Vorlagen `theme.rs`, `i18n.rs`, `flags.rs`, `header.rs`), `open_files.rs` aus Compressed PDF (Drop aufs Icon), `settings.rs`, Vergleichsansicht (M3). |
| `tools/tiu-compressed-jpg-eval` | Korpus-Läufe, Vergleich mit der Referenz, A/B zwischen Versionen (§7). |

---

## 5. Datenfluss einer Datei

1. Laden → `Image8` + `Metadata` (ICC, EXIF, XMP, IPTC, Orientierung) + bei JPEG: Quantisierungstabellen, Unterabtastung, Dateigröße.
2. Normalisieren: Alpha auf Weiß, 16 → 8 Bit, Palette → RGB, nahezu graue RGB-Bilder → Graustufen. **Maße unverändert** (Test erzwingt das).
3. Referenz für das Maß = dekodierte Pixel des Originals.
4. Suche: für `subsampling ∈ {4:2:0, 4:4:4}` × `q` (Binärsuche) kodieren → dekodieren → `Verdict`. Für die Geschwindigkeit wird zuerst auf repräsentativen Ausschnitten (z. B. 8 Kacheln mit höchster/geringster Textur) vorgesucht, die Endentscheidung immer auf dem ganzen Bild.
5. Kleinster Kandidat mit `pass` gewinnt; bei JPEG-Eingabe zusätzlich der verlustfreie Kandidat (M4).
6. Gewinn < Mindestersparnis → „bereits optimal“, keine Datei. Sonst Metadaten einfügen, als `*.part` schreiben, umbenennen.
7. `FileReport { vorher, nachher, faktor, q, subsampling, score, status }` an CLI/GUI.

Erwartete Laufzeit (Zielwert): 24-Megapixel-Foto ≤ 3 s auf Apple Silicon (8 Kodierungen + Maß auf Ausschnitten, 1 Vollbild-Prüfung).

---

## 6. GUI

Nach Framework §6, Aufbau wie Compressed PDF:

- **Kopfzeile:** Icon, „TIU Compressed JPG“, Untertitel mit Hover-Erklärung (EN/DE), Website-Link (Phase 1: Repo), DE/EN-Flaggen; Startsprache Englisch.
- **(1) Dateien:** großes Drop-Feld (Dateien und Ordner), Knopf „Dateien laden …“, Drop aufs App-Icon.
- **(2) Einstellungen:** Profilwahl (`lossless`/`best`/`standard`/`small`), Schalter „Metadaten entfernen“, aufklappbare Feineinstellungen (Schwellen, Mindestersparnis, Unterabtastung erzwingen, Threads); gespeichert in `<Konfig-Ordner>/tiu-compressed-jpg/settings.toml`, eigene Profile möglich.
- **(3) Ergebnis:** Liste je Datei: Name, vorher → nachher, Ersparnis in % und Faktor, Status (OK / bereits optimal / Fehler); Summenzeile. Klick → Vergleichsansicht (M3).
- **Untere Leiste:** Fortschritt, Abbrechen, Hauptknopf „Komprimieren“.
- Pflicht: `tests/accessibility.rs` (beide Sprachen), `examples/screenshots.rs`.

---

## 7. Bewertung und Vergleich mit der Referenz

`tiu-compressed-jpg-eval` (Werkzeug, nie ausgeliefert):

- `run corpus/private -p standard -o results/x` – je Bild: Größe Original / unser Ergebnis / Referenz, SSIMULACRA2 global und Kachel-Perzentil gegen das Original, PSNR, gewählte `q`/Unterabtastung, Laufzeit → `results.json` + `report.md`.
- `ab results/a results/b` – Vergleich zweier Versionen; `check` → Exit 1 bei Rückschritt.
- `--save-crops`: je Bild die drei schlechtesten Kacheln von Original / uns / Referenz nebeneinander als PNG für die Sichtprüfung.

**Abnahmekriterien (auf deinem Vergleichskorpus, Profil `standard`):**
1. Maße und Ausrichtung aller Ausgaben identisch mit dem Original; ICC-Profil vorhanden, wenn das Original eins hatte.
2. Median-Größe ≤ 105 % der Referenz (M1-Ziel ≤ 115 %, nach M4 ≤ 100 %).
3. Qualität nicht schlechter als die Referenz: Kachel-Perzentil ≥ Referenz-Wert − 1 bei ≥ 90 % der Bilder.
4. Sichtprüfung der schlechtesten 10 Bilder bei 100 % ohne auffällige Artefakte (durch dich).

Öffentliche Testbilder für Unit-Tests: synthetisch erzeugt (Verläufe, Text, Rauschen, Kanten); ein fiktives Beispielfoto für `docs/sample/` erst in Phase 2. Keine privaten Fotos ins Repo.

---

## 8. Meilensteine

| M | Inhalt | Fertig, wenn |
|---|---|---|
| **M0 Projekt anlegen** | `neues-projekt.sh`, `CLAUDE.md`, Workspace-Gerüst, `deny.toml`, kurzes README EN/DE (Phase 1), Palette ins Framework, Icon-Entwürfe, `git init`; öffentliches Repo `Marduk4all/tiu-compressed-jpg` **nach deiner Bestätigung**. Vergleichsbilder nach `corpus/private/`. | Pflicht-Befehle grün, Icon gewählt |
| **M1 Kern + CLI** | Decoder, Metadaten-Durchreichen, `jpeg-encoder` mit optimierter Huffman/progressiv, Qualitätssuche mit SSIMULACRA2 global + Kacheln, Profile, Namensschema, „bereits optimal“. | CLI läuft auf dem Korpus, Kriterium 1 erfüllt, Größe ≤ 115 % der Referenz |
| **M2 Bewertung** | `tiu-compressed-jpg-eval run/ab/check`, Crops, Kalibrierung der Schwellen gegen die Referenz, Blockartefakt-Detektor, 4:2:0/4:4:4-Entscheidung. | Bericht über den Korpus, Kriterium 3 erfüllt |
| **M3 GUI** | Komplette GUI nach §6, Drop aufs Icon, Einstellungen speichern, Vergleichsansicht, Barrierefreiheitstest, Screenshots, `macos-app.sh`. | App läuft auf macOS, Test grün |
| **M4 Mehr Kompression** | Eigener Encoder: Wahrnehmungs-Quanttabellen, Trellis-Quantisierung, optimierte progressive Scans; Koeffizienten-Transcoder (`lossless`-Profil, CMYK). Regelmäßig mit `eval check` gegen M2. | Größe ≤ 100 % der Referenz bei gleicher Qualität |
| **M5 Auslieferung** | CI/Release-Workflows (Universal-Binary, Windows x64/ARM64, Linux glibc + musl-CLI), `THIRD_PARTY_LICENSES.txt`, Prototyp-Release `v0.1.0`. Optional: HEIC über ImageIO (macOS). | Release startet auf allen drei Plattformen |
| Phase 2 | Website, volle Doku, Social Preview, Familien-Menüs – **nur nach deiner ausdrücklichen Freigabe** (Framework §10). | |

---

## 9. Risiken

| Risiko | Gegenmaßnahme |
|---|---|
| SSIMULACRA2 bewertet manche Artefakte (Banding in Himmel, Blockkanten) zu mild | Kachel-Perzentil statt Mittelwert, eigener Blockartefakt-Detektor, Kalibrierung an den schlechtesten Referenz-Vergleichskacheln |
| Laufzeit (8+ Kodierungen + Maß bei 24–50 MP) | Vorsuche auf Ausschnitten, Maß auf halber Auflösung für die Grobsuche, rayon über Dateien |
| Referenz-Größe nur mit Trellis/eigenen Tabellen erreichbar | M4 eingeplant; M1-Ziel bewusst bei ≤ 115 % |
| Farbverschiebung durch verlorenes ICC-Profil | ICC immer übernehmen, Test mit Display-P3-Bild |
| Erneutes Komprimieren eigener Ausgaben verschlechtert schleichend | `-compressed.jpg` überspringen; Qualitätsdeckel aus geschätzter Original-Qualität; Referenz ist immer die gegebene Datei |
| Abhängigkeit `ssimulacra2` passt nicht (Lizenz, Laufzeit, Wartung) | eigenes Maß (SSIM in XYB-Farbraum, Kacheln) als Ersatz ≈ 400 Zeilen |
