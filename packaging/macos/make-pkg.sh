#!/usr/bin/env bash
# Bangun paket installer (.pkg) macOS yang memasang "Muslim Widget.app" ke /Applications
# dan membuat LaunchAgent autostart untuk pengguna yang sedang login.
# Pemakaian: packaging/macos/make-pkg.sh <Muslim Widget.app> [versi] [folder-keluaran] [arch]
set -euo pipefail

APP="${1:?path Muslim Widget.app}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${2:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
OUT_DIR="${3:-$ROOT/dist}"
ARCH="${4:-$(uname -m)}"

[ "$(uname -s)" = "Darwin" ] || { echo "make-pkg.sh hanya untuk macOS" >&2; exit 1; }
[ -d "$APP" ] || { echo "Aplikasi tidak ditemukan: $APP" >&2; exit 1; }
command -v pkgbuild >/dev/null 2>&1 || { echo "Butuh pkgbuild" >&2; exit 1; }
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT="$OUT_DIR/muslim-widget-macos-${ARCH}.pkg"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/mw-pkg.XXXXXX")"
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT
mkdir -p "$STAGE/root/Applications" "$STAGE/scripts"
cp -R "$APP" "$STAGE/root/Applications/Muslim Widget.app"

cat > "$STAGE/scripts/postinstall" <<'POSTINSTALL'
#!/bin/bash
# Dibuat otomatis oleh make-pkg.sh. Dijalankan sebagai root oleh Installer.
APP="/Applications/Muslim Widget.app"
LOG="/tmp/muslim-widget-pkg-postinstall.log"
: > "$LOG" 2>/dev/null || true
CONSOLE_USER="$(stat -f '%Su' /dev/console 2>/dev/null || true)"
if [ -n "$CONSOLE_USER" ] && [ "$CONSOLE_USER" != "root" ] && [ "$CONSOLE_USER" != "loginwindow" ]; then
  HOME_DIR="$(dscl . -read "/Users/$CONSOLE_USER" NFSHomeDirectory 2>/dev/null | awk '{print $2}')"
  [ -n "$HOME_DIR" ] || HOME_DIR="/Users/$CONSOLE_USER"
  UID_NUM="$(id -u "$CONSOLE_USER" 2>/dev/null || true)"
  LA="$HOME_DIR/Library/LaunchAgents"
  PLIST="$LA/com.muslimwidget.desktop.plist"
  mkdir -p "$LA"
  cat > "$PLIST" <<PLISTXML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>com.muslimwidget.desktop</string>
  <key>ProgramArguments</key>
  <array>
    <string>${APP}/Contents/MacOS/muslim-widget</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>ProcessType</key><string>Interactive</string>
  <key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
PLISTXML
  chown "$CONSOLE_USER" "$PLIST" 2>/dev/null || true
  chmod 644 "$PLIST" 2>/dev/null || true
  if [ -n "$UID_NUM" ]; then
    launchctl bootout "gui/${UID_NUM}/com.muslimwidget.desktop" >/dev/null 2>&1 || true
    launchctl asuser "$UID_NUM" launchctl bootstrap "gui/${UID_NUM}" "$PLIST" >>"$LOG" 2>&1 || true
  fi
  xattr -dr com.apple.quarantine "$APP" >/dev/null 2>&1 || true
fi
exit 0
POSTINSTALL
chmod 0755 "$STAGE/scripts/postinstall"

rm -f "$OUT"
pkgbuild --root "$STAGE/root" --scripts "$STAGE/scripts" \
  --identifier com.muslimwidget.desktop --version "$VERSION" \
  --install-location / --ownership recommended "$OUT" >/dev/null
echo "PKG dibuat: $OUT ($(du -h "$OUT" | cut -f1))"
