#!/usr/bin/env bash
# Richtet „Compressed JPG“ unter Linux als Programm im Startmenü ein (KDE, GNOME, …),
# damit es ohne Terminal-Fenster startet. Installiert für den aktuellen Benutzer:
#   ~/.local/bin/compressed-jpg-gui, Icon und .desktop-Eintrag.
#
# Aufruf:  scripts/linux-desktop.sh [GUI-Binary]
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
bin="${1:-$root/target/release/compressed-jpg-gui}"
if [ $# -eq 0 ]; then
  (cd "$root" && cargo build --release -p compressed-jpg-gui)
fi
[ -x "$bin" ] || { echo "GUI-Binary fehlt: $bin" >&2; exit 1; }

data="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 "$bin" "$HOME/.local/bin/compressed-jpg-gui"
install -Dm644 "$root/assets/icon-256.png" "$data/icons/hicolor/256x256/apps/compressed-jpg.png"
install -Dm644 /dev/stdin "$data/applications/compressed-jpg.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Compressed JPG
GenericName=JPEG-Optimierer
Comment=Fotos ohne sichtbaren Verlust zu kleinen JPEGs komprimieren
Exec=$HOME/.local/bin/compressed-jpg-gui %F
Icon=compressed-jpg
Terminal=false
Categories=Office;Graphics;
MimeType=image/jpeg;image/png;image/tiff;image/webp;image/gif;image/bmp;application/pdf;inode/directory;
DESKTOP
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
echo "Installiert: $data/applications/compressed-jpg.desktop"
