# TIU Compressed JPG – User guide

[Deutsch](ANLEITUNG.md)

## Install

Download the archive for your system from the [releases page](https://github.com/Marduk4all/tiu-compressed-jpg/releases/latest) and unpack it.

- **macOS:** move **TIU Compressed JPG.app** to Applications. The first time, macOS blocks it because it is not notarized – see [macOS: allow the app on first start](#macos-allow-the-app-on-first-start).
- **Windows:** start `tiu-compressed-jpg-gui.exe`. If SmartScreen warns, choose **More info → Run anyway**.
- **Linux:** run `tiu-compressed-jpg-gui`, or `scripts/linux-desktop.sh` from the source to get a start-menu entry with icon.

The command line tool `tiu-compressed-jpg` is included in every archive.

### macOS: allow the app on first start

TIU Compressed JPG is free and built from the public source code. The programs carry no paid Apple Developer ID signature and are not notarized by Apple. That is why macOS blocks them the first time with a message like *“Apple could not verify ‘TIU Compressed JPG’ is free of malware”* and puts a quarantine flag on everything downloaded from the internet. You only need to allow it once; after that the app starts normally. You can check the download against `SHA256SUMS.txt` first.

**Way 1 – System Settings (no Terminal):**

1. Move `TIU Compressed JPG.app` to Applications and double-click it. Close the warning with **Done** (not *Move to Trash*).
2. Open **System Settings → Privacy & Security** and scroll down to **Security**.
3. Next to *“TIU Compressed JPG” was blocked …* click **Open Anyway**, and confirm with your password or Touch ID.
4. In the next dialog click **Open Anyway** again. From now on the app starts with a double-click.

On macOS 14 Sonoma and earlier it is quicker: Control-click (right-click) the app → **Open** → **Open**.

**Way 2 – Terminal:** remove the quarantine flag.

```bash
# App in the Applications folder
xattr -dr com.apple.quarantine "/Applications/TIU Compressed JPG.app"
# Command-line tool, in the unpacked folder
xattr -d com.apple.quarantine ./tiu-compressed-jpg
```

Tip: type `xattr -dr com.apple.quarantine ` (with a space at the end) and drag the app from the Finder into the Terminal window – the path is inserted for you. `xattr -l "/Applications/TIU Compressed JPG.app"` shows whether the flag is gone.

## Desktop app

1. **Add photos:** drag photos or whole folders (searched including subfolders) onto the large drop zone, onto the app icon (Finder, Dock), or click **Load files …**. Compression starts immediately.
2. **Result:** each photo becomes `<name>_c.jpg` in a subfolder `TIU Compressed JPG` next to the original. If that name exists, `_c-2.jpg` and so on is used; nothing is ever overwritten, and originals stay untouched. When a folder is searched, folders named `TIU Compressed JPG` are skipped, so results are not compressed twice by accident. A result you drop directly (for example a page from a PDF) is processed again, with a warning: every further pass loses quality, the losses add up, and ΔE/PSNR compare only with the file you dropped, not with the original. Results are recognised by a short comment inside the JPEG (kept even when metadata is removed). For smaller files, rather compress the original with `small`.
3. **Status:** the list shows each photo with size before → after and the saving. With the quality check on, it also shows the color difference (ΔE) and PSNR with a traffic light. The bar at the bottom shows how many photos are done and how much space was saved so far.
4. **Cancel** stops right away; photos in progress are marked as cancelled and no half-written files are left behind. **Resume cancelled** picks up the rest. **Clear list** empties the list.
5. **Language:** EN / DE at the top right.

### Quality check and traffic light

With *Quality check* on (default), every result is compared with the original once more:

| | ΔE (color difference, 99 % of blocks) | PSNR (brightness) |
|---|---|---|
| 🟢 fine | up to 1.5 | from 36 dB |
| 🟡 borderline | up to 2.3 | from 32 dB |
| 🔴 warning | above 2.3 | below 32 dB |

ΔE 2000 around 2.3 is about the smallest color difference people notice side by side. PSNR is a technical measure: low values can also come from fine noise that was removed. If a photo is yellow or red, look at it with **Compare**. Turn the check off to save a little time on very large batches.

### Compare

**Compare** opens original and result at the same spot, pixel-exact at 100, 200 or 400 %:

- **Side by side**, **Toggle** (switch between original and result in place) or **Difference ×8** (gray = identical).
- Click or drag in the overview at the top left to choose the spot; drag inside the crops to move it.

### Settings

- **Profile:**

| Profile | Use |
|---|---|
| `lossless` | pixel-identical; repacks JPEGs only (other formats are converted with the thresholds of `best`) |
| `best` | invisible even at 200 % zoom |
| `standard` | indistinguishable at 100 % (default) |
| `small` | differences only side by side |

- **Remove metadata:** drops EXIF, XMP and IPTC (e.g. camera, GPS position). The color profile and the orientation always stay, otherwise colors or rotation would change.
- **Quality check:** see above.
- **Fine tuning** shows the values of the profile:
  - *Mean quality (SSIMULACRA2)* and *Quality of the worst spots* – the thresholds every result must reach (higher = larger files, better quality).
  - *Extra for smooth areas* – how much better smooth tiles (sky, skin) must be.
  - *Color limit ΔE (99 % of blocks)* – the color guard.
  - *Minimum saving in %* – below this, nothing is written (“already optimal”).
  - *Images at once* – how many photos are processed in parallel (each one uses all cores, too).
  - *Color resolution* – automatic (as original) or fixed 4:2:0, 4:2:2, 4:4:4.
  - **Restore profile values** undoes your changes.

Settings are saved automatically in `~/Library/Application Support/tiu-compressed-jpg/settings.toml` (macOS), `~/.config/tiu-compressed-jpg/settings.toml` (Linux) or `%APPDATA%\tiu-compressed-jpg\settings.toml` (Windows).

## Command line

```bash
tiu-compressed-jpg compress photo.jpg                     # → TIU Compressed JPG/photo_c.jpg
tiu-compressed-jpg compress photos/                       # whole folder, including subfolders
tiu-compressed-jpg compress -p best a.jpg b.png c.tif     # other profile, several files
tiu-compressed-jpg compress photo.jpg -o small.jpg        # explicit output (one input only)
tiu-compressed-jpg compress --strip-metadata *.jpg        # remove metadata (color profile and orientation stay)
tiu-compressed-jpg compress --no-quality-check photos/    # skip ΔE/PSNR measurement
tiu-compressed-jpg dump-config standard > my.toml         # all parameters as TOML
tiu-compressed-jpg compress -c my.toml photos/            # own settings
```

Each line of the report shows size before → after, the chosen quality, color resolution, the perceptual scores and – with the quality check – ΔE and PSNR.

Exit code: 0 = all files fine, 1 = at least one file failed, 2 = usage error.

## Supported input

| Format | Notes |
|---|---|
| JPEG | baseline and progressive, 8 bit, gray or color; re-quantized directly on its coefficients (if the color resolution stays the same) |
| PNG | 8 and 16 bit, with transparency (flattened onto white) |
| TIFF | 8 and 16 bit; of multi-page files the first page |
| WebP | lossy and lossless; of animations the first frame |
| GIF | of animations the first frame |
| BMP | uncompressed 24/32 bit or 8 bit with palette |
| PDF | every page becomes a JPEG, see [PDF to JPG](#pdf-to-jpg) |

Everything comes out as a standard JPEG. Grayscale images become grayscale JPEGs.

## PDF to JPG

Drop a PDF like a photo (or pass it on the command line). `report.pdf` becomes the folder `TIU Compressed JPG/report/` with `report_01.jpg`, `report_02.jpg` … – one per page. An existing folder is never overwritten (`report-2` …).

- **Resolution:** the same as in the original. A scanned page gets exactly the pixel size of its scan. Pages without large images (text, drawings) have no resolution of their own and are rendered at 300 dpi; pages with large images **and** visible text at least at 300 dpi. Very large pages are limited to 100 megapixels, with a note.
- **Quality:** each page goes through the same search as a photo, with the chosen profile. Every page is written; the minimum saving does not apply. The JPEGs are often much larger than the PDF – that is normal. On pure text pages the target is sometimes not reached; they are then written at the highest quality, with a note.
- **Limits:** PDFs that need a password cannot be read. Some rare PDF effects (certain transparency features) may look different – check important pages. The JPEGs are sRGB.

## Tips

- **Photo looks too soft in a spot:** use `best`, or raise *Quality of the worst spots* under *Fine tuning*.
- **Smallest files for the web:** `small` – check a few photos with **Compare** first.
- **Archive with zero risk:** `lossless` changes no pixel at all.
- **Already compressed photos** (e.g. from messengers) often show “already optimal” – that is expected.

## Privacy

Everything runs on your computer. No upload, no account, no telemetry.
