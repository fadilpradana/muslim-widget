#!/usr/bin/env bash
# Paketkan Muslim Widget untuk Windows (dijalankan di shell MSYS2 UCRT64).
#
# Pemakaian:
#   packaging/windows/package.sh [folder-keluaran] [versi]
#
# Menghasilkan: <folder-keluaran>/muslim-widget-windows-x86_64.zip
# berisi aplikasi portable (bin/muslim-widget.exe + DLL GTK4, loader
# gdk-pixbuf/SVG, schema GSettings, ikon Adwaita, fontconfig, launcher .cmd/.vbs).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/dist}"
VERSION="${2:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
MINGW_PREFIX="${MINGW_PREFIX:-/ucrt64}"
EXE="$ROOT/target/release/muslim-widget.exe"
STAGE="$OUT_DIR/muslim-widget-windows"
ZIP="$OUT_DIR/muslim-widget-windows-x86_64.zip"

case "$(uname -s)" in MINGW64_NT*|MINGW32_NT*) ;; *) echo "Peringatan: package.sh dirancang untuk MSYS2 UCRT64." >&2 ;; esac
[ -f "$EXE" ] || { echo "Binary belum ada: $EXE (jalankan: cargo build --release)" >&2; exit 1; }
[ -d "$MINGW_PREFIX/bin" ] || { echo "MINGW_PREFIX tidak valid: $MINGW_PREFIX" >&2; exit 1; }
command -v zip >/dev/null 2>&1 || { echo "Butuh perintah 'zip' (pacman -S zip)" >&2; exit 1; }
PY="$(command -v python || command -v python3 || true)"
[ -n "$PY" ] || { echo "Butuh python (pacman -S python)" >&2; exit 1; }

rm -rf "$STAGE" "$ZIP"
mkdir -p "$STAGE/bin" \
         "$STAGE/lib/gdk-pixbuf-2.0/2.10.0/loaders" \
         "$STAGE/share/glib-2.0/schemas" \
         "$STAGE/share/icons" \
         "$STAGE/etc/fonts" \
         "$STAGE/share/fonts"

cp "$EXE" "$STAGE/bin/"

# ── 1) Loader gdk-pixbuf (PNG/JPEG/SVG, dll.) ───────────────────────────────
LOADER_DIR="$MINGW_PREFIX/lib/gdk-pixbuf-2.0/2.10.0/loaders"
if [ ! -d "$LOADER_DIR" ]; then
  LOADER_DIR="$(find "$MINGW_PREFIX/lib" -type d -path '*gdk-pixbuf-2.0*loaders' 2>/dev/null | head -n 1 || true)"
fi
[ -n "$LOADER_DIR" ] && [ -d "$LOADER_DIR" ] || { echo "Direktori loader gdk-pixbuf tidak ditemukan" >&2; exit 1; }

shopt -s nullglob
LOADERS=("$LOADER_DIR"/*.dll)
shopt -u nullglob
[ "${#LOADERS[@]}" -gt 0 ] || { echo "Tidak ada loader gdk-pixbuf (.dll) di $LOADER_DIR" >&2; exit 1; }

for loader in "${LOADERS[@]}"; do
  cp -L "$loader" "$STAGE/lib/gdk-pixbuf-2.0/2.10.0/loaders/"
done

# ── 2) Kumpulkan seluruh DLL dependensi (closure PE, cepat & deterministik) ─
ROOT_ARGS=("$EXE")
for loader in "${LOADERS[@]}"; do
  ROOT_ARGS+=("$loader")
done
for helper in gspawn-win64-helper.exe gspawn-win64-helper-console.exe; do
  if [ -f "$MINGW_PREFIX/bin/$helper" ]; then
    cp -L "$MINGW_PREFIX/bin/$helper" "$STAGE/bin/"
    ROOT_ARGS+=("$MINGW_PREFIX/bin/$helper")
  fi
done
# Python MSYS2 memakai path POSIX (bukan D:/...), jadi teruskan path apa adanya.
"$PY" "$ROOT/packaging/windows/collect-dlls.py" \
  --prefix "$MINGW_PREFIX" \
  --dest "$STAGE/bin" \
  "${ROOT_ARGS[@]}"

# ── 3) Cache loader gdk-pixbuf dengan placeholder @MW_HOME@ ─────────────────
QUERY="$MINGW_PREFIX/bin/gdk-pixbuf-query-loaders.exe"
[ -x "$QUERY" ] || QUERY="$(command -v gdk-pixbuf-query-loaders.exe 2>/dev/null || true)"
[ -n "$QUERY" ] && [ -x "$QUERY" ] || { echo "gdk-pixbuf-query-loaders.exe tidak ditemukan" >&2; exit 1; }

STAGE_LOADERS=("$STAGE/lib/gdk-pixbuf-2.0/2.10.0/loaders"/*.dll)
LOADER_ARGS=()
for loader in "${STAGE_LOADERS[@]}"; do
  LOADER_ARGS+=("$(cygpath -m "$loader")")
done
STAGE_WIN="$(cygpath -m "$STAGE")"
CACHE_IN="$STAGE/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
"$QUERY" "${LOADER_ARGS[@]}" > "$CACHE_IN"

"$PY" - "$CACHE_IN" "$STAGE_WIN" <<'PYEOF'
import sys
path, old = sys.argv[1], sys.argv[2]
with open(path, "r", encoding="utf-8", errors="replace") as fh:
    text = fh.read()
text = text.replace(old, "@MW_HOME@")
text = text.replace(old.replace("/", "\\\\"), "@MW_HOME@")
with open(path, "w", encoding="utf-8", newline="\n") as fh:
    fh.write(text)
PYEOF
if ! grep -q '@MW_HOME@' "$CACHE_IN"; then
  echo "Peringatan: placeholder @MW_HOME@ tidak ditemukan di loaders.cache.in" >&2
fi
if ! grep -q '"svg"' "$CACHE_IN"; then
  echo "Peringatan: loader SVG tidak ditemukan di loaders.cache.in" >&2
fi

# ── 4) Schema GSettings ─────────────────────────────────────────────────────
SCHEMA_SRC="$MINGW_PREFIX/share/glib-2.0/schemas"
if [ -f "$SCHEMA_SRC/gschemas.compiled" ]; then
  cp "$SCHEMA_SRC/gschemas.compiled" "$STAGE/share/glib-2.0/schemas/"
else
  mkdir -p "$STAGE/share/glib-2.0/schemas"
  cp "$SCHEMA_SRC"/*.xml "$STAGE/share/glib-2.0/schemas/" 2>/dev/null || true
  "$MINGW_PREFIX/bin/glib-compile-schemas.exe" "$STAGE/share/glib-2.0/schemas"
fi

# ── 5) Tema ikon Adwaita + hicolor index ────────────────────────────────────
if [ -d "$MINGW_PREFIX/share/icons/Adwaita" ]; then
  cp -aL "$MINGW_PREFIX/share/icons/Adwaita" "$STAGE/share/icons/"
else
  echo "Peringatan: tema ikon Adwaita tidak ditemukan" >&2
fi
if [ -f "$MINGW_PREFIX/share/icons/hicolor/index.theme" ]; then
  mkdir -p "$STAGE/share/icons/hicolor"
  cp -L "$MINGW_PREFIX/share/icons/hicolor/index.theme" "$STAGE/share/icons/hicolor/"
fi

# ── 6) Fontconfig (conf.d + fonts.conf.in dengan placeholder) ───────────────
if [ -d "$MINGW_PREFIX/etc/fonts/conf.d" ]; then
  cp -RL "$MINGW_PREFIX/etc/fonts/conf.d" "$STAGE/etc/fonts/"
fi
cat > "$STAGE/etc/fonts/fonts.conf.in" <<'FONTCONF'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>@WIN_FONTS@</dir>
  <dir>@WIN_USER_FONTS@</dir>
  <dir>@MW_HOME@/share/fonts</dir>
  <cachedir>@MW_HOME@/fontconfig-cache</cachedir>
  <include ignore_missing="yes">conf.d</include>
</fontconfig>
FONTCONF

# ── 7) Launcher, helper runtime, lisensi ────────────────────────────────────
cp "$ROOT/packaging/windows/muslim-widget.cmd" "$STAGE/"
cp "$ROOT/packaging/windows/launch.vbs" "$STAGE/"
cp "$ROOT/packaging/windows/setup-runtime.ps1" "$STAGE/"
[ -f "$ROOT/LICENSE" ] && cp "$ROOT/LICENSE" "$STAGE/"
[ -f "$ROOT/README.md" ] && cp "$ROOT/README.md" "$STAGE/README.md"

# ── 8) Ikon aplikasi (.ico) dari ikon SVG lokal ─────────────────────────────
ICON_TMP="$OUT_DIR/.icon-tmp"
rm -rf "$ICON_TMP"
mkdir -p "$ICON_TMP"
if command -v rsvg-convert >/dev/null 2>&1 && [ -f "$ROOT/assets/icons/subuh.svg" ]; then
  for size in 16 32 48 64 128 256; do
    rsvg-convert -w "$size" -h "$size" "$ROOT/assets/icons/subuh.svg" -o "$ICON_TMP/icon_${size}.png" || true
  done
  if ls "$ICON_TMP"/icon_*.png >/dev/null 2>&1; then
    "$PY" "$ROOT/packaging/windows/make-ico.py" "$STAGE/muslim-widget.ico" "$ICON_TMP"/icon_*.png || true
  fi
fi
rm -rf "$ICON_TMP"

# ── 9) Arsip zip (isi langsung di root arsip) ───────────────────────────────
( cd "$STAGE" && zip -r -q -9 "$ZIP" . )
echo "Paket Windows dibuat: $ZIP"
echo "  Versi   : $VERSION"
echo "  DLL     : $(find "$STAGE/bin" -name '*.dll' | wc -l) file"
echo "  Loader  : $(find "$STAGE/lib/gdk-pixbuf-2.0/2.10.0/loaders" -name '*.dll' | wc -l) file"
echo "  Ukuran  : $(du -h "$ZIP" | cut -f1)"
