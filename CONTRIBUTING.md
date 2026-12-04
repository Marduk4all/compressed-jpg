# Contributing to TIU Compressed JPG

Thanks for your interest! Bug reports, ideas, photos that compress badly, documentation fixes and code are all welcome. You can write in **English or German**.

## Ways to help

- **Report a bug:** [open an issue](https://github.com/Marduk4all/tiu-compressed-jpg/issues/new/choose) with the bug template. Include your operating system, the version (`tiu-compressed-jpg --version`), the profile you used and the error message.
- **An image that looks wrong after compression:** describe what you see (blocky sky, banding, blurred faces, color shift …) and where in the image. **Only share images you are allowed to share** – photos often contain personal data and GPS locations.
- **Questions and ideas:** use [Discussions](https://github.com/Marduk4all/tiu-compressed-jpg/discussions).
- **Documentation:** the user guide exists in English ([docs/GUIDE.md](docs/GUIDE.md)) and German ([docs/ANLEITUNG.md](docs/ANLEITUNG.md)). Please keep both in sync.

## Development setup

You need [Rust](https://rustup.rs) (stable, edition 2024). On Linux the desktop app needs a few system packages:

```bash
sudo apt-get install -y libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

```bash
cargo run --release -p tiu-compressed-jpg-gui                      # desktop app
cargo run --release -p tiu-compressed-jpg-cli -- compress photo.png # command line
```

## Before you open a pull request

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo deny check
```

If your change affects compression, measure it with the evaluation tool and put the A/B table in the pull request:

```bash
cargo run --release -p tiu-compressed-jpg-eval -- run my-photos/ -p standard -o results/before
# … change …
cargo run --release -p tiu-compressed-jpg-eval -- run my-photos/ -p standard -o results/after
cargo run --release -p tiu-compressed-jpg-eval -- ab results/before results/after
```

Guidelines:

- **Keep changes focused:** one topic per pull request.
- **Pure Rust, few dependencies:** no C/C++ libraries, no external programs. Parts like metadata handling, trellis quantization and the coefficient transcoder are written in-house on purpose. Please open an issue before adding a crate.
- **Deterministic output:** same input and settings must give a byte-identical JPEG, independent of thread count.
- **Never change the pixel size,** never drop the color profile (ICC) or the orientation tag.
- **Add a test** for new behavior or a fixed bug. Codecs need round-trip tests and, where possible, a cross-check with an independent decoder.
- **User-facing text:** the desktop app uses `l.t("Deutsch", "English")`.
- **Screenshots:** regenerate with `cargo run --release -p tiu-compressed-jpg-gui --example screenshots -- docs/images`.
- **Licenses:** after changing dependencies, run `scripts/licenses.sh`.

## Project layout

| Crate | Purpose |
|---|---|
| `tiu-compressed-jpg-core` | data types, configuration, cancel token (no I/O) |
| `tiu-compressed-jpg-io` | image decoders, metadata passthrough, output naming |
| `tiu-compressed-jpg-codec` | JPEG encoding, quantization tables, quality estimation, lossless transcoding |
| `tiu-compressed-jpg-metric` | perceptual metric (SSIMULACRA2, global and per tile), blockiness detector |
| `tiu-compressed-jpg-engine` | profiles, per-file quality search, reports |
| `tiu-compressed-jpg-cli` | command line tool `tiu-compressed-jpg` |
| `tiu-compressed-jpg-gui` | desktop app (egui) |
| `tiu-compressed-jpg-eval` | quality metrics, A/B reports, regression checks (developer tool) |

Design decisions are documented in [PLAN.md](PLAN.md) (German) and `docs/adr/`.

## License of contributions

Unless you state otherwise, any contribution you submit is dual-licensed under MIT OR Apache-2.0, like the project itself, without additional terms.

## Code of conduct

Please be kind and constructive. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
