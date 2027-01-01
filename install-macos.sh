#!/usr/bin/env bash
# Muslim Widget — installer macOS satu perintah.
#
# Pemakaian:
#   curl -fsSL https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install-macos.sh | bash
#   ./install-macos.sh              # pasang dari repo lokal (build dari source)
#   ./install-macos.sh --from-source
#   ./install-macos.sh --uninstall  # lepas aplikasi & autostart (config tetap)
#   ./install-macos.sh --no-start
set -euo pipefail

REPO="fadilpradana/muslim-widget"
REPO_URL="https://github.com/${REPO}"
APP_NAME="Muslim Widget.app"
DEST_DIR="${HOME}/Applications"
DEST_APP="${DEST_DIR}/${APP_NAME}"
PLIST="${HOME}/Library/LaunchAgents/com.muslimwidget.desktop.plist"
LABEL="com.muslimwidget.desktop"
FROM_SOURCE=0
UNINSTALL=0
NO_START=0

say()  { printf '\033[1;36m[Muslim Widget]\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m  ✓\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m  !\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m  ✗ %s\033[0m\n' "$*" >&2; exit 1; }

for arg in "$@"; do
  case "$arg" in
    --from-source) FROM_SOURCE=1 ;;
    --uninstall) UNINSTALL=1 ;;
    --no-start) NO_START=1 ;;
    -h|--help)
      sed -n '2,10p' "$0" 2>/dev/null | sed 's/^# \{0,1\}//' || true
      exit 0 ;;
    *) die "Opsi tidak dikenal: $arg" ;;
  esac
done

[ "$(uname -s)" = "Darwin" ] || die "Skrip ini untuk macOS. Linux: install.sh · Windows: install.ps1"

SCRIPT_DIR=""
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi
LOCAL_SRC=""
if [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/Cargo.toml" ] && [ -f "$SCRIPT_DIR/src/main.rs" ]; then
  LOCAL_SRC="$SCRIPT_DIR"
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/muslim-widget-macos.XXXXXX")"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT

stop_agent() {
  launchctl bootout "gui/$(id -u)/${LABEL}" >/dev/null 2>&1 || true
  launchctl bootout "gui/$(id -u)" "$PLIST" >/dev/null 2>&1 || true
  pkill -x muslim-widget-bin >/dev/null 2>&1 || true
  pkill -f "Muslim Widget.app/Contents/MacOS/muslim-widget" >/dev/null 2>&1 || true
}

if [ "$UNINSTALL" -eq 1 ]; then
  say "Melepas Muslim Widget..."
  stop_agent
  rm -f "$PLIST"
  rm -rf "$DEST_APP"
  ok "Aplikasi dan autostart dihapus."
  ok "Konfigurasi (~/Library/Application Support/muslim-widget) dan cache tetap disimpan."
  exit 0
fi

build_from_source() {
  local need_brew=() env_prefix="" arch
  arch="$(uname -m)"
  command -v brew >/dev/null 2>&1 || die "Homebrew belum terpasang. Pasang dari https://brew.sh lalu jalankan ulang, atau unduh rilis prebuilt."

  if [ "$arch" = "x86_64" ]; then
    # Homebrew tidak lagi menyediakan bottle x86_64 macOS untuk GTK4 (build
    # dari source sangat lama), jadi dependensi diambil dari conda-forge.
    brew list dylibbundler >/dev/null 2>&1 || need_brew+=(dylibbundler)
    if [ "${#need_brew[@]}" -gt 0 ]; then
      say "Memasang dependensi Homebrew: ${need_brew[*]} ..."
      brew install "${need_brew[@]}"
    fi
    env_prefix="$TMP/conda-env"
    say "Menyiapkan GTK4 + librsvg + ikon Adwaita via conda-forge (micromamba)..."
    mkdir -p "$TMP/micromamba"
    curl -Ls https://micro.mamba.pm/api/micromamba/osx-64/latest \
      | tar -xvj -C "$TMP/micromamba" bin/micromamba
    MAMBA_ROOT_PREFIX="$TMP/micromamba-root" "$TMP/micromamba/bin/micromamba" create -y \
      -p "$env_prefix" -c conda-forge \
      gtk4 librsvg adwaita-icon-theme pkg-config zlib expat libxml2-devel gettext
    export CONDA_PREFIX="$env_prefix"
    export PKG_CONFIG_PATH="$env_prefix/lib/pkgconfig"
    export LIBRARY_PATH="$env_prefix/lib"
    export CPATH="$env_prefix/include"
    export DYLD_FALLBACK_LIBRARY_PATH="$env_prefix/lib"
    export RUSTFLAGS="-L native=$env_prefix/lib -C link-arg=-Wl,-rpath,$env_prefix/lib -C link-arg=-Wl,-headerpad_max_install_names"
    export GLIB_PREFIX="$env_prefix" GTK4_PREFIX="$env_prefix" GDK_PIXBUF_PREFIX="$env_prefix"
    export LIBRSVG_PREFIX="$env_prefix" FONTCONFIG_PREFIX="$env_prefix" ADWAITA_PREFIX="$env_prefix"
    export PATH="$env_prefix/bin:$PATH"
  else
    brew list gtk4 >/dev/null 2>&1 || need_brew+=(gtk4)
    brew list librsvg >/dev/null 2>&1 || need_brew+=(librsvg)
    brew list adwaita-icon-theme >/dev/null 2>&1 || need_brew+=(adwaita-icon-theme)
    brew list dylibbundler >/dev/null 2>&1 || need_brew+=(dylibbundler)
    brew list pkg-config >/dev/null 2>&1 || brew list pkgconf >/dev/null 2>&1 || need_brew+=(pkg-config)
    if [ "${#need_brew[@]}" -gt 0 ]; then
      say "Memasang dependensi Homebrew: ${need_brew[*]} ..."
      brew install "${need_brew[@]}"
    fi
    export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-headerpad_max_install_names"
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    say "Memasang Rust via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$TMP/rustup-init.sh"
    sh "$TMP/rustup-init.sh" -y --profile minimal --no-modify-path
    . "$HOME/.cargo/env"
  fi
  local build_dir
  if [ -n "$LOCAL_SRC" ]; then
    build_dir="$LOCAL_SRC"
  else
    say "Mengunduh source Muslim Widget..."
    mkdir -p "$TMP/src"
    curl -fsSL --retry 3 "${REPO_URL}/archive/refs/heads/main.tar.gz" -o "$TMP/src.tar.gz"
    tar -xzf "$TMP/src.tar.gz" -C "$TMP/src"
    build_dir="$(find "$TMP/src" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
  fi
  say "Membangun Muslim Widget (release)..."
  ( cd "$build_dir" && cargo build --release )
  local app_version
  app_version="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$build_dir/Cargo.toml" | head -n1)"
  "$build_dir/packaging/macos/make-app.sh" "$build_dir/target/release/muslim-widget" "$TMP/${APP_NAME}" "${app_version:-0.0.0}"
  BUILT_APP="$TMP/${APP_NAME}"
}

BUILT_APP=""
if [ "$FROM_SOURCE" -eq 0 ] && [ -z "$LOCAL_SRC" ]; then
  ARCH="$(uname -m)"
  case "$ARCH" in
    arm64) ASSET_ARCH="arm64" ;;
    x86_64) ASSET_ARCH="x86_64" ;;
    *) die "Arsitektur $ARCH belum didukung." ;;
  esac
  ASSET_BASE="${REPO_URL}/releases/latest/download/muslim-widget-macos-${ASSET_ARCH}"
  say "Mengunduh Muslim Widget untuk macOS (${ASSET_ARCH})..."
  # 1) Utamakan DMG (mount, salin "Muslim Widget.app", detach).
  if curl -fsSL --retry 2 --connect-timeout 15 -o "$TMP/macos.dmg" "${ASSET_BASE}.dmg" 2>/dev/null; then
    MOUNT="$TMP/dmg"
    mkdir -p "$MOUNT"
    if hdiutil attach -nobrowse -readonly -mountpoint "$MOUNT" "$TMP/macos.dmg" >/dev/null 2>&1; then
      if [ -d "$MOUNT/${APP_NAME}" ]; then
        cp -R "$MOUNT/${APP_NAME}" "$TMP/${APP_NAME}"
        BUILT_APP="$TMP/${APP_NAME}"
        ok "Paket DMG rilis siap."
      fi
      hdiutil detach "$MOUNT" >/dev/null 2>&1 || true
    else
      warn "DMG tidak dapat di-mount — mencoba arsip tar.gz."
    fi
  fi
  # 2) Cadangan: arsip tar.gz rilis.
  if [ -z "$BUILT_APP" ]; then
    if curl -fsSL --retry 2 --connect-timeout 15 -o "$TMP/macos.tar.gz" "${ASSET_BASE}.tar.gz" 2>/dev/null; then
      mkdir -p "$TMP/release"
      if tar -xzf "$TMP/macos.tar.gz" -C "$TMP/release" 2>/dev/null && [ -d "$TMP/release/${APP_NAME}" ]; then
        BUILT_APP="$TMP/release/${APP_NAME}"
        ok "Paket rilis siap."
      else
        warn "Arsip rilis tidak valid — akan build dari source."
      fi
    else
      warn "Rilis prebuilt belum tersedia / tidak dapat diunduh — akan build dari source."
    fi
  fi
fi
if [ -z "$BUILT_APP" ]; then
  build_from_source
fi

say "Memasang ke $DEST_APP ..."
stop_agent
mkdir -p "$DEST_DIR"
rm -rf "$DEST_APP"
cp -R "$BUILT_APP" "$DEST_APP"
xattr -dr com.apple.quarantine "$DEST_APP" >/dev/null 2>&1 || true
chmod +x "$DEST_APP/Contents/MacOS/muslim-widget" "$DEST_APP/Contents/MacOS/muslim-widget-bin" 2>/dev/null || true
ok "Aplikasi terpasang."

# Autostart saat login (LaunchAgent).
mkdir -p "$(dirname "$PLIST")"
cat > "$PLIST" <<PLISTXML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>${LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>${DEST_APP}/Contents/MacOS/muslim-widget</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
PLISTXML
if launchctl bootstrap "gui/$(id -u)" "$PLIST" >/dev/null 2>&1; then
  ok "Autostart (LaunchAgent) aktif."
else
  launchctl load -w "$PLIST" >/dev/null 2>&1 || warn "LaunchAgent belum bisa dimuat sekarang; akan aktif otomatis saat login berikutnya."
fi

if [ "$NO_START" -eq 0 ]; then
  open -na "$DEST_APP" >/dev/null 2>&1 || nohup "$DEST_APP/Contents/MacOS/muslim-widget" >/dev/null 2>&1 &
  ok "Muslim Widget dijalankan."
fi

cat <<INFO

✨ Muslim Widget siap dipakai!

  • Aplikasi   : ${DEST_APP}
  • Pengaturan : klik kanan widget → Pengaturan..., atau:
                 "${DEST_APP}/Contents/MacOS/muslim-widget" --settings
  • Geser      : Alt/Option + drag, atau klik kanan → Mode Geser
  • Autostart  : ~/Library/LaunchAgents/${LABEL}.plist
  • Config     : ~/Library/Application Support/muslim-widget/config.json
  • Lepas      : curl -fsSL ${REPO_URL}/raw/main/install-macos.sh | bash -s -- --uninstall

  Catatan: indikator top bar GNOME hanya tersedia di Linux/GNOME.
INFO
