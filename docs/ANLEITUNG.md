# TIU Compressed JPG – Bedienungsanleitung

[English](GUIDE.md)

## Installieren

Das Archiv für dein System von der [Release-Seite](https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest) herunterladen und entpacken.

- **macOS:** **TIU Compressed JPG.app** in den Programme-Ordner ziehen. Beim ersten Start blockiert macOS die App, weil sie nicht beglaubigt ist – siehe [macOS: App beim ersten Start freigeben](#macos-app-beim-ersten-start-freigeben).
- **Windows:** `tiu-compressed-jpg-gui.exe` starten. Warnt SmartScreen, **Weitere Informationen → Trotzdem ausführen** wählen.
- **Linux:** `tiu-compressed-jpg-gui` starten, oder aus dem Quellcode `scripts/linux-desktop.sh` ausführen – das legt einen Startmenü-Eintrag mit Symbol an.

Das Kommandozeilenprogramm `tiu-compressed-jpg` liegt jedem Archiv bei.

### macOS: App beim ersten Start freigeben

TIU Compressed JPG ist kostenlos und wird aus dem öffentlichen Quellcode gebaut. Die Programme tragen keine kostenpflichtige Apple-Developer-ID-Signatur und sind nicht von Apple beglaubigt (notarisiert). Darum blockiert macOS sie beim ersten Start mit einer Meldung wie *„Apple konnte nicht überprüfen, ob ‚TIU Compressed JPG‘ frei von Schadsoftware ist“* und markiert alles, was aus dem Internet geladen wurde, mit einer Quarantäne-Kennung. Du musst die App nur einmal freigeben, danach startet sie normal. Vorher kannst du den Download mit `SHA256SUMS.txt` prüfen.

**Weg 1 – Systemeinstellungen (ohne Terminal):**

1. `TIU Compressed JPG.app` in den Programme-Ordner ziehen und doppelklicken. Die Warnung mit **Fertig** schließen (nicht *In den Papierkorb legen*).
2. **Systemeinstellungen → Datenschutz & Sicherheit** öffnen und nach unten zu **Sicherheit** scrollen.
3. Neben *„TIU Compressed JPG“ wurde blockiert …* auf **Dennoch öffnen** klicken und mit Passwort oder Touch ID bestätigen.
4. Im nächsten Dialog noch einmal **Dennoch öffnen** klicken. Ab jetzt startet die App mit einem Doppelklick.

Bis macOS 14 Sonoma geht es schneller: mit gedrückter Ctrl-Taste (Rechtsklick) auf die App klicken → **Öffnen** → **Öffnen**.

**Weg 2 – Terminal:** die Quarantäne-Kennung entfernen.

```bash
# App im Programme-Ordner
xattr -dr com.apple.quarantine "/Applications/TIU Compressed JPG.app"
# Kommandozeilenprogramm, im entpackten Ordner
xattr -d com.apple.quarantine ./tiu-compressed-jpg
```

Tipp: `xattr -dr com.apple.quarantine ` (mit Leerzeichen am Ende) tippen und die App aus dem Finder ins Terminal-Fenster ziehen – der Pfad wird eingefügt. `xattr -l "/Applications/TIU Compressed JPG.app"` zeigt, ob die Kennung weg ist.

## Desktop-App

1. **Fotos hinzufügen:** Fotos oder ganze Ordner (samt Unterordnern) auf die große Ablagefläche oder das Programmsymbol (Finder, Dock) ziehen oder **Dateien laden …** klicken. Die Kompression startet sofort.
2. **Ergebnis:** Aus jedem Foto wird `<Name>_c.jpg` im Unterordner `TIU Compressed JPG` neben dem Original. Gibt es den Namen schon, wird `_c-2.jpg` usw. verwendet; nichts wird überschrieben, Originale bleiben unverändert. Beim Durchsuchen eines Ordners werden Ordner namens `TIU Compressed JPG` übersprungen, Ergebnisse werden also nicht versehentlich doppelt komprimiert. Ein direkt abgelegtes Ergebnis (etwa eine Seite aus einer PDF) wird erneut bearbeitet, mit Warnung: Jeder weitere Durchlauf verliert Qualität, die Verluste addieren sich, und ΔE/PSNR vergleichen nur mit der abgelegten Datei, nicht mit dem Original. Erkannt werden Ergebnisse an einem kurzen Kommentar im JPEG (er bleibt auch beim Entfernen der Metadaten). Für kleinere Dateien besser das Original mit `small` komprimieren.
3. **Stand:** Die Liste zeigt jedes Foto mit Größe vorher → nachher und Ersparnis. Mit eingeschalteter Qualitätskontrolle auch Farbabweichung (ΔE) und PSNR mit Ampel. Die Leiste unten zeigt, wie viele Fotos fertig sind und wie viel Platz bisher gespart wurde.
4. **Abbrechen** stoppt sofort; laufende Fotos werden als abgebrochen markiert, halb geschriebene Dateien bleiben nicht zurück. **Abgebrochene fortsetzen** bearbeitet den Rest. **Liste leeren** leert die Liste.
5. **Sprache:** EN / DE oben rechts.

### Qualitätskontrolle und Ampel

Mit eingeschalteter *Qualitätskontrolle* (Voreinstellung) wird jedes Ergebnis noch einmal mit dem Original verglichen:

| | ΔE (Farbabweichung, 99 % der Blöcke) | PSNR (Helligkeit) |
|---|---|---|
| 🟢 in Ordnung | bis 1,5 | ab 36 dB |
| 🟡 grenzwertig | bis 2,3 | ab 32 dB |
| 🔴 Warnung | über 2,3 | unter 32 dB |

ΔE 2000 um 2,3 ist etwa die kleinste Farbabweichung, die Menschen im direkten Vergleich bemerken. PSNR ist ein technisches Maß: Niedrige Werte können auch von entferntem feinem Rauschen kommen. Ist ein Foto gelb oder rot, schau es mit **Vergleichen** an. Bei sehr großen Stapeln spart das Abschalten etwas Zeit.

### Vergleichen

**Vergleichen** öffnet Original und Ergebnis an derselben Stelle, pixelgenau mit 100, 200 oder 400 %:

- **Nebeneinander**, **Umschalten** (Original und Ergebnis an derselben Stelle wechseln) oder **Differenz ×8** (grau = gleich).
- In der Übersicht oben links klicken oder ziehen, um die Stelle zu wählen; in den Ausschnitten verschiebt Ziehen die Stelle.

### Einstellungen

- **Profil:**

| Profil | Einsatz |
|---|---|
| `lossless` (Verlustfrei) | pixelgenau; verpackt nur JPEGs neu (andere Formate werden mit den Schwellen von `best` umgewandelt) |
| `best` (Beste Qualität) | unsichtbar auch bei 200 % Vergrößerung |
| `standard` | bei 100 % nicht unterscheidbar (Voreinstellung) |
| `small` (Klein) | Unterschiede nur im direkten Vergleich |

- **Metadaten entfernen:** entfernt EXIF, XMP und IPTC (z. B. Kamera, GPS-Position). Farbprofil und Ausrichtung bleiben immer, sonst änderten sich Farben oder Drehung.
- **Qualitätskontrolle:** siehe oben.
- **Feineinstellungen** zeigen die Werte des Profils:
  - *Qualität im Mittel (SSIMULACRA2)* und *Qualität der schlechtesten Stellen* – die Schwellen, die jedes Ergebnis erreichen muss (höher = größere Dateien, bessere Qualität).
  - *Zuschlag für glatte Flächen* – wie viel besser glatte Kacheln (Himmel, Haut) sein müssen.
  - *Farbgrenze ΔE (99 % der Blöcke)* – der Farb-Wächter.
  - *Mindestersparnis in %* – darunter wird nichts geschrieben („bereits optimal“).
  - *Bilder gleichzeitig* – wie viele Fotos parallel bearbeitet werden (jedes nutzt zusätzlich alle Kerne).
  - *Farbauflösung* – automatisch (wie Original) oder fest 4:2:0, 4:2:2, 4:4:4.
  - **Profilwerte wiederherstellen** nimmt deine Änderungen zurück.

Die Einstellungen werden automatisch gespeichert in `~/Library/Application Support/tiu-compressed-jpg/settings.toml` (macOS), `~/.config/tiu-compressed-jpg/settings.toml` (Linux) bzw. `%APPDATA%\tiu-compressed-jpg\settings.toml` (Windows).

## Kommandozeile

```bash
tiu-compressed-jpg compress foto.jpg                      # → TIU Compressed JPG/foto_c.jpg
tiu-compressed-jpg compress fotos/                        # ganzer Ordner samt Unterordnern
tiu-compressed-jpg compress -p best a.jpg b.png c.tif     # anderes Profil, mehrere Dateien
tiu-compressed-jpg compress foto.jpg -o klein.jpg         # Ausgabedatei festlegen (nur eine Eingabe)
tiu-compressed-jpg compress --strip-metadata *.jpg        # Metadaten entfernen (Farbprofil und Ausrichtung bleiben)
tiu-compressed-jpg compress --no-quality-check fotos/     # ohne ΔE/PSNR-Messung
tiu-compressed-jpg dump-config standard > meins.toml      # alle Parameter als TOML
tiu-compressed-jpg compress -c meins.toml fotos/          # eigene Einstellungen
```

Jede Zeile des Berichts zeigt Größe vorher → nachher, die gewählte Qualität, die Farbauflösung, die Werte des Wahrnehmungsmaßes und – mit Qualitätskontrolle – ΔE und PSNR.

Rückgabewert: 0 = alle Dateien in Ordnung, 1 = mindestens eine Datei fehlgeschlagen, 2 = Bedienfehler.

## Unterstützte Eingaben

| Format | Hinweise |
|---|---|
| JPEG | Baseline und progressiv, 8 Bit, Grau oder Farbe; direkt auf den Koeffizienten neu quantisiert (wenn die Farbauflösung gleich bleibt) |
| PNG | 8 und 16 Bit, mit Transparenz (auf Weiß gelegt) |
| TIFF | 8 und 16 Bit; bei mehrseitigen Dateien die erste Seite |
| WebP | verlustbehaftet und verlustfrei; bei Animationen das erste Bild |
| GIF | bei Animationen das erste Bild |
| BMP | unkomprimiert 24/32 Bit oder 8 Bit mit Palette |
| PDF | jede Seite wird ein JPEG, siehe [PDF zu JPG](#pdf-zu-jpg) |

Heraus kommt immer ein Standard-JPEG. Graustufenbilder werden zu Graustufen-JPEGs.

## PDF zu JPG

Eine PDF wie ein Foto ablegen (oder in der Kommandozeile angeben). Aus `bericht.pdf` wird der Ordner `TIU Compressed JPG/bericht/` mit `bericht_01.jpg`, `bericht_02.jpg` … – ein Bild je Seite. Ein vorhandener Ordner wird nie überschrieben (`bericht-2` …).

- **Auflösung:** wie im Original. Eine gescannte Seite bekommt genau die Pixelmaße ihres Scans. Seiten ohne große Bilder (Text, Zeichnungen) haben keine eigene Auflösung und werden mit 300 dpi gerendert; Seiten mit großen Bildern **und** sichtbarem Text mindestens mit 300 dpi. Sehr große Seiten werden auf 100 Megapixel begrenzt, mit Hinweis.
- **Qualität:** Jede Seite durchläuft mit dem gewählten Profil dieselbe Suche wie ein Foto. Jede Seite wird geschrieben; die Mindestersparnis gilt hier nicht. Die JPEGs sind oft deutlich größer als die PDF – das ist normal. Bei reinen Textseiten wird das Ziel manchmal nicht erreicht; sie werden dann in höchster Qualität geschrieben, mit Hinweis.
- **Grenzen:** PDFs mit Kennwort zum Öffnen lassen sich nicht lesen. Einzelne seltene PDF-Effekte (bestimmte Transparenzen) können anders aussehen – wichtige Seiten ansehen. Die JPEGs sind in sRGB.

## Tipps

- **Foto wirkt an einer Stelle zu weich:** `best` verwenden oder unter *Feineinstellungen* die *Qualität der schlechtesten Stellen* anheben.
- **Kleinste Dateien fürs Web:** `small` – vorher ein paar Fotos mit **Vergleichen** prüfen.
- **Archiv ohne jedes Risiko:** `lossless` ändert kein einziges Pixel.
- **Schon komprimierte Fotos** (z. B. aus Messengern) zeigen oft „bereits optimal“ – das ist so gewollt.

## Datenschutz

Alles läuft auf deinem Rechner. Kein Hochladen, kein Konto, keine Telemetrie.
