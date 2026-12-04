# TIU Compressed JPG

*TIU = „Tools I Use“.*

**Intelligente, wahrnehmungsgesteuerte JPEG-Optimierung: Fotos oft etwa halb so groß ohne sichtbaren Verlust – gleiche Pixelmaße, Metadaten und Farbprofil bleiben. Kostenlos, Open Source und offline.**

[![Release](https://img.shields.io/github/v/release/Marduk4all/tiu-compressed-jpg)](https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest)
[![CI](https://github.com/Marduk4all/tiu-compressed-jpg/actions/workflows/ci.yml/badge.svg)](https://github.com/Marduk4all/tiu-compressed-jpg/actions/workflows/ci.yml)
[![Lizenz: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#lizenz)
![Plattformen](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey)

[English](README.md) · **Deutsch**

Fotos aus der Kamera werden in sehr hoher Qualität gespeichert – viel höher, als irgendjemand sehen kann. Sie mit einer festen Qualitätsstufe neu zu speichern, ist Glückssache: zu stark für ein Porträt mit glatter Haut, verschwenderisch für eine detailreiche Landschaft. TIU Compressed JPG entscheidet **je Foto**:

- **Ausprobieren:** Jedes Foto wird in vielen Qualitätsstufen kodiert – JPEGs direkt auf ihren DCT-Koeffizienten.
- **Vergleichen:** Jeder Versuch wird Kachel für Kachel mit einem Wahrnehmungsmaß (SSIMULACRA2) gegen das Original geprüft, mit strengeren Grenzen für glatte Flächen und einer eigenen Farbprüfung (ΔE 2000).
- **Das Kleinste behalten:** Die kleinste Datei, die alle Prüfungen besteht, gewinnt. Pixelmaße, EXIF, XMP, IPTC und Farbprofil bleiben.

Deine Fotos verlassen nie deinen Rechner.

<p align="center">
  <img src="docs/images/comparison-de.png" alt="Ein Kamerafoto (1,79 MB) und das Ergebnis von TIU Compressed JPG (874 KB) als 1:1-Ausschnitte einer roten Scheune und eines Wolkenhimmels, die gleich aussehen; der achtfach verstärkte Unterschied zeigt nur feines graues Rauschen">
</p>

<p align="center">
  <img src="docs/images/gui-start-de.png" width="420" alt="Desktop-App TIU Compressed JPG: große Ablagefläche, Profilauswahl und Schalter für die Qualitätskontrolle">
  <img src="docs/images/gui-result-de.png" width="420" alt="TIU Compressed JPG nach mehreren Fotos: Größe vorher und nachher, Farbabweichung und PSNR mit Ampel und eine Schaltfläche Vergleichen je Foto">
</p>

<p align="center">
  <a href="https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest"><b>⬇ Neueste Version herunterladen</b></a> ·
  <a href="https://marduk4all.github.io/tiu-compressed-jpg/de/">Website</a> ·
  <a href="docs/ANLEITUNG.md">Bedienungsanleitung</a> ·
  <a href="#schnellstart">Schnellstart</a>
</p>

---

## Ergebnisse

| Fotos | Original | TIU Compressed JPG (`standard`) | Ersparnis |
|---|---|---|---|
| Fiktives Beispielfoto ([docs/sample](docs/sample/sample-photo.jpg)), 6 MP, Kamera-JPEG Qualität 95 | 1,79 MB | 874 KB | −52 % |
| 19 echte Kamera-JPEGs von mehreren Kameras | 155 MB | 87 MB | −44 % (10–64 % je Foto) |

Alle Ergebnisse halten die Schwellen des Profils `standard`; die Farbabweichung bleibt bei 99 % aller 8×8-Blöcke unter ΔE 1,2 – deutlich unter der Merklichkeitsschwelle von etwa 2,3. Gemessen mit [`tiu-compressed-jpg-eval`](#für-entwickler).

## Einsatzbereiche

- **Fotosammlungen:** Jahre an Kamerafotos auf einem Bruchteil des Platzes, die Originale bleiben, bis du entscheidest.
- **Websites und Shops:** schnellere Seiten ohne sichtbar schlechtere Bilder; gleiche Pixelmaße, das Layout bleibt.
- **E-Mail und Teilen:** mehr Fotos unter der Anhangsgrenze.
- **Cloud und Backups:** weniger Speicher zu bezahlen und hochzuladen; die Kommandozeile passt zu Skripten und geplanten Aufgaben.

## Funktionen

- **Qualität je Foto:** die stärkste Kompression, die jedes Foto verträgt – gemessen, nicht geschätzt. Die Farbauflösung (4:2:0, 4:2:2, 4:4:4 und die Farbquantisierung) wird eigens gewählt.
- **Sonst ändert sich nichts:** gleiche Pixelmaße, nie gedreht (das Ausrichtungs-Tag bleibt). EXIF, XMP, IPTC und das ICC-Farbprofil bleiben; auf Wunsch Metadaten entfernen (Farbprofil und Ausrichtung bleiben).
- **JPEG-Eingaben auf Koeffizientenebene:** JPEGs werden direkt auf ihren DCT-Koeffizienten neu quantisiert – kein zweites Runden über Pixel, Farben und Farbebenen bleiben exakt.
- **Nie größer:** Wäre die Ersparnis unter 3 %, wird nichts geschrieben („bereits optimal“).
- **Profil Verlustfrei:** verpackt JPEGs Pixel für Pixel identisch neu, mit optimierten Huffman-Tabellen und progressiven Scans.
- **Qualitätskontrolle:** Farbabweichung (ΔE) und PSNR je Foto mit grüner, gelber oder roter Ampel, dazu eine Vorher-Nachher-Ansicht mit Zoom.
- **Stapel:** viele Fotos oder ganze Ordner auf das Fenster oder das Programmsymbol ziehen. Ergebnisse landen im Unterordner `TIU Compressed JPG` als `<Name>_c.jpg` (`_c-2.jpg` …); Originale werden nie verändert oder überschrieben.
- **Viele Formate:** JPEG, PNG, TIFF, WebP, GIF, BMP hinein – ein Standard-JPEG heraus.
- **PDF zu JPG:** aus jeder PDF wird ein Ordner mit einem JPEG je Seite, in der Auflösung des Originals (siehe [Anleitung](docs/ANLEITUNG.md#pdf-zu-jpg)).
- **Deterministisch und offline:** gleiche Eingabe, gleiche Ausgabe, Byte für Byte, auf jedem System und mit beliebig vielen Threads. Kein Konto, kein Hochladen, keine Telemetrie.
- **Reines Rust:** ein Programm je Plattform, keine externen Werkzeuge.

## Profile

| Profil | Beispielfoto | Einsatz |
|---|---|---|
| `lossless` (Verlustfrei) | 1,68 MB (−6 %) | pixelgenau, verpackt nur JPEGs neu |
| `best` (Beste Qualität) | 1,29 MB (−28 %) | unsichtbar auch bei 200 % Vergrößerung |
| `standard` (Voreinstellung) | 874 KB (−52 %) | bei 100 % nicht unterscheidbar |
| `small` (Klein) | 547 KB (−70 %) | Unterschiede nur im direkten Vergleich |

Jede Schwelle lässt sich in der App unter *Feineinstellungen* anpassen, auf der Kommandozeile mit `dump-config` und `-c`.

## Schnellstart

1. Das Archiv für dein System [herunterladen](https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest) und entpacken. Unter macOS **TIU Compressed JPG.app** in den Programme-Ordner ziehen und einmal freigeben, siehe [macOS: erster Start](#macos-erster-start).
2. Fotos oder Ordner auf das Fenster (oder das Programmsymbol) ziehen oder **Dateien laden …** klicken. Die Kompression startet sofort.
3. Fertig: Aus `urlaub.jpg` wird `TIU Compressed JPG/urlaub_c.jpg` im selben Ordner.

| Dein Rechner | Dateiname endet auf |
|---|---|
| Mac (jedes Modell) | `-macos.tar.gz` |
| Windows 10/11 (Intel/AMD) | `-windows-x64.zip` |
| Windows 11 auf ARM | `-windows-arm64.zip` |
| Linux-Desktop | `-linux-x64.tar.gz` |
| Linux-Server / Docker, nur Kommandozeile | `-linux-x64-cli-only.tar.gz` |

### macOS: erster Start

Die Programme sind nicht von Apple beglaubigt (keine kostenpflichtige Entwicklersignatur), darum blockiert macOS sie beim ersten Start. Gib die App einmal frei, auf einem der beiden Wege:

- **Systemeinstellungen** (ab macOS 15): die App öffnen und die Warnung mit *Fertig* schließen. Dann *Systemeinstellungen → Datenschutz & Sicherheit* öffnen, neben der Meldung zu TIU Compressed JPG auf *Dennoch öffnen* klicken und mit Passwort oder Touch ID bestätigen. Bis macOS 14: Rechtsklick auf die App → *Öffnen* → *Öffnen*.
- **Terminal:** die Quarantäne-Markierung entfernen:

```bash
xattr -dr com.apple.quarantine "/Applications/TIU Compressed JPG.app"
xattr -d com.apple.quarantine ./tiu-compressed-jpg      # Kommandozeilenprogramm, im entpackten Ordner
```

### Kommandozeile

```bash
tiu-compressed-jpg compress fotos/                      # → fotos/TIU Compressed JPG/*_c.jpg (rekursiv)
tiu-compressed-jpg compress -p best a.jpg b.png c.tif   # strengeres Profil, mehrere Dateien
tiu-compressed-jpg compress foto.jpg -o klein.jpg       # Ausgabedatei wählen (nur eine Eingabe)
tiu-compressed-jpg compress -p lossless *.jpg           # pixelgenau neu verpacken
tiu-compressed-jpg compress --strip-metadata *.jpg      # Metadaten entfernen (Farbprofil und Ausrichtung bleiben)
tiu-compressed-jpg dump-config standard > meins.toml    # alle Parameter als TOML
tiu-compressed-jpg compress -c meins.toml fotos/        # eigene Einstellungen
```

## So funktioniert es

1. **Laden:** JPEG (zusätzlich als DCT-Koeffizienten), PNG, TIFF, WebP, GIF, BMP; Transparenz wird auf Weiß gelegt, 16 Bit werden zu 8 Bit, Graustufen bleiben Graustufen.
2. **Probekacheln:** 48 repräsentative Kacheln von 256 Pixeln – vom glatten Himmel bis zum feinen Detail – werden am JPEG-Blockraster ausgeschnitten.
3. **Suche:** Eine Binärsuche über die Skalierung der Quantisierungstabellen findet die stärkste Kompression, bei der jede Probekachel über den Schwellen bleibt (SSIMULACRA2 im Mittel und im 5-%-Perzentil, strenger für glatte Kacheln) und die Farbabweichung im Rahmen bleibt – für drei Verhältnisse von Farb- zu Helligkeitskompression.
4. **Vollprüfung:** Das ganze Foto wird kodiert und Kachel für Kachel geprüft; fällt es durch, wird die Qualität angehoben und erneut verfeinert.
5. **Schreiben:** Der Gewinner wird aus seinen Koeffizienten neu entropiekodiert – optimierte Huffman-Tabellen und progressive Scans – und die Metadaten werden eingesetzt. Die Datei entsteht erst als `*.part` und wird nach dem Schreiben umbenannt.

Plan, Messungen und Entwurfsentscheidungen: [PLAN.md](PLAN.md).

## FAQ

**Ist das nicht einfach eine niedrigere JPEG-Qualität?** Nein. Eine feste Stufe ist für manche Fotos zu stark und für andere zu schwach. TIU Compressed JPG probiert je Foto viele Stufen, vergleicht jedes Ergebnis mit dem Original und behält das kleinste, das noch gleich aussieht.

**Werden meine Fotos verkleinert oder gedreht?** Nein. Pixelmaße, Ausrichtung, Metadaten und Farbprofil bleiben. Nur ein eingebettetes Vorschaubild mancher Kameras (MPF) fällt weg – es würde sonst einen großen Teil der Ersparnis auffressen.

**Sieht man den Unterschied?** Mit `standard` nicht bei 100 % Vergrößerung, mit `best` nicht einmal bei 200 %. Prüf es selbst mit der Schaltfläche *Vergleichen*.

**Warum ist ein Foto „bereits optimal“?** Die Ersparnis läge unter 3 %, darum wird nichts geschrieben. Mit dem Profil `lossless` gibt es oft noch eine kleine, pixelgenaue Ersparnis.

**macOS sagt, die App kann nicht geöffnet werden?** Sie ist nicht von Apple beglaubigt. Einmal unter Systemeinstellungen → Datenschutz & Sicherheit → *Dennoch öffnen* freigeben, oder `xattr -dr com.apple.quarantine "/Applications/TIU Compressed JPG.app"` ausführen. Details: [macOS: erster Start](#macos-erster-start).

**Läuft es offline?** Ja, vollständig. Kein Konto, kein Hochladen, keine Telemetrie.

## Für Entwickler

```bash
cargo build --release
cargo test --workspace
cargo run --release -p tiu-compressed-jpg-eval -- run meine-fotos/ -p standard -o results/basis   # Größe, SSIMULACRA2, PSNR, ΔE je Foto
cargo run --release -p tiu-compressed-jpg-eval -- ab results/basis results/neu                    # A/B-Bericht
```

Siehe [CONTRIBUTING.md](CONTRIBUTING.md) (Englisch). Plan und Entwurfsentscheidungen: [PLAN.md](PLAN.md), [docs/adr](docs/adr/).

## Lizenz

TIU Compressed JPG ist freie Software, wahlweise unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE), privat und gewerblich nutzbar. Lizenzen der verwendeten Bibliotheken: [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Weitere Projekte desselben Autors: [TIU Compressed PDF](https://marduk4all.github.io/tiu-compressed-pdf/de/) · [TIU Audio Leveler](https://marduk4all.github.io/tiu-audio-leveler/de/) · [TIU Audio Ducker](https://marduk4all.github.io/tiu-audio-ducker/de/)
