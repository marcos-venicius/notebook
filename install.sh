#!/usr/bin/env sh
# Builds Notebook, puts the binary on your PATH and registers it with the
# desktop, so that it shows in the launcher (NFR-04). Adapted from csview.
#
# Usage: ./install.sh            (PREFIX defaults to ~/.local)
#        PREFIX=/opt/notebook ./install.sh
set -eu

PREFIX="${PREFIX:-${HOME}/.local}"
BINDIR="${PREFIX}/bin"
DATADIR="${PREFIX}/share"
APPDIR="${DATADIR}/applications"
ICONDIR="${DATADIR}/icons/hicolor"

cd "$(dirname "$0")"

echo "Building..."
cargo build --release

mkdir -p "${BINDIR}"
install -m 755 target/release/notebook "${BINDIR}/notebook"
echo "Installed ${BINDIR}/notebook"

# The icon goes in before the desktop entry that names it: an entry pointing
# at an icon the theme does not have yet shows blank, and some shells keep
# that blank for the session.
mkdir -p "${ICONDIR}/256x256/apps" "${ICONDIR}/scalable/apps"
install -m 644 assets/notebook.png "${ICONDIR}/256x256/apps/notebook.png"
install -m 644 assets/notebook.svg "${ICONDIR}/scalable/apps/notebook.svg"

# Exec gets the absolute path rather than the bare command: a launcher does not
# read a login shell's PATH.
mkdir -p "${APPDIR}"
sed "s|^Exec=.*|Exec=${BINDIR}/notebook|" linux/notebook.desktop >"${APPDIR}/notebook.desktop"
chmod 644 "${APPDIR}/notebook.desktop"
echo "Installed the desktop entry and the icon"

# The caches are refreshed. None is essential (without them the entry shows at
# the next login), so each is optional and allowed to fail.
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "${APPDIR}" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f "${ICONDIR}" || true
fi

case ":${PATH}:" in
  *":${BINDIR}:"*) ;;
  *) echo "Note: ${BINDIR} is not on your PATH, so 'notebook' in a terminal will not work yet." ;;
esac
