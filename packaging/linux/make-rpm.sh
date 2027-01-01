#!/usr/bin/env bash
# Bangun paket RPM (Fedora / RHEL / openSUSE) untuk Muslim Widget.
# Pemakaian: packaging/linux/make-rpm.sh [binary] [versi] [folder-keluaran]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${1:-$ROOT/target/release/muslim-widget}"
VERSION="${2:-$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -n1)}"
OUT_DIR="${3:-$ROOT/dist}"
ARCH="${RPM_ARCH:-x86_64}"

[ -x "$BIN" ] || { echo "Binary tidak ditemukan: $BIN" >&2; exit 1; }
command -v rpmbuild >/dev/null 2>&1 || { echo "Butuh rpmbuild (paket rpm / rpm-build)" >&2; exit 1; }
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

TOP="$(mktemp -d "${TMPDIR:-/tmp}/mw-rpm.XXXXXX")"
cleanup() { rm -rf "$TOP"; }
trap cleanup EXIT
mkdir -p "$TOP"/{BUILD,RPMS,SOURCES,SPECS,SRPMS,BUILDROOT}
STAGE="$TOP/stage"
install -d "$STAGE/usr/bin" \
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
install -m 0644 "$ROOT/LICENSE" "$STAGE/usr/share/doc/muslim-widget/LICENSE"
install -m 0644 "$ROOT/README.md" "$STAGE/usr/share/doc/muslim-widget/README.md"

cat > "$TOP/SPECS/muslim-widget.spec" <<SPEC
%global debug_package %{nil}
Name:           muslim-widget
Version:        ${VERSION}
Release:        1%{?dist}
Summary:        Widget jadwal salat desktop dengan hisab Kemenag RI
License:        MIT
URL:            https://github.com/fadilpradana/muslim-widget
BuildArch:      ${ARCH}
# Dependensi runtime (GTK4 >= 4.14, X11, librsvg, dll.) dihasilkan otomatis
# dari shared library ELF agar kompatibel lintas Fedora / RHEL / openSUSE.

%description
Muslim Widget adalah widget desktop lintas platform untuk jadwal salat
dengan hisab offline Kemenag RI, kalender Hijriah-Masehi, hari libur
Indonesia, Google Calendar, notifikasi adzan, dan ekstensi indikator
top bar GNOME Shell.

%install
cp -a %{mwstage}/. %{buildroot}/

%post
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0

%postun
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
exit 0

%files
/usr/bin/muslim-widget
/usr/share/applications/muslim-widget.desktop
/usr/share/icons/hicolor/scalable/apps/muslim-widget.svg
/usr/share/gnome-shell/extensions/muslim-widget@local
/etc/xdg/autostart/muslim-widget.desktop
/usr/share/doc/muslim-widget
SPEC

rpmbuild -bb \
  --define "_topdir $TOP" \
  --define "mwstage $STAGE" \
  --define "_build_id_links none" \
  --target "$ARCH" \
  "$TOP/SPECS/muslim-widget.spec" >/dev/null

RPM_FILE="$(find "$TOP/RPMS" -name "muslim-widget-${VERSION}-*.rpm" | head -n 1)"
[ -n "$RPM_FILE" ] || { echo "rpmbuild tidak menghasilkan file .rpm" >&2; exit 1; }
OUT="$OUT_DIR/muslim-widget-${VERSION}-1.${ARCH}.rpm"
cp "$RPM_FILE" "$OUT"
echo "Paket RPM dibuat: $OUT ($(du -h "$OUT" | cut -f1))"
