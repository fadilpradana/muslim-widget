#!/usr/bin/env bash
# Bangun paket Debian/Ubuntu (.deb) untuk Muslim Widget.
# Pemakaian: packaging/linux/make-deb.sh [binary] [versi] [folder-keluaran]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/muslim-widget}"
VERSION="${2:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
OUT_DIR="${3:-$ROOT/dist}"
ARCH="${ARCH:-amd64}"

[ -x "$BIN" ] || { echo "Binary tidak ditemukan: $BIN" >&2; exit 1; }
command -v dpkg-deb >/dev/null 2>&1 || { echo "Butuh dpkg-deb (paket dpkg-dev)" >&2; exit 1; }
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT="$OUT_DIR/muslim-widget_${VERSION}_${ARCH}.deb"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/mw-deb.XXXXXX")"
chmod 0755 "$STAGE"
cleanup() { rm -rf "$STAGE"; }
trap cleanup EXIT

install -d "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/share/applications" \
  "$STAGE/usr/share/icons/hicolor/scalable/apps" \
  "$STAGE/usr/share/gnome-shell/extensions/muslim-widget@local" \
  "$STAGE/etc/xdg/autostart" \
  "$STAGE/usr/share/doc/muslim-widget"

install -m 0755 "$BIN" "$STAGE/usr/bin/muslim-widget"
cp -a "$ROOT/extension/." "$STAGE/usr/share/gnome-shell/extensions/muslim-widget@local/"
chmod -R u+rwX,go+rX "$STAGE/usr/share/gnome-shell/extensions/muslim-widget@local"
install -m 0644 "$ROOT/assets/icons/subuh.svg" "$STAGE/usr/share/icons/hicolor/scalable/apps/muslim-widget.svg"
install -m 0644 "$ROOT/packaging/linux/muslim-widget.desktop" "$STAGE/usr/share/applications/muslim-widget.desktop"
install -m 0644 "$ROOT/packaging/linux/muslim-widget-autostart.desktop" "$STAGE/etc/xdg/autostart/muslim-widget.desktop"
install -m 0644 "$ROOT/LICENSE" "$STAGE/usr/share/doc/muslim-widget/copyright"
install -m 0644 "$ROOT/README.md" "$STAGE/usr/share/doc/muslim-widget/README.md"

cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: muslim-widget
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)
Depends: libgtk-4-1 (>= 4.14), libx11-6, libdbus-1-3, librsvg2-2, libglib2.0-0, libnotify-bin
Maintainer: fadilpradana <https://github.com/fadilpradana>
Homepage: https://github.com/fadilpradana/muslim-widget
Description: Widget jadwal salat desktop dengan hisab Kemenag RI
 Muslim Widget adalah widget desktop lintas platform untuk jadwal salat
 dengan hisab offline Kemenag RI, kalender Hijriah-Masehi, hari libur
 Indonesia, Google Calendar, notifikasi adzan, dan ekstensi indikator
 top bar GNOME Shell.
CONTROL

cat > "$STAGE/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
POSTINST

cat > "$STAGE/DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0
POSTRM
chmod 0755 "$STAGE/DEBIAN/postinst" "$STAGE/DEBIAN/postrm"

dpkg-deb --build --root-owner-group "$STAGE" "$OUT" >/dev/null
echo "Paket Debian dibuat: $OUT ($(du -h "$OUT" | cut -f1))"
