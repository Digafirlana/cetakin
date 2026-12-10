#!/usr/bin/env bash
# Pemasang cetakin. untuk Linux (x86_64).
# Jalankan: ./install.sh            -> pasang ke /usr/local (butuh sudo bila perlu)
#           PREFIX=$HOME/.local ./install.sh -> pasang tanpa root
set -euo pipefail

APP="cetakin"
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-/usr/local}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_BASE="$PREFIX/share/icons/hicolor"

if [ ! -f "$HERE/$APP" ]; then
  echo "Berkas '$APP' tidak ditemukan di $HERE" >&2
  exit 1
fi

install -d "$BIN_DIR" "$APP_DIR"
install -m 755 "$HERE/$APP" "$BIN_DIR/$APP"

if [ -d "$HERE/icons" ]; then
  for f in "$HERE"/icons/cetakin-*.png; do
    [ -e "$f" ] || continue
    size="$(basename "$f" .png)"
    size="${size#cetakin-}"
    install -d "$ICON_BASE/${size}x${size}/apps"
    install -m 644 "$f" "$ICON_BASE/${size}x${size}/apps/$APP.png"
  done
fi

install -m 644 "$HERE/$APP.desktop" "$APP_DIR/$APP.desktop"

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "$ICON_BASE" >/dev/null 2>&1 || true

echo "cetakin. terpasang di $BIN_DIR/$APP"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Catatan: tambahkan $BIN_DIR ke PATH agar perintah '$APP' bisa dipanggil." ;;
esac
