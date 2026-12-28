#!/usr/bin/env sh
# Undoes install.sh. Set PREFIX to the same value it was installed with.
#
# Usage: curl -fsSL https://github.com/marcos-venicius/notebook/releases/latest/download/uninstall.sh | sh
set -eu

PREFIX="${PREFIX:-${HOME}/.local}"
BINDIR="${PREFIX}/bin"
DATADIR="${PREFIX}/share"
APPDIR="${DATADIR}/applications"
ICONDIR="${DATADIR}/icons/hicolor"

rm -f \
  "${BINDIR}/notebook" \
  "${APPDIR}/notebook.desktop" \
  "${ICONDIR}/256x256/apps/notebook.png" \
  "${ICONDIR}/scalable/apps/notebook.svg"

echo "Removed Notebook from ${PREFIX}"

# The same caches as install.sh, optional for the same reason.
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APPDIR}" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "${ICONDIR}" || true
fi

# They are the user's.
echo "Your notes and settings are kept."
