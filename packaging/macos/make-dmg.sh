#!/usr/bin/env bash
# Bangun image disk (.dmg) macOS berisi "Muslim Widget.app" + symlink Applications.
# Pemakaian: packaging/macos/make-dmg.sh <Muslim Widget.app> [versi] [folder-keluaran] [arch]
set -euo pipefail

APP="${1:?path Muslim Widget.app}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${2:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
OUT_DIR="${3:-$ROOT/dist}"
ARCH="${4:-$(uname -m)}"

[ "$(uname -s)" = "Darwin" ] || { echo "make-dmg.sh hanya untuk macOS" >&2; exit 1; }
[ -d "$APP" ] || { echo "Aplikasi tidak ditemukan: $APP" >&2; exit 1; }
command -v hdiutil >/dev/null 2>&1 || { echo "Butuh hdiutil" >&2; exit 1; }
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT="$OUT_DIR/muslim-widget-macos-${ARCH}.dmg"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/mw-dmg.XXXXXX")"
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT

cp -R "$APP" "$STAGE/Muslim Widget.app"
ln -s /Applications "$STAGE/Applications"
rm -f "$OUT"
hdiutil create -volname "Muslim Widget ${VERSION}" -srcfolder "$STAGE" -ov -format UDZO "$OUT" >/dev/null
echo "DMG dibuat: $OUT ($(du -h "$OUT" | cut -f1))"
