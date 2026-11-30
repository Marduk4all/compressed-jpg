# Compressed JPG

**Smart perceptual JPEG optimization: the smallest JPEG without visible loss – same pixel size, metadata and color profile kept. Free, open source and offline.**

**English** · [Deutsch](README.de.md)

> 🚧 Early development – not ready for use yet.

Each image is encoded several times; a perceptual metric compares every candidate with the original, tile by tile, and the smallest file without a visible difference is kept. Desktop app and command line for macOS, Windows and Linux, written in pure Rust.

## Build from source

```bash
cargo build --release
cargo run --release -p compressed-jpg-gui                        # desktop app
cargo run --release -p compressed-jpg-cli -- compress photo.png  # command line
```

## License

Compressed JPG is free software, dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
