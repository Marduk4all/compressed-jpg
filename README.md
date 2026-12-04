# TIU Compressed JPG

*TIU = “Tools I Use”.*

**Smart perceptual JPEG optimization: photos often about half the size without visible loss – same pixel size, metadata and color profile kept. Free, open source and offline.**

[![Release](https://img.shields.io/github/v/release/Marduk4all/tiu-compressed-jpg)](https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest)
[![CI](https://github.com/Marduk4all/tiu-compressed-jpg/actions/workflows/ci.yml/badge.svg)](https://github.com/Marduk4all/tiu-compressed-jpg/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey)

**English** · [Deutsch](README.de.md)

Photos straight from the camera are saved at a very high quality – much higher than anyone can see. Saving them again with one fixed quality setting is a gamble: too strong for a portrait with smooth skin, wasteful for a detailed landscape. TIU Compressed JPG decides **per photo**:

- **Try:** every photo is encoded at many quality levels – JPEGs directly on their DCT coefficients.
- **Compare:** each attempt is checked against the original tile by tile with a perceptual metric (SSIMULACRA2), with stricter limits for smooth areas and a separate color check (ΔE 2000).
- **Keep the smallest:** the smallest file that passes every check wins. Pixel size, EXIF, XMP, IPTC and the color profile stay.

Your photos never leave your computer.

<p align="center">
  <img src="docs/images/comparison-en.png" alt="A camera photo (1.79 MB) and the TIU Compressed JPG result (874 KB) as 1:1 crops of a red barn and a cloudy sky, looking identical; the difference amplified eight times shows only fine gray noise">
</p>

<p align="center">
  <img src="docs/images/gui-start-en.png" width="420" alt="TIU Compressed JPG desktop app: large drop zone, profile selection and quality check option">
  <img src="docs/images/gui-result-en.png" width="420" alt="TIU Compressed JPG after compressing several photos: sizes before and after, color difference and PSNR with traffic lights, and a Compare button per photo">
</p>

<p align="center">
  <a href="https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest"><b>⬇ Download the latest version</b></a> ·
  <a href="https://marduk4all.github.io/tiu-compressed-jpg/">Website</a> ·
  <a href="docs/GUIDE.md">User guide</a> ·
  <a href="#quick-start">Quick start</a>
</p>

---

## Results

| Photos | Original | TIU Compressed JPG (`standard`) | Saving |
|---|---|---|---|
| Fictitious sample photo ([docs/sample](docs/sample/sample-photo.jpg)), 6 MP, camera JPEG quality 95 | 1.79 MB | 874 KB | −52 % |
| 19 real camera JPEGs from several cameras | 155 MB | 87 MB | −44 % (10–64 % per photo) |

All results hold the thresholds of the `standard` profile; the color difference stays below ΔE 1.2 for 99 % of all 8×8 blocks – well below what the eye notices (about 2.3). Measured with [`tiu-compressed-jpg-eval`](#for-developers).

## Use cases

- **Photo libraries:** years of camera photos in a fraction of the space, originals kept until you decide.
- **Websites and shops:** faster pages without visibly worse images; same pixel size, so layouts don't change.
- **E-mail and sharing:** more photos under attachment limits.
- **Cloud and backups:** less storage to pay for and to upload; the command line fits scripts and scheduled jobs.

## Features

- **Quality per photo:** the strongest compression each photo can take – measured, not guessed. Color resolution (4:2:0, 4:2:2, 4:4:4 and the color quantization) is chosen separately.
- **Nothing else changes:** same pixel size, never rotated (the orientation tag stays). EXIF, XMP, IPTC and the ICC color profile are kept; optionally remove metadata (color profile and orientation stay).
- **JPEG inputs on the coefficient level:** JPEGs are re-quantized directly on their DCT coefficients – no second rounding through pixels, colors and chroma planes stay exact.
- **Never larger:** if the saving would be under 3 %, nothing is written (“already optimal”).
- **Lossless profile:** repacks JPEGs pixel for pixel identically with optimized Huffman tables and progressive scans.
- **Quality check:** color difference (ΔE) and PSNR per photo with a green, yellow or red light, plus a before/after view with zoom.
- **Batch:** drop many photos or whole folders onto the window or the app icon. Results go to a subfolder `TIU Compressed JPG` as `<name>_c.jpg` (`_c-2.jpg` …); originals are never touched or overwritten.
- **Many formats in:** JPEG, PNG, TIFF, WebP, GIF, BMP – a standard JPEG out.
- **PDF to JPG:** each PDF becomes a folder with one JPEG per page, at the resolution of the original (see the [user guide](docs/GUIDE.md#pdf-to-jpg)).
- **Deterministic and offline:** same input, same output, byte for byte, on every system and with any number of threads. No account, no upload, no telemetry.
- **Pure Rust:** one program per platform, no external tools.

## Profiles

| Profile | Sample photo | Use |
|---|---|---|
| `lossless` | 1.68 MB (−6 %) | pixel-identical, repacks JPEGs only |
| `best` | 1.29 MB (−28 %) | invisible even at 200 % zoom |
| `standard` (default) | 874 KB (−52 %) | indistinguishable at 100 % |
| `small` | 547 KB (−70 %) | differences only side by side |

Every threshold can be adjusted in the app under *Fine tuning*, or on the command line with `dump-config` and `-c`.

## Quick start

1. [Download](https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest) the archive for your system and unpack it. On macOS, move **TIU Compressed JPG.app** to Applications and allow it once, see [macOS: first start](#macos-first-start).
2. Drag photos or folders onto the window (or onto the app icon), or click **Load files …**. Compression starts right away.
3. Done: `holiday.jpg` becomes `TIU Compressed JPG/holiday_c.jpg` in the same folder.

| Your computer | File name ends in |
|---|---|
| Mac (any model) | `-macos.tar.gz` |
| Windows 10/11 (Intel/AMD) | `-windows-x64.zip` |
| Windows 11 on ARM | `-windows-arm64.zip` |
| Linux desktop | `-linux-x64.tar.gz` |
| Linux server / Docker, command line only | `-linux-x64-cli-only.tar.gz` |

### macOS: first start

The apps are not notarized by Apple (no paid developer signature), so macOS blocks them the first time. Allow the app once, either way:

- **System Settings** (macOS 15 and later): open the app and close the warning with *Done*. Then go to *System Settings → Privacy & Security*, click *Open Anyway* next to the message about TIU Compressed JPG and confirm with your password or Touch ID. On macOS 14 and earlier: right-click the app → *Open* → *Open*.
- **Terminal:** remove the quarantine flag:

```bash
xattr -dr com.apple.quarantine "/Applications/TIU Compressed JPG.app"
xattr -d com.apple.quarantine ./tiu-compressed-jpg      # command-line tool, in the unpacked folder
```

### Command line

```bash
tiu-compressed-jpg compress photos/                     # → photos/TIU Compressed JPG/*_c.jpg (recursive)
tiu-compressed-jpg compress -p best a.jpg b.png c.tif   # stricter profile, several files
tiu-compressed-jpg compress photo.jpg -o small.jpg      # choose the output file (one input only)
tiu-compressed-jpg compress -p lossless *.jpg           # pixel-identical repacking
tiu-compressed-jpg compress --strip-metadata *.jpg      # remove metadata (color profile and orientation stay)
tiu-compressed-jpg dump-config standard > my.toml       # all parameters as TOML
tiu-compressed-jpg compress -c my.toml photos/          # own settings
```

## How it works

1. **Load:** JPEG (kept as DCT coefficients as well), PNG, TIFF, WebP, GIF, BMP; transparency is flattened onto white, 16 bit becomes 8 bit, grayscale stays grayscale.
2. **Probe tiles:** 48 representative 256-pixel tiles – from smooth sky to fine detail – are cut out on the JPEG block grid.
3. **Search:** a binary search over the quantization table scale finds the strongest compression at which every probe tile stays above the thresholds (SSIMULACRA2 mean and 5th percentile, stricter for smooth tiles) and the color difference stays within the limit – for three ratios of color to brightness compression.
4. **Full check:** the whole photo is encoded and checked tile by tile; if it fails, the quality is raised and refined again.
5. **Write:** the winner is entropy-coded again from its coefficients – optimized Huffman tables and progressive scans – and the metadata is inserted. The file is written as `*.part` first and renamed when complete.

Plan, measurements and design decisions (German): [PLAN.md](PLAN.md).

## FAQ

**Is this just a lower JPEG quality setting?** No. A fixed setting is too strong for some photos and too weak for others. TIU Compressed JPG tries many settings per photo, compares each result with the original and keeps the smallest one that still looks the same.

**Are my photos resized or rotated?** No. Pixel size, orientation, metadata and color profile stay. Only an embedded preview image of some cameras (MPF) is dropped – it would otherwise eat a large part of the saving.

**Can I see the difference?** With `standard`, not at 100 % zoom; with `best`, not even at 200 %. Check it yourself with the *Compare* button.

**Why is a photo “already optimal”?** The saving would be under 3 %, so nothing is written. Try the `lossless` profile for a small pixel-identical saving.

**macOS says the app can't be opened?** It is not notarized by Apple. Allow it once in System Settings → Privacy & Security → *Open Anyway*, or run `xattr -dr com.apple.quarantine "/Applications/TIU Compressed JPG.app"`. Details: [macOS: first start](#macos-first-start).

**Does it run offline?** Yes, completely. No account, no upload, no telemetry.

## For developers

```bash
cargo build --release
cargo test --workspace
cargo run --release -p tiu-compressed-jpg-eval -- run my-photos/ -p standard -o results/base   # size, SSIMULACRA2, PSNR, ΔE per photo
cargo run --release -p tiu-compressed-jpg-eval -- ab results/base results/new                  # A/B report
```

See [CONTRIBUTING.md](CONTRIBUTING.md). Plan and design decisions (German): [PLAN.md](PLAN.md), [docs/adr](docs/adr/).

## License

TIU Compressed JPG is free software, dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), for personal and commercial use. Third-party licenses: [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

More projects by the same author: [TIU Compressed PDF](https://marduk4all.github.io/tiu-compressed-pdf/) · [TIU Audio Leveler](https://marduk4all.github.io/tiu-audio-leveler/) · [TIU Audio Ducker](https://marduk4all.github.io/tiu-audio-ducker/)
