#!/usr/bin/env bash
# Bangun AppImage mandiri (GTK4 + loader SVG + schema + ikon + fontconfig dibundel).
# Pemakaian: packaging/linux/make-appimage.sh [binary] [versi] [folder-keluaran]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/muslim-widget}"
VERSION="${2:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
OUT_DIR="${3:-$ROOT/dist}"
ARCH="x86_64"

[ -x "$BIN" ] || { echo "Binary tidak ditemukan: $BIN" >&2; exit 1; }
for tool in curl tar sed; do
  command -v "$tool" >/dev/null 2>&1 || { echo "Butuh '$tool'" >&2; exit 1; }
done
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT="$OUT_DIR/muslim-widget-linux-${ARCH}.AppImage"

TMP="$(mktemp -d "${TMPDIR:-/tmp}/mw-appimage.XXXXXX")"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT
APPDIR="$TMP/MuslimWidget.AppDir"
RES="$APPDIR/usr"
mkdir -p "$APPDIR" "$RES/bin" "$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders" \
  "$RES/share/glib-2.0/schemas" "$RES/share/icons" \
  "$RES/share/applications" "$RES/share/icons/hicolor/scalable/apps" \
  "$RES/share/gnome-shell/extensions/muslim-widget@local" \
  "$RES/etc/fonts"

install -m 0755 "$BIN" "$RES/bin/muslim-widget"
cp -a "$ROOT/extension/." "$RES/share/gnome-shell/extensions/muslim-widget@local/"
chmod -R u+rwX,go+rX "$RES/share/gnome-shell/extensions/muslim-widget@local"

# ── 1) Ikon aplikasi PNG (256×256) ──────────────────────────────────────────
ICON_SRC="$ROOT/assets/icons/subuh.svg"
if command -v rsvg-convert >/dev/null 2>&1; then
  rsvg-convert -w 256 -h 256 "$ICON_SRC" -o "$APPDIR/muslim-widget.png"
elif command -v magick >/dev/null 2>&1; then
  magick -background none "$ICON_SRC" -resize 256x256 "$APPDIR/muslim-widget.png"
elif command -v convert >/dev/null 2>&1; then
  convert -background none "$ICON_SRC" -resize 256x256 "$APPDIR/muslim-widget.png"
else
  echo "Butuh rsvg-convert (librsvg2-bin) atau ImageMagick untuk membuat ikon PNG" >&2
  exit 1
fi
cp "$APPDIR/muslim-widget.png" "$APPDIR/.DirIcon"
install -m 0644 "$ICON_SRC" "$RES/share/icons/hicolor/scalable/apps/muslim-widget.svg"

cat > "$APPDIR/muslim-widget.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Muslim Widget
GenericName=Pengaturan Widget Jadwal Salat
Comment=Widget jadwal salat, kalender Hijriah, notifikasi, dan indikator top bar GNOME
Exec=muslim-widget --settings
Icon=muslim-widget
Terminal=false
StartupNotify=false
StartupWMClass=com.muslimwidget.desktop
X-GNOME-UsesNotifications=true
Categories=Utility;Clock;
DESKTOP
cp "$APPDIR/muslim-widget.desktop" "$RES/share/applications/muslim-widget.desktop"

# ── 2) Loader gdk-pixbuf (SVG dll.) ─────────────────────────────────────────
LOADER_SRC=""
for d in \
  /usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/2.10.0/loaders \
  /usr/lib64/gdk-pixbuf-2.0/2.10.0/loaders \
  /usr/lib/gdk-pixbuf-2.0/2.10.0/loaders; do
  if [ -d "$d" ]; then LOADER_SRC="$d"; break; fi
done
[ -n "$LOADER_SRC" ] || { echo "Direktori loader gdk-pixbuf tidak ditemukan" >&2; exit 1; }

STAGE_LOADER_DIR="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders"
STAGED_LOADERS=()
shopt -s nullglob
for so in "$LOADER_SRC"/*.so; do
  [ -f "$so" ] || continue
  if ldd "$so" 2>/dev/null | grep -q 'not found'; then continue; fi
  base="$(basename "$so")"
  cp -L "$so" "$STAGE_LOADER_DIR/$base"
  STAGED_LOADERS+=("$STAGE_LOADER_DIR/$base")
done
shopt -u nullglob
[ "${#STAGED_LOADERS[@]}" -gt 0 ] || { echo "Tidak ada loader gdk-pixbuf yang bisa dibundel" >&2; exit 1; }

# ── 3) Kumpulkan closure library (kecuali libc & stack grafis/X11 sistem) ─────
EXCLUDE_RE='^(libc|libm|libpthread|libdl|librt|libresolv|libnsl|libutil|ld-linux-x86-64|libgcc_s|libstdc\+\+|libGL|libEGL|libGLX|libGLdispatch|libOpenGL|libdrm|libgbm|libglapi|libvulkan)\.so'
deps_file="$TMP/deps.txt"
{
  ldd "$RES/bin/muslim-widget" 2>/dev/null || true
  for so in "${STAGED_LOADERS[@]}"; do ldd "$so" 2>/dev/null || true; done
} | awk '/=> \// {print $3} /^\// {print $1}' | sort -u > "$deps_file"

while IFS= read -r lib; do
  [ -n "$lib" ] || continue
  base="$(basename "$lib")"
  if [[ "$base" =~ $EXCLUDE_RE ]]; then continue; fi
  [ -f "$lib" ] || continue
  cp -L "$lib" "$RES/lib/$base"
done < "$deps_file"

# ── 4) Cache loader dengan placeholder @APPDIR@ ─────────────────────────────
QUERY="$(command -v gdk-pixbuf-query-loaders 2>/dev/null || true)"
if [ -z "$QUERY" ]; then
  for q in /usr/lib/x86_64-linux-gnu/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders /usr/lib64/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders; do
    if [ -x "$q" ]; then QUERY="$q"; break; fi
  done
fi
[ -n "$QUERY" ] || { echo "gdk-pixbuf-query-loaders tidak ditemukan" >&2; exit 1; }

CACHE_IN="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
if ! LD_LIBRARY_PATH="$RES/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" "$QUERY" "${STAGED_LOADERS[@]}" > "$CACHE_IN" 2>"$TMP/query.err"; then
  echo "Gagal membuat loaders.cache:" >&2
  cat "$TMP/query.err" >&2 || true
  exit 1
fi
sed -i "s|$APPDIR|@APPDIR@|g" "$CACHE_IN"
if ! grep -q '"svg"' "$CACHE_IN"; then
  echo "Loader SVG tidak ditemukan di loaders.cache" >&2
  cat "$TMP/query.err" >&2 || true
  exit 1
fi

# ── 5) Schema GSettings ─────────────────────────────────────────────────────
mkdir -p "$RES/share/glib-2.0/schemas"
if [ -f /usr/share/glib-2.0/schemas/gschemas.compiled ]; then
  cp -L /usr/share/glib-2.0/schemas/gschemas.compiled "$RES/share/glib-2.0/schemas/"
else
  for f in /usr/share/glib-2.0/schemas/*.gschema.xml; do
    [ -f "$f" ] || continue
    cp "$f" "$RES/share/glib-2.0/schemas/"
  done
  command -v glib-compile-schemas >/dev/null 2>&1 || { echo "Butuh glib-compile-schemas (libglib2.0-bin)" >&2; exit 1; }
  glib-compile-schemas "$RES/share/glib-2.0/schemas"
fi

# ── 6) Tema ikon Adwaita + hicolor index ────────────────────────────────────
if [ -d /usr/share/icons/Adwaita ]; then
  cp -RL /usr/share/icons/Adwaita "$RES/share/icons/Adwaita"
fi
if [ -f /usr/share/icons/hicolor/index.theme ]; then
  cp -L /usr/share/icons/hicolor/index.theme "$RES/share/icons/hicolor/index.theme"
fi

# ── 7) Fontconfig conf.d (path absolut host tetap valid) ────────────────────
if [ -d /etc/fonts/conf.d ]; then
  cp -RL /etc/fonts/conf.d "$RES/etc/fonts/conf.d"
fi

# ── 8) AppRun: materialisasi cache loader/font lalu jalankan binary ─────────
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
set -e
HERE="${APPDIR:-$(cd "$(dirname "$0")" && pwd)}"
RES="$HERE/usr"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/muslim-widget"
mkdir -p "$CACHE"

LOADER_CACHE_IN="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
if [ -f "$LOADER_CACHE_IN" ]; then
  sed "s|@APPDIR@|$HERE|g" "$LOADER_CACHE_IN" > "$CACHE/loaders.cache"
  export GDK_PIXBUF_MODULE_FILE="$CACHE/loaders.cache"
fi
export GDK_PIXBUF_MODULEDIR="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders"

if [ -d "$RES/etc/fonts/conf.d" ]; then
  rm -rf "$CACHE/fonts-conf.d"
  mkdir -p "$CACHE/fonts-conf.d"
  for f in "$RES/etc/fonts/conf.d"/*.conf; do
    [ -f "$f" ] || continue
    sed "s|@APPDIR@|$HERE|g" "$f" > "$CACHE/fonts-conf.d/$(basename "$f")"
  done
  cat > "$CACHE/fonts.conf" <<FONTCONF
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/usr/share/fonts</dir>
  <dir>/usr/local/share/fonts</dir>
  <dir>$HOME/.local/share/fonts</dir>
  <dir>$HOME/.fonts</dir>
  <cachedir>$CACHE/fontconfig</cachedir>
  <include ignore_missing="yes">$CACHE/fonts-conf.d</include>
</fontconfig>
FONTCONF
  export FONTCONFIG_FILE="$CACHE/fonts.conf"
fi

export GSETTINGS_SCHEMA_DIR="$RES/share/glib-2.0/schemas"
export XDG_DATA_DIRS="$RES/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
export LD_LIBRARY_PATH="$RES/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
if [ -z "${GDK_BACKEND:-}" ] && [ -n "${DISPLAY:-}" ]; then
  export GDK_BACKEND=x11
fi
exec "$RES/bin/muslim-widget" "$@"
APPRUN
chmod 0755 "$APPDIR/AppRun"

# ── 9) Bangun AppImage dengan appimagetool ──────────────────────────────────
APPIMAGETOOL="${APPIMAGETOOL:-}"
if [ -z "$APPIMAGETOOL" ]; then
  if command -v appimagetool >/dev/null 2>&1; then
    APPIMAGETOOL="$(command -v appimagetool)"
  else
    tool_dir="$TMP/appimagetool"
    mkdir -p "$tool_dir"
    curl -fsSL --retry 3 --connect-timeout 20 \
      -o "$tool_dir/appimagetool.AppImage" \
      "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage" \
      || { echo "Gagal mengunduh appimagetool" >&2; exit 1; }
    chmod +x "$tool_dir/appimagetool.AppImage"
    ( cd "$tool_dir" && ./appimagetool.AppImage --appimage-extract >/dev/null 2>&1 ) \
      || { echo "Gagal mengekstrak appimagetool" >&2; exit 1; }
    APPIMAGETOOL="$tool_dir/squashfs-root/AppRun"
  fi
fi
rm -f "$OUT"
ARCH=x86_64 "$APPIMAGETOOL" --no-appstream "$APPDIR" "$OUT" >/dev/null
[ -f "$OUT" ] || { echo "appimagetool tidak menghasilkan $OUT" >&2; exit 1; }
chmod 0755 "$OUT"
echo "AppImage dibuat: $OUT ($(du -h "$OUT" | cut -f1))"
