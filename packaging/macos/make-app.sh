#!/usr/bin/env bash
# Bangun "Muslim Widget.app" yang portabel di macOS.
# Pemakaian: packaging/macos/make-app.sh <binary> <output.app> [versi]
#
# Mendukung dependensi dari Homebrew (arm64) maupun conda-forge (micromamba,
# dipakai untuk build Intel karena Homebrew tidak lagi menyediakan bottle
# x86_64 untuk GTK4). Prefix bisa dioverride lewat env:
#   BREW_PREFIX, CONDA_PREFIX, GLIB_PREFIX, GTK4_PREFIX, GDK_PIXBUF_PREFIX,
#   LIBRSVG_PREFIX, FONTCONFIG_PREFIX, ADWAITA_PREFIX
set -euo pipefail

BIN="${1:?path binary muslim-widget}"
OUT_APP="${2:?path output .app}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${3:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"

[ "$(uname -s)" = "Darwin" ] || { echo "make-app.sh hanya untuk macOS" >&2; exit 1; }
[ -f "$BIN" ] || { echo "Binary tidak ditemukan: $BIN" >&2; exit 1; }
for tool in dylibbundler rsvg-convert iconutil; do
  command -v "$tool" >/dev/null 2>&1 || { echo "Butuh '$tool' (brew install dylibbundler / conda install librsvg)" >&2; exit 1; }
done

BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"
OUT_PARENT="$(dirname "$OUT_APP")"
mkdir -p "$OUT_PARENT"
OUT_APP="$(cd "$OUT_PARENT" && pwd)/$(basename "$OUT_APP")"

# ── 0) Lokasi prefix dependensi (Homebrew atau conda-forge) ─────────────────
BREW_DEFAULT="$(brew --prefix 2>/dev/null || echo /opt/homebrew)"
BREW_PREFIX="${BREW_PREFIX:-${HOMEBREW_PREFIX:-$BREW_DEFAULT}}"

pkg_prefix() {
  local pc="$1" fallback="$2" p=""
  if command -v pkg-config >/dev/null 2>&1; then
    p="$(pkg-config --variable=prefix "$pc" 2>/dev/null || true)"
  fi
  if [ -z "$p" ] || [ ! -d "$p" ]; then p="$fallback"; fi
  printf '%s' "$p"
}

brew_prefix() {
  local f="$1" p=""
  p="$(brew --prefix "$f" 2>/dev/null || true)"
  if [ -z "$p" ] || [ ! -d "$p" ]; then p="$BREW_PREFIX"; fi
  printf '%s' "$p"
}

GLIB_PREFIX="${GLIB_PREFIX:-$(pkg_prefix glib-2.0 "$(brew_prefix glib)")}"
GTK4_PREFIX="${GTK4_PREFIX:-$(pkg_prefix gtk4 "$(brew_prefix gtk4)")}"
GDK_PIXBUF_PREFIX="${GDK_PIXBUF_PREFIX:-$(pkg_prefix gdk-pixbuf-2.0 "$(brew_prefix gdk-pixbuf)")}"
LIBRSVG_PREFIX="${LIBRSVG_PREFIX:-$(pkg_prefix librsvg-2.0 "$(brew_prefix librsvg)")}"
FONTCONFIG_PREFIX="${FONTCONFIG_PREFIX:-$(pkg_prefix fontconfig "$(brew_prefix fontconfig)")}"
ADWAITA_PREFIX="${ADWAITA_PREFIX:-$(brew_prefix adwaita-icon-theme)}"

# Hanya pakai CONDA_PREFIX bila memang environment GTK4 yang aktif (bukan
# conda bawaan runner yang tidak berisi GTK4).
CONDA_ACTIVE=0
if [ -n "${CONDA_PREFIX:-}" ] && [ -f "$CONDA_PREFIX/lib/pkgconfig/gtk4.pc" ]; then
  CONDA_ACTIVE=1
fi

PREFIX_LIST=""
add_prefix() {
  local p="${1:-}"
  [ -n "$p" ] && [ -d "$p" ] || return 0
  case "
$PREFIX_LIST" in
    *"
$p
"*) return 0 ;;
  esac
  PREFIX_LIST="${PREFIX_LIST}${p}
"
}

if [ "$CONDA_ACTIVE" -eq 1 ]; then add_prefix "$CONDA_PREFIX"; fi
add_prefix "$GTK4_PREFIX"
add_prefix "$GLIB_PREFIX"
add_prefix "$GDK_PIXBUF_PREFIX"
add_prefix "$LIBRSVG_PREFIX"
add_prefix "$FONTCONFIG_PREFIX"
add_prefix "$ADWAITA_PREFIX"
add_prefix "$BREW_PREFIX"

DYLD_LIBS=""
add_dyld_lib() {
  local d="${1:-}"
  [ -n "$d" ] && [ -d "$d" ] || return 0
  case ":$DYLD_LIBS:" in
    *":$d:"*) return 0 ;;
  esac
  if [ -n "$DYLD_LIBS" ]; then DYLD_LIBS="$DYLD_LIBS:$d"; else DYLD_LIBS="$d"; fi
}
for p in $PREFIX_LIST; do add_dyld_lib "$p/lib"; done
add_dyld_lib "$BREW_PREFIX/lib"
if [ "$CONDA_ACTIVE" -eq 1 ]; then add_dyld_lib "$CONDA_PREFIX/lib"; fi

SEARCH_ARGS=()
for p in $PREFIX_LIST; do
  if [ -d "$p/lib" ]; then SEARCH_ARGS+=(-s "$p/lib/"); fi
done

find_tool() {
  local name="$1" cand p
  cand="$(command -v "$name" 2>/dev/null || true)"
  if [ -n "$cand" ] && [ -x "$cand" ]; then printf '%s' "$cand"; return 0; fi
  for p in $PREFIX_LIST; do
    cand="$p/bin/$name"
    if [ -x "$cand" ]; then printf '%s' "$cand"; return 0; fi
  done
  return 1
}

rm -rf "$OUT_APP"
CONTENTS="$OUT_APP/Contents"
MACOS="$CONTENTS/MacOS"
RES="$CONTENTS/Resources"
LIBS="$CONTENTS/libs"
LOADER_STAGE="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders"
mkdir -p "$MACOS" "$RES/share/glib-2.0/schemas" "$RES/share/icons" "$RES/etc/fonts" \
         "$LOADER_STAGE" "$LIBS"

cp "$BIN" "$MACOS/muslim-widget-bin"
chmod 755 "$MACOS/muslim-widget-bin"

# ── 1) Kumpulkan loader gdk-pixbuf (termasuk SVG dari librsvg) ──────────────
# Loader SVG Homebrew ada di keg librsvg (opt/librsvg/lib/...), conda di
# $CONDA_PREFIX/lib/...; keduanya perlu ikut agar ikon SVG lokal tampil.
LOADER_ORIG=()
LOADER_STEMS=""
add_loader_dir() {
  local dir="$1" loader base stem
  [ -d "$dir" ] || return 0
  for loader in "$dir"/*.so "$dir"/*.dylib; do
    [ -f "$loader" ] || continue
    base="$(basename "$loader")"
    stem="${base%.so}"
    stem="${stem%.dylib}"
    case "
$LOADER_STEMS" in
      *"
$stem
"*) continue ;;
    esac
    LOADER_STEMS="${LOADER_STEMS}${stem}
"
    LOADER_ORIG+=("$loader")
  done
}
for p in $PREFIX_LIST; do
  for d in "$p"/lib/gdk-pixbuf-2.0/*/loaders; do
    if [ -d "$d" ]; then add_loader_dir "$d"; fi
  done
done
if [ -d "$BREW_PREFIX/opt" ]; then
  for d in "$BREW_PREFIX"/opt/*/lib/gdk-pixbuf-2.0/*/loaders; do
    if [ -d "$d" ]; then add_loader_dir "$d"; fi
  done
fi

STAGED_LOADERS=()
for loader in "${LOADER_ORIG[@]}"; do
  base="$(basename "$loader")"
  cp -L "$loader" "$LOADER_STAGE/$base"
  STAGED_LOADERS+=("$LOADER_STAGE/$base")
done

# loaders.cache dibuat dari loader ASLI (sebelum dylibbundler mengubah install
# name), lalu path-nya ditulis ulang ke @RESOURCES@ agar bisa dipindah folder.
CACHE_IN="$RES/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache.in"
if [ "${#LOADER_ORIG[@]}" -eq 0 ]; then
  echo "Tidak ada loader gdk-pixbuf yang ditemukan" >&2
  exit 1
fi
QUERY="$(find_tool gdk-pixbuf-query-loaders || true)"
if [ -z "$QUERY" ]; then
  echo "gdk-pixbuf-query-loaders tidak ditemukan" >&2
  exit 1
fi
CACHE_TMP="$(mktemp)"
ERR_TMP="$(mktemp)"
set +e
DYLD_FALLBACK_LIBRARY_PATH="$DYLD_LIBS" "$QUERY" "${LOADER_ORIG[@]}" > "$CACHE_TMP" 2> "$ERR_TMP"
query_rc=$?
set -e
if ! grep -q '^"' "$CACHE_TMP"; then
  echo "Gagal membuat loaders.cache (rc=$query_rc):" >&2
  cat "$ERR_TMP" >&2 || true
  rm -f "$CACHE_TMP" "$ERR_TMP"
  exit 1
fi
i=0
while [ "$i" -lt "${#LOADER_ORIG[@]}" ]; do
  base="$(basename "${LOADER_ORIG[$i]}")"
  base_re="$(printf '%s' "$base" | sed 's/\./\\./g')"
  sed -i '' -E "s|\"[^\"]*/${base_re}\"|\"@RESOURCES@/lib/gdk-pixbuf-2.0/2.10.0/loaders/${base}\"|g" "$CACHE_TMP"
  i=$((i + 1))
done
PATHS_TMP="$(mktemp)"
BAD_TMP="$(mktemp)"
grep -E '^"[^"]*\.(so|dylib)"$' "$CACHE_TMP" > "$PATHS_TMP" || true
if [ ! -s "$PATHS_TMP" ]; then
  echo "loaders.cache tidak memuat path loader apa pun" >&2
  cat "$CACHE_TMP" >&2 || true
  rm -f "$CACHE_TMP" "$ERR_TMP" "$PATHS_TMP" "$BAD_TMP"
  exit 1
fi
grep -v '^"@RESOURCES@/' "$PATHS_TMP" > "$BAD_TMP" || true
if [ -s "$BAD_TMP" ]; then
  echo "Ada path loader yang gagal ditulis ulang di loaders.cache:" >&2
  cat "$BAD_TMP" >&2 || true
  rm -f "$CACHE_TMP" "$ERR_TMP" "$PATHS_TMP" "$BAD_TMP"
  exit 1
fi
rm -f "$PATHS_TMP" "$BAD_TMP"
if ! grep -q '"svg"' "$CACHE_TMP"; then
  echo "Loader SVG tidak ditemukan di loaders.cache (librsvg tanpa gdk-pixbuf loader?)" >&2
  cat "$ERR_TMP" >&2 || true
  rm -f "$CACHE_TMP" "$ERR_TMP"
  exit 1
fi
cp "$CACHE_TMP" "$CACHE_IN"
rm -f "$CACHE_TMP" "$ERR_TMP"

# ── 2) Bundel semua dylib dalam SATU panggilan dylibbundler ────────────────
# (-od menghapus isi folder libs di setiap panggilan, jadi semua file harus
# diproses sekaligus agar libgtk/libglib/dll tidak saling menimpa.)
DYLIB_ARGS=(-od -b -d "$LIBS" -p "@executable_path/../libs/" -x "$MACOS/muslim-widget-bin")
for loader in "${STAGED_LOADERS[@]}"; do
  DYLIB_ARGS+=(-x "$loader")
done
if [ "${#SEARCH_ARGS[@]}" -gt 0 ]; then
  DYLIB_ARGS+=("${SEARCH_ARGS[@]}")
fi
DYLD_FALLBACK_LIBRARY_PATH="$DYLD_LIBS" dylibbundler "${DYLIB_ARGS[@]}"

for need in libgtk-4.1.dylib libglib-2.0.0.dylib libgdk_pixbuf-2.0.0.dylib librsvg-2.2.dylib; do
  if [ ! -f "$LIBS/$need" ]; then
    echo "Gagal membundel dylib: $need tidak ada di $LIBS" >&2
    exit 1
  fi
done

# ── 3) GSchema GTK4/GLib: salin XML lalu kompilasi ──────────────────────────
SCHEMA_SRC="$RES/share/glib-2.0/schemas"
for p in $PREFIX_LIST; do
  for f in "$p"/share/glib-2.0/schemas/*.gschema.xml; do
    if [ -f "$f" ]; then cp "$f" "$SCHEMA_SRC/"; fi
  done
done
COMPILE="$(find_tool glib-compile-schemas || true)"
if [ -z "$COMPILE" ]; then
  echo "glib-compile-schemas tidak ditemukan" >&2
  exit 1
fi
"$COMPILE" "$SCHEMA_SRC"
if [ ! -f "$SCHEMA_SRC/gschemas.compiled" ]; then
  echo "Gagal mengompilasi GSchema" >&2
  exit 1
fi

# ── 4) Ikon Adwaita + hicolor index.theme ───────────────────────────────────
for p in $PREFIX_LIST; do
  if [ -d "$p/share/icons/Adwaita" ]; then
    rm -rf "$RES/share/icons/Adwaita"
    cp -RL "$p/share/icons/Adwaita" "$RES/share/icons/Adwaita"
    break
  fi
done
if [ ! -d "$RES/share/icons/Adwaita" ]; then
  echo "Peringatan: ikon Adwaita tidak ditemukan" >&2
fi
for p in $PREFIX_LIST; do
  if [ -f "$p/share/icons/hicolor/index.theme" ]; then
    mkdir -p "$RES/share/icons/hicolor"
    cp "$p/share/icons/hicolor/index.theme" "$RES/share/icons/hicolor/index.theme"
    break
  fi
done

# ── 5) Fontconfig: salin conf.d dengan placeholder @RESOURCES@ ──────────────
FONTCONF_DIR=""
FONTCONF_ROOT=""
for p in $PREFIX_LIST; do
  if [ -d "$p/etc/fonts/conf.d" ]; then
    FONTCONF_DIR="$p/etc/fonts/conf.d"
    FONTCONF_ROOT="$p"
    break
  fi
done
if [ -n "$FONTCONF_DIR" ]; then
  rm -rf "$RES/etc/fonts/conf.d"
  cp -RL "$FONTCONF_DIR" "$RES/etc/fonts/conf.d"
  for root in "$FONTCONF_ROOT" "$FONTCONFIG_PREFIX" "$BREW_PREFIX"; do
    [ -n "$root" ] || continue
    find "$RES/etc/fonts/conf.d" -type f -name '*.conf' -exec sed -i '' "s|$root|@RESOURCES@|g" {} +
  done
fi

# ── 6) Ikon aplikasi (.icns) dari SVG lokal ─────────────────────────────────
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

# ── 7) Wrapper executable: set environment resource lalu jalankan binary ───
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

# ── 8) Info.plist ───────────────────────────────────────────────────────────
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
if [ -f "$ROOT/LICENSE" ]; then cp "$ROOT/LICENSE" "$RES/LICENSE"; fi

# Tanda tangani ulang secara ad-hoc (wajib di Apple Silicon setelah dylibbundler
# mengubah install name Mach-O; juga membuat Gatekeeper tidak mengeluh saat build lokal).
if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep --sign - "$OUT_APP" >/dev/null 2>&1 || true
fi

# Buang atribut karantina jika ada (untuk build lokal).
xattr -dr com.apple.quarantine "$OUT_APP" 2>/dev/null || true
echo "Aplikasi dibuat: $OUT_APP"
