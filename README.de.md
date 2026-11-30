# Compressed JPG

**Intelligente JPEG-Optimierung: das kleinste JPEG ohne sichtbaren Verlust – gleiche Pixelmaße, Metadaten und Farbprofil bleiben erhalten. Kostenlos, Open Source und offline.**

[English](README.md) · **Deutsch**

> 🚧 In Entwicklung – noch nicht einsatzbereit.

Jedes Bild wird mehrfach kodiert; ein Wahrnehmungsmaß vergleicht jeden Kandidaten Kachel für Kachel mit dem Original, und die kleinste Datei ohne sichtbaren Unterschied wird behalten. Desktop-App und Kommandozeile für macOS, Windows und Linux, in reinem Rust.

## Aus dem Quellcode bauen

```bash
cargo build --release
cargo run --release -p compressed-jpg-gui                        # Desktop-App
cargo run --release -p compressed-jpg-cli -- compress foto.png   # Kommandozeile
```

## Lizenz

Compressed JPG ist freie Software, wahlweise unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE).
