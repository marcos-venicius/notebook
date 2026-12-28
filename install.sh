#!/usr/bin/env sh
# Puts Notebook on your PATH and registers it with the desktop, so that it
# shows in the launcher (NFR-04). Run it again to update.
#
# Usage: curl -fsSL https://github.com/marcos-venicius/notebook/releases/latest/download/install.sh | sh
#        curl -fsSL ... | PREFIX=/opt/notebook sh    (PREFIX defaults to ~/.local)
#
# It installs the binary of the latest release. In a clone of the repository,
# `./install.sh --build` builds it from the source instead.
set -eu

REPOSITORY="https://github.com/marcos-venicius/notebook"
PACKAGE="notebook-x86_64-linux.tar.gz"
PREFIX="${PREFIX:-${HOME}/.local}"
BINDIR="${PREFIX}/bin"
DATADIR="${PREFIX}/share"
APPDIR="${DATADIR}/applications"
ICONDIR="${DATADIR}/icons/hicolor"

fail() {
  echo "install: $*" >&2
  exit 1
}

# Downloads the latest release, checks it and goes to its folder.
download() {
  system=$(uname -sm)
  if [ "${system}" != "Linux x86_64" ]; then
    fail "there is no binary for ${system}. In a clone of ${REPOSITORY}, run: ./install.sh --build"
  fi
  for tool in curl tar gzip sha256sum; do
    command -v "${tool}" >/dev/null 2>&1 || fail "needs ${tool}"
  done
  tmp=$(mktemp -d)
  trap 'rm -rf "${tmp}"' EXIT
  trap 'exit 1' HUP INT TERM
  echo "Downloading..."
  for file in "${PACKAGE}" "${PACKAGE}.sha256"; do
    curl -fsSL --proto '=https' -o "${tmp}/${file}" "${REPOSITORY}/releases/latest/download/${file}" ||
      fail "could not download ${file}"
  done
  cd "${tmp}"
  sha256sum -c "${PACKAGE}.sha256" >/dev/null 2>&1 || fail "the download is damaged; try again"
  tar -xzf "${PACKAGE}"
  cd notebook
}

# All of it is in a function called at the end, so that a script cut short on
# its way through the pipe does nothing.
main() {
  case "${1:-}" in
    '')
      download
      binary=notebook
      ;;
    --build)
      cd "$(dirname "$0")"
      echo "Building..."
      cargo build --release --locked
      binary=target/release/notebook
      ;;
    *) fail "unknown option: $1. The only one is --build" ;;
  esac

  mkdir -p "${BINDIR}"
  install -m 755 "${binary}" "${BINDIR}/notebook"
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

  # The window is the system's WebKitGTK, which may not be there.
  if command -v ldd >/dev/null 2>&1; then
    lacking=$(ldd "${BINDIR}/notebook" 2>&1 | grep 'not found' || true)
    if [ -n "${lacking}" ]; then
      echo "Note: Notebook will not open yet, since this system lacks:"
      echo "${lacking}"
      echo "It needs WebKitGTK 4.1: libwebkit2gtk-4.1-0 on Ubuntu and Debian, webkit2gtk4.1 on"
      echo "Fedora, webkit2gtk-4.1 on Arch."
    fi
  fi

  case ":${PATH}:" in
    *":${BINDIR}:"*) ;;
    *) echo "Note: ${BINDIR} is not on your PATH, so 'notebook' in a terminal will not work yet." ;;
  esac
}

main "$@"
