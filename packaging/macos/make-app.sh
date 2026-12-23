#!/usr/bin/env bash
# Bangun "Muslim Widget.app" yang portabel di macOS.
# Pemakaian: packaging/macos/make-app.sh <binary> <output.app> [versi]
set -euo pipefail

BIN="${1:?path binary muslim-widget}"
OUT_APP="${2:?path output .app}"
VERSION="${3:-0.1.0}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BREW_PREFIX="${HOMEBREW_PREFIX:-$(brew --prefix 2>/dev/null || echo /opt/homebrew)}"
GLIB_PREFIX="$(brew --prefix glib 2>/dev/null || echo "$BREW_PREFIX")"
GDK_PIXBUF_PREFIX="$(brew --prefix gdk-pixbuf 2>/dev/null || echo "$BREW_PREFIX")"
FONTCONFIG_PREFIX="$(brew --prefix fontconfig 2>/dev/null || echo "$BREW_PREFIX")"

[ "$(uname -s)" = "Darwin" ] || { echo "make-app.sh hanya untuk macOS" >&2; exit 1; }
[ -f "$BIN" ] || { echo "Binary tidak ditemukan: $BIN" >&2; exit 1; }
for tool in dylibbundler rsvg-convert iconutil; do
  command -v "$tool" >/dev/null 2>&1 || { echo "Butuh '$tool' (brew install dylibbundler librsvg)" >&2; exit 1; }
done

rm -rf "$OUT_APP"
CONTENTS="$OUT_APP/Contents"
MACOS="$CONTENTS/MacOS"
RES="$CONTENTS/Resources"
LIBS="$CONTENTS/libs"
mkdir -p "$MACOS" "$RES/share/glib-2.0" "$RES/share/icons" "$RES/etc/fonts" \
         "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders" "$LIBS"

# ── 1) Binary utama + bundel semua dylib (GTK4, GLib, Pango, Cairo, dsb.) ──
cp "$BIN" "$MACOS/muslim-widget-bin"
chmod 755 "$MACOS/muslim-widget-bin"
dylibbundler -od -b -x "$MACOS/muslim-widget-bin" -d "$LIBS" -p "@executable_path/../libs/"

# ── 2) Resource runtime GTK: schema, ikon Adwaita, loader gdk-pixbuf ────────
if [ -d "$GLIB_PREFIX/share/glib-2.0/schemas" ]; then
  cp -a "$GLIB_PREFIX/share/glib-2.0/schemas" "$RES/share/glib-2.0/"
elif [ -d "$BREW_PREFIX/share/glib-2.0/schemas" ]; then
  cp -a "$BREW_PREFIX/share/glib-2.0/schemas" "$RES/share/glib-2.0/"
fi
if [ -d "$BREW_PREFIX/share/icons/Adwaita" ]; then
  cp -a "$BREW_PREFIX/share/icons/Adwaita" "$RES/share/icons/"
fi
if [ -d "$BREW_PREFIX/share/icons/hicolor" ]; then
  mkdir -p "$RES/share/icons/hicolor"
  [ -f "$BREW_PREFIX/share/icons/hicolor/index.theme" ] && cp "$BREW_PREFIX/share/icons/hicolor/index.theme" "$RES/share/icons/hicolor/"
fi

LOADER_DIR="$(find "$GDK_PIXBUF_PREFIX/lib" "$BREW_PREFIX/lib" -type d -path '*gdk-pixbuf-2.0*loaders' 2>/dev/null | head -n 1 || true)"
QUERY="$(command -v gdk-pixbuf-query-loaders 2>/dev/null || true)"
[ -n "$QUERY" ] || QUERY="$GDK_PIXBUF_PREFIX/bin/gdk-pixbuf-query-loaders"
if [ -n "$LOADER_DIR" ] && [ -d "$LOADER_DIR" ]; then
  shopt -s nullglob
  LOADERS=("$LOADER_DIR"/*.so "$LOADER_DIR"/*.dylib)
  shopt -u nullglob
  STAGED_LOADERS=()
  for loader in "${LOADERS[@]}"; do
    base="$(basename "$loader")"
    cp -L "$loader" "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders/$base"
    # @executable_path menunjuk ke Contents/MacOS (binary utama) meski loader
    # dimuat via dlopen, sehingga dependensi loader mengarah ke Contents/libs.
    dylibbundler -od -b -x "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders/$base" \
      -d "$LIBS" -p "@executable_path/../libs/"
    STAGED_LOADERS+=("$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders/$base")
  done
  if [ -x "$QUERY" ] && [ "${#STAGED_LOADERS[@]}" -gt 0 ]; then
    "$QUERY" "${STAGED_LOADERS[@]}" 2>/dev/null | sed "s|$RES|@RESOURCES@|g" > "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
  fi
fi

# ── 3) Fontconfig: aturan alias dari Homebrew; font sistem dipakai saat runtime ──
FONTCONF_DIR=""
for cand in "$FONTCONFIG_PREFIX/etc/fonts/conf.d" "$BREW_PREFIX/etc/fonts/conf.d"; do
  if [ -d "$cand" ]; then FONTCONF_DIR="$cand"; break; fi
done
if [ -n "$FONTCONF_DIR" ]; then
  cp -RL "$FONTCONF_DIR" "$RES/etc/fonts/"
  find "$RES/etc/fonts/conf.d" -type f -name '*.conf' -exec sed -i '' "s|$FONTCONFIG_PREFIX|@RESOURCES@|g" {} +
fi

# ── 4) Ikon aplikasi (.icns) dari SVG lokal ─────────────────────────────────
ICONSET="$(mktemp -d)/AppIcon.iconset"
mkdir -p "$ICONSET"
ICON_SRC="$ROOT/assets/icons/subuh.svg"
if [ -f "$ICON_SRC" ]; then
  for size in 16 32 128 256 512; do
    rsvg-convert -w "$size" -h "$size" "$ICON_SRC" -o "$ICONSET/icon_${size}x${size}.png"
    dbl=$((size * 2))
    rsvg-convert -w "$dbl" -h "$dbl" "$ICON_SRC" -o "$ICONSET/icon_${size}x${size}@2x.png"
  done
  iconutil -c icns "$ICONSET" -o "$RES/muslim-widget.icns" || true
  rm -rf "$(dirname "$ICONSET")"
fi

# ── 5) Wrapper executable: set environment resource lalu jalankan binary ───
cat > "$MACOS/muslim-widget" <<'WRAPPER'
#!/bin/bash
set -e
DIR="$(cd "$(dirname "$0")/.." && pwd)"
RES="$DIR/Resources"
CACHE="$HOME/Library/Caches/MuslimWidget"
mkdir -p "$CACHE"

if [ -f "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in" ]; then
  sed "s|@RESOURCES@|$RES|g" "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in" > "$CACHE/loaders.cache"
  export GDK_PIXBUF_MODULE_FILE="$CACHE/loaders.cache"
fi
export GDK_PIXBUF_MODULEDIR="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders"

# Aturan fontconfig di-bundle dengan placeholder @RESOURCES@ (aplikasi bisa
# dipindah folder); materialisasi ke cache dengan path absolut saat dijalankan.
CONF_DIR="$RES/etc/fonts/conf.d"
if [ -d "$CONF_DIR" ]; then
  rm -rf "$CACHE/fonts-conf.d"
  mkdir -p "$CACHE/fonts-conf.d"
  for f in "$CONF_DIR"/*.conf; do
    [ -f "$f" ] || continue
    sed "s|@RESOURCES@|$RES|g" "$f" > "$CACHE/fonts-conf.d/$(basename "$f")"
  done
  CONF_DIR="$CACHE/fonts-conf.d"
fi

cat > "$CACHE/fonts.conf" <<FONTCONF
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/System/Library/Fonts</dir>
  <dir>/Library/Fonts</dir>
  <dir>$HOME/Library/Fonts</dir>
  <dir>$RES/share/fonts</dir>
  <cachedir>$CACHE/fontconfig</cachedir>
  <include ignore_missing="yes">$CONF_DIR</include>
</fontconfig>
FONTCONF
export FONTCONFIG_FILE="$CACHE/fonts.conf"
export GSETTINGS_SCHEMA_DIR="$RES/share/glib-2.0/schemas"
export XDG_DATA_DIRS="$RES/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export GTK_DATA_PREFIX="$RES"
exec "$DIR/MacOS/muslim-widget-bin" "$@"
WRAPPER
chmod 755 "$MACOS/muslim-widget"

# ── 6) Info.plist ───────────────────────────────────────────────────────────
cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Muslim Widget</string>
  <key>CFBundleDisplayName</key><string>Muslim Widget</string>
  <key>CFBundleIdentifier</key><string>com.muslimwidget.desktop</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>muslim-widget</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>muslim-widget.icns</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
[ -f "$ROOT/LICENSE" ] && cp "$ROOT/LICENSE" "$RES/LICENSE"

# Tanda tangani ulang secara ad-hoc (wajib di Apple Silicon setelah dylibbundler
# mengubah install name Mach-O; juga membuat Gatekeeper tidak mengeluh saat build lokal).
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "$OUT_APP" >/dev/null 2>&1 || true
fi

# Buang atribut karantina jika ada (untuk build lokal).
xattr -dr com.apple.quarantine "$OUT_APP" 2>/dev/null || true
echo "Aplikasi dibuat: $OUT_APP"
