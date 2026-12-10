#!/usr/bin/env bash
# Susun artefak rilis ke folder dist/: .exe Windows dan .tar.gz Linux.
# Prasyarat: cargo build --release && cargo build --release --target x86_64-pc-windows-gnu
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(grep -m1 '^version' "$ROOT/Cargo.toml" | sed -E 's/.*"(.*)".*/\1/')"
NAME="cetakin-v${VERSION}"
DIST="$ROOT/dist"
STAGE="/tmp/opencode/${NAME}-linux"
WIN_EXE="$ROOT/target/x86_64-pc-windows-gnu/release/cetakin.exe"
LINUX_BIN="$ROOT/target/release/cetakin"

mkdir -p "$DIST" "$(dirname "$STAGE")"
rm -rf "$STAGE"

echo "==> Versi $VERSION"

if [ -f "$WIN_EXE" ]; then
  echo "==> Windows"
  cp "$WIN_EXE" "$DIST/${NAME}-windows-x64.exe"
  ( cd "$DIST" && sha256sum "${NAME}-windows-x64.exe" > "${NAME}-windows-x64.exe.sha256" )
else
  echo "!! Binary Windows tidak ditemukan: $WIN_EXE" >&2
fi

if [ -f "$LINUX_BIN" ]; then
  echo "==> Linux"
  mkdir -p "$STAGE/icons"
  cp "$LINUX_BIN" "$STAGE/cetakin"
  chmod 755 "$STAGE/cetakin"
  cp "$ROOT/assets/icons"/cetakin-*.png "$STAGE/icons/"
  cp "$ROOT/packaging/install.sh" "$STAGE/install.sh"
  cp "$ROOT/packaging/cetakin.desktop" "$STAGE/cetakin.desktop"
  chmod 755 "$STAGE/install.sh"
  tar -C "$(dirname "$STAGE")" -czf "$DIST/${NAME}-linux-x64.tar.gz" "$(basename "$STAGE")"
  ( cd "$DIST" && sha256sum "${NAME}-linux-x64.tar.gz" > "${NAME}-linux-x64.tar.gz.sha256" )
else
  echo "!! Binary Linux tidak ditemukan: $LINUX_BIN" >&2
fi

echo "==> Selesai"
ls -lh "$DIST"
