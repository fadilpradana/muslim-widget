#!/usr/bin/env bash
# Muslim Widget — installer Linux satu perintah.
#
# Pemakaian:
#   curl -fsSL https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install.sh | bash
#   ./install.sh                 # dari repo lokal (build dari source)
#   ./install.sh --from-source   # paksa build dari source
#   ./install.sh --no-start      # pasang tanpa langsung menjalankan widget
#   ./install.sh --uninstall     # lepas pemasangan (config & cache tetap disimpan)
#
# Yang dipasang:
#   ~/.local/bin/muslim-widget
#   ~/.local/share/applications/muslim-widget.desktop
#   ~/.config/autostart/muslim-widget.desktop
#   ~/.local/share/icons/hicolor/scalable/apps/muslim-widget.svg
#   ~/.local/share/gnome-shell/extensions/muslim-widget@local/  (bila GNOME terdeteksi)
set -euo pipefail

REPO="fadilpradana/muslim-widget"
REPO_URL="https://github.com/${REPO}"
ASSET_URL="${REPO_URL}/releases/latest/download/muslim-widget-linux-x86_64.tar.gz"
BIN_DIR="${HOME}/.local/bin"
BIN="${BIN_DIR}/muslim-widget"
APP_DIR="${HOME}/.local/share/applications"
AUTO_DIR="${HOME}/.config/autostart"
EXT_DIR="${HOME}/.local/share/gnome-shell/extensions/muslim-widget@local"
ICON_DIR="${HOME}/.local/share/icons/hicolor/scalable/apps"
EXT_ID="muslim-widget@local"

FROM_SOURCE=0
NO_START=0
UNINSTALL=0
NO_EXTENSION=0

say()  { printf '\033[1;36m[Muslim Widget]\033[0m %s\n' "$*"; }
ok()   { printf '\033[1;32m  ✓\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m  !\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31m  ✗ %s\033[0m\n' "$*" >&2; exit 1; }

usage() {
  cat <<'USAGE'
Muslim Widget — installer Linux satu perintah.

Pemakaian:
  curl -fsSL https://raw.githubusercontent.com/fadilpradana/muslim-widget/main/install.sh | bash
  ./install.sh                 # dari repo lokal (build dari source)
  ./install.sh --from-source   # paksa build dari source
  ./install.sh --no-start      # pasang tanpa langsung menjalankan widget
  ./install.sh --uninstall     # lepas pemasangan (config & cache tetap disimpan)

Opsi:
  --from-source   Paksa build dari source (butuh Rust/Cargo).
  --no-start      Jangan jalankan widget setelah pemasangan.
  --no-extension  Jangan pasang ekstensi top bar GNOME.
  --uninstall     Hapus binary, launcher, autostart, ikon, dan ekstensi.
  -h, --help      Tampilkan bantuan ini.

Yang dipasang:
  ~/.local/bin/muslim-widget
  ~/.local/share/applications/muslim-widget.desktop
  ~/.config/autostart/muslim-widget.desktop
  ~/.local/share/icons/hicolor/scalable/apps/muslim-widget.svg
  ~/.local/share/gnome-shell/extensions/muslim-widget@local/  (bila GNOME terdeteksi)
USAGE
}

for arg in "$@"; do
  case "$arg" in
    --from-source) FROM_SOURCE=1 ;;
    --no-start) NO_START=1 ;;
    --no-extension) NO_EXTENSION=1 ;;
    --uninstall) UNINSTALL=1 ;;
    -h|--help) usage; exit 0 ;;
    *) die "Opsi tidak dikenal: $arg (pakai --help)" ;;
  esac
done

[ "$(uname -s)" = "Linux" ] || die "Skrip ini untuk Linux. Windows: install.ps1 · macOS: install-macos.sh"

SCRIPT_DIR=""
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi
LOCAL_SRC=""
if [ -n "$SCRIPT_DIR" ] && [ -f "$SCRIPT_DIR/Cargo.toml" ] && [ -f "$SCRIPT_DIR/src/main.rs" ]; then
  LOCAL_SRC="$SCRIPT_DIR"
fi

TMP="$(mktemp -d "${TMPDIR:-/tmp}/muslim-widget-install.XXXXXX")"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT

run_root() {
  if [ "$(id -u)" -eq 0 ]; then "$@"
  elif command -v sudo >/dev/null 2>&1; then sudo "$@"
  else die "Butuh hak akses root untuk memasang dependensi. Jalankan sebagai root atau pasang manual: $*"; fi
}

disable_extension() {
  command -v gnome-extensions >/dev/null 2>&1 && gnome-extensions disable "$EXT_ID" >/dev/null 2>&1 || true
}

if [ "$UNINSTALL" -eq 1 ]; then
  say "Melepas Muslim Widget..."
  pkill -x muslim-widget >/dev/null 2>&1 || true
  disable_extension
  rm -rf "$EXT_DIR"
  rm -f "$BIN" "$APP_DIR/muslim-widget.desktop" "$AUTO_DIR/muslim-widget.desktop" "$ICON_DIR/muslim-widget.svg"
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
  ok "Binary, launcher, autostart, ikon, dan ekstensi dihapus."
  ok "Konfigurasi (~/.config/muslim-widget) dan cache (~/.cache/muslim_widget_*.json) tetap disimpan."
  exit 0
fi

# Mengembalikan 0 bila ada dependensi yang belum lengkap.
need_deps() {
  command -v pkg-config >/dev/null 2>&1 || return 0
  command -v cc >/dev/null 2>&1 || return 0
  pkg-config --exists gtk4 2>/dev/null || return 0
  pkg-config --exists x11 2>/dev/null || return 0
  return 1
}

install_deps() {
  if ! need_deps; then return 0; fi
  say "Memasang dependensi sistem (GTK4, X11, pkg-config, compiler)..."
  if command -v apt-get >/dev/null 2>&1; then
    run_root env DEBIAN_FRONTEND=noninteractive apt-get update -qq
    run_root env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
      build-essential pkg-config libgtk-4-dev libx11-dev libdbus-1-dev libnotify-bin librsvg2-common curl tar ca-certificates
  elif command -v dnf >/dev/null 2>&1; then
    run_root dnf install -y gcc gcc-c++ make pkgconf-pkg-config gtk4-devel libX11-devel dbus-devel libnotify librsvg2 curl tar
  elif command -v pacman >/dev/null 2>&1; then
    run_root pacman -Sy --needed --noconfirm base-devel pkgconf gtk4 libx11 dbus libnotify librsvg curl tar
  elif command -v zypper >/dev/null 2>&1; then
    run_root zypper --non-interactive install gcc gcc-c++ make pkg-config gtk4-devel libX11-devel dbus-1-devel libnotify-tools librsvg2 curl tar
  else
    die "Distribusi belum didukung installer otomatis. Pasang manual: GTK4 >= 4.14 (dev), libX11 (dev), pkg-config, compiler C, curl, tar."
  fi
  if need_deps; then die "Dependensi belum lengkap setelah instalasi. Pastikan paket GTK4 >= 4.14 tersedia."; fi
  ok "Dependensi sistem siap."
}

ensure_rust() {
  if ! command -v cargo >/dev/null 2>&1; then
    if [ -f "${HOME}/.cargo/env" ]; then
      # shellcheck disable=SC1091
      . "${HOME}/.cargo/env"
    fi
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    say "Rust/Cargo belum ada — memasang rustup (toolchain minimal)..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o "$TMP/rustup-init.sh"
    sh "$TMP/rustup-init.sh" -y --profile minimal --no-modify-path
    # shellcheck disable=SC1091
    . "${HOME}/.cargo/env"
  fi
  command -v cargo >/dev/null 2>&1 || die "Cargo gagal dipasang."
  ok "Rust: $(cargo --version)"
}

check_gtk_version() {
  if command -v pkg-config >/dev/null 2>&1 && pkg-config --exists gtk4; then
    ver="$(pkg-config --modversion gtk4)"
    if ! pkg-config --atleast-version=4.14 gtk4; then
      warn "GTK4 terdeteksi versi ${ver}; Muslim Widget membutuhkan GTK4 >= 4.14."
      return 1
    fi
    ok "GTK4 ${ver} terdeteksi."
  fi
  return 0
}

install_deps
check_gtk_version || die "Perbarui GTK4 ke >= 4.14 lalu jalankan ulang installer."

# ── 1) Coba binary rilis prebuilt (cepat, tanpa Rust) ──────────────────────
GOT_PREBUILT=0
SRC_FOR_EXT=""
if [ "$FROM_SOURCE" -eq 0 ] && [ -z "$LOCAL_SRC" ]; then
  say "Mencoba mengunduh binary rilis terbaru..."
  if curl -fsSL --retry 2 --connect-timeout 15 -o "$TMP/release.tar.gz" "$ASSET_URL" 2>/dev/null; then
    mkdir -p "$TMP/release"
    if tar -xzf "$TMP/release.tar.gz" -C "$TMP/release" 2>/dev/null; then
      CANDIDATE="$TMP/release/muslim-widget"
      if [ -f "$CANDIDATE" ] && chmod +x "$CANDIDATE" && "$CANDIDATE" --version >/dev/null 2>&1; then
        INSTALL_BIN="$CANDIDATE"
        GOT_PREBUILT=1
        [ -d "$TMP/release/extension" ] && SRC_FOR_EXT="$TMP/release"
        ok "Binary rilis siap: $("$CANDIDATE" --version)"
      else
        warn "Binary rilis tidak cocok dengan sistem ini — akan build dari source."
      fi
    fi
  else
    warn "Rilis prebuilt belum tersedia / tidak dapat diunduh — akan build dari source."
  fi
fi

# ── 2) Build dari source bila perlu ─────────────────────────────────────────
if [ "$GOT_PREBUILT" -eq 0 ]; then
  BUILD_DIR=""
  if [ -n "$LOCAL_SRC" ]; then
    BUILD_DIR="$LOCAL_SRC"
    SRC_FOR_EXT="$LOCAL_SRC"
    ok "Memakai source lokal: $BUILD_DIR"
  else
    say "Mengunduh source Muslim Widget..."
    mkdir -p "$TMP/src"
    curl -fsSL --retry 3 "${REPO_URL}/archive/refs/heads/main.tar.gz" -o "$TMP/src.tar.gz" \
      || die "Gagal mengunduh source dari GitHub."
    tar -xzf "$TMP/src.tar.gz" -C "$TMP/src"
    BUILD_DIR="$(find "$TMP/src" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
    [ -n "$BUILD_DIR" ] && [ -f "$BUILD_DIR/Cargo.toml" ] || die "Arsip source tidak valid."
    SRC_FOR_EXT="$BUILD_DIR"
  fi
  ensure_rust
  check_gtk_version || die "Perbarui GTK4 ke >= 4.14 lalu jalankan ulang installer."
  say "Membangun Muslim Widget (release)..."
  ( cd "$BUILD_DIR" && cargo build --release )
  INSTALL_BIN="$BUILD_DIR/target/release/muslim-widget"
  [ -x "$INSTALL_BIN" ] || die "Build selesai tetapi binary tidak ditemukan."
  ok "Build selesai: $("$INSTALL_BIN" --version)"
fi

# ── 3) Pasang binary, ikon, launcher, autostart ─────────────────────────────
say "Memasang Muslim Widget..."
mkdir -p "$BIN_DIR" "$APP_DIR" "$AUTO_DIR" "$ICON_DIR"
pkill -x muslim-widget >/dev/null 2>&1 || true
sleep 0.3
install -m 0755 "$INSTALL_BIN" "$BIN"

ICON_SRC=""
for cand in "$SRC_FOR_EXT/assets/icons/subuh.svg" "$LOCAL_SRC/assets/icons/subuh.svg"; do
  if [ -n "$cand" ] && [ -f "$cand" ]; then ICON_SRC="$cand"; break; fi
done
if [ -n "$ICON_SRC" ]; then
  install -m 0644 "$ICON_SRC" "$ICON_DIR/muslim-widget.svg"
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$HOME/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

cat > "$APP_DIR/muslim-widget.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Muslim Widget
GenericName=Pengaturan Widget Jadwal Salat
Comment=Widget jadwal salat, kalender Hijriah, notifikasi, dan indikator top bar GNOME
Exec=env GDK_BACKEND=x11 ${BIN} --settings
Icon=muslim-widget
Terminal=false
StartupNotify=false
StartupWMClass=com.muslimwidget.desktop
X-GNOME-UsesNotifications=true
Categories=Utility;Clock;
DESKTOP
chmod 0644 "$APP_DIR/muslim-widget.desktop"

cat > "$AUTO_DIR/muslim-widget.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Muslim Widget
Comment=Widget desktop jadwal salat + indikator top bar GNOME
Exec=env GDK_BACKEND=x11 ${BIN}
Icon=muslim-widget
Terminal=false
StartupNotify=false
X-GNOME-Autostart-enabled=true
X-GNOME-Autostart-Delay=0
Categories=Utility;Clock;
DESKTOP
chmod 0644 "$AUTO_DIR/muslim-widget.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
ok "Binary, ikon, launcher, dan autostart terpasang."

# ── 4) Ekstensi top bar GNOME (opsional, hanya bila GNOME terdeteksi) ──────
if [ "$NO_EXTENSION" -eq 0 ]; then
  EXT_SRC=""
  for cand in "$SRC_FOR_EXT/extension" "$LOCAL_SRC/extension"; do
    if [ -n "$cand" ] && [ -f "$cand/metadata.json" ]; then EXT_SRC="$cand"; break; fi
  done
  IS_GNOME=0
  if [ "${XDG_CURRENT_DESKTOP:-}" = *GNOME* ] || [ "${XDG_CURRENT_DESKTOP:-}" = *Zorin* ] || command -v gnome-extensions >/dev/null 2>&1; then
    IS_GNOME=1
  fi
  if [ -n "$EXT_SRC" ] && [ "$IS_GNOME" -eq 1 ]; then
    mkdir -p "$(dirname "$EXT_DIR")"
    rm -rf "$EXT_DIR"
    mkdir -p "$EXT_DIR"
    cp -a "$EXT_SRC/." "$EXT_DIR/"
    chmod -R u+rwX,go+rX "$EXT_DIR"
    if command -v gnome-extensions >/dev/null 2>&1; then
      gnome-extensions enable "$EXT_ID" >/dev/null 2>&1 || true
    fi
    if command -v gsettings >/dev/null 2>&1; then
      cur="$(gsettings get org.gnome.shell enabled-extensions 2>/dev/null || true)"
      if [ -n "$cur" ] && [ "$cur" != "@as []" ] && [[ "$cur" != *"'${EXT_ID}'"* ]]; then
        new="${cur%]}, '${EXT_ID}']"
        gsettings set org.gnome.shell enabled-extensions "$new" >/dev/null 2>&1 || true
      elif [ "$cur" = "@as []" ]; then
        gsettings set org.gnome.shell enabled-extensions "['${EXT_ID}']" >/dev/null 2>&1 || true
      fi
    fi
    ok "Ekstensi top bar GNOME dipasang di $EXT_DIR"
  else
    warn "GNOME tidak terdeteksi — ekstensi top bar dilewati (widget desktop tetap berfungsi)."
  fi
fi

# ── 5) Jalankan widget sekarang ─────────────────────────────────────────────
if [ "$NO_START" -eq 0 ]; then
  if [ -n "${DISPLAY:-}" ]; then
    setsid -f env GDK_BACKEND=x11 "$BIN" >/dev/null 2>&1 < /dev/null || (nohup env GDK_BACKEND=x11 "$BIN" >/dev/null 2>&1 &)
    ok "Muslim Widget dijalankan."
  else
    warn "DISPLAY tidak tersedia (mis. dijalankan lewat SSH) — jalankan 'muslim-widget' saat masuk sesi desktop."
  fi
fi

cat <<EOF

✨ Muslim Widget siap dipakai!

  • Widget desktop : berjalan otomatis saat login (autostart aktif)
  • Pengaturan     : buka menu aplikasi → "Muslim Widget", atau jalankan: muslim-widget --settings
  • Top bar GNOME  : jika indikator belum muncul, logout/login sekali atau tekan Alt+F2 → r → Enter
  • Geser widget   : Alt + drag, atau klik kanan → Mode Geser
  • Perbarui lokasi: klik kanan widget → Perbarui Lokasi

  Config : ~/.config/muslim-widget/config.json
  Cache  : ~/.cache/muslim_widget_*.json
  Lepas  : curl -fsSL ${REPO_URL}/raw/main/install.sh | bash -s -- --uninstall
EOF
