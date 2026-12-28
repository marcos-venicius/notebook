#!/usr/bin/env bash
#
# Mutation testing for install.sh, uninstall.sh and scripts/package.sh (NFR-04,
# NFR-09).
#
# Shell has no standard mutation tool, so the mutants are listed here by hand,
# as for the commit-msg hook: each one replaces a piece of a script that occurs
# exactly once with a broken version, and scripts/tests/install.test.sh must
# fail against every mutated copy. A mutant whose text no longer occurs in its
# script is reported as stale, so a change to the scripts cannot quietly retire
# one.
#
# Left out as equivalent: anchoring the Exec line's pattern (`^Exec=`) or
# not. No other line of linux/notebook.desktop holds "Exec=", so both rewrite
# the same line.
#
# Usage: scripts/tests/install.mutate.sh
# Exit status: 0 when every mutant is killed, 1 otherwise.

set -euo pipefail
export LC_ALL=C.UTF-8

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "${here}/../.." && pwd)
suite=${here}/install.test.sh
tmp=$(mktemp -d)
trap 'rm -rf "${tmp}"' EXIT

# One block per mutant: the script, the text to find, then what replaces it.
IFS= read -r -d '' spec <<'MUTANTS' || true
==== install.sh
set -eu
---- replace
set -u
==== install.sh
PREFIX="${PREFIX:-${HOME}/.local}"
---- replace
PREFIX="${PREFIX:-${HOME}/local}"
==== install.sh
cd "$(dirname "$0")"
---- replace

==== install.sh
install -m 644 assets/notebook.png
---- replace
install -m 600 assets/notebook.png
==== install.sh
install -m 644 assets/notebook.png "${ICONDIR}/256x256/apps/notebook.png"
---- replace
install -m 644 assets/notebook.svg "${ICONDIR}/256x256/apps/notebook.png"
==== install.sh
install -m 644 assets/notebook.svg
---- replace
install -m 600 assets/notebook.svg
==== install.sh
Exec=${BINDIR}/notebook|
---- replace
Exec=notebook|
==== install.sh
chmod 644 "${APPDIR}/notebook.desktop"
---- replace
chmod 600 "${APPDIR}/notebook.desktop"
==== install.sh
  update-desktop-database "${APPDIR}" || true
---- replace
  true
==== install.sh
  update-desktop-database "${APPDIR}" || true
---- replace
  update-desktop-database "${APPDIR}"
==== install.sh
  gtk-update-icon-cache -q -t -f "${ICONDIR}" || true
---- replace
  true
==== install.sh
  gtk-update-icon-cache -q -t -f "${ICONDIR}" || true
---- replace
  gtk-update-icon-cache -q -t -f "${ICONDIR}"
==== install.sh
if command -v update-desktop-database >/dev/null 2>&1; then
---- replace
if true; then
==== install.sh
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
---- replace
if true; then
==== install.sh
  *":${BINDIR}:"*) ;;
---- replace
  *":${BINDIR}:"*) echo "Note: on the PATH" ;;
==== install.sh
  *) echo "Note: ${BINDIR}
---- replace
  *) echo "${BINDIR}
==== install.sh
echo "Installed ${BINDIR}/notebook"
---- replace
echo "Installed notebook"
==== install.sh
main "$@"
---- replace
main
==== install.sh
cargo build --release --locked
---- replace
cargo build --release
==== install.sh
cargo build --release --locked
---- replace
cargo build --locked
==== install.sh
install -m 755 "${binary}"
---- replace
install -m 644 "${binary}"
==== install.sh
if [ "${system}" != "Linux x86_64" ]; then
---- replace
if false; then
==== install.sh
for tool in curl tar gzip sha256sum; do
---- replace
for tool in curl; do
==== install.sh
for tool in curl tar gzip sha256sum; do
---- replace
for tool in tar gzip sha256sum; do
==== install.sh
trap 'rm -rf "${tmp}"' EXIT
---- replace

==== install.sh
curl -fsSL --proto '=https'
---- replace
curl -fsSL
==== install.sh
curl -fsSL --proto '=https'
---- replace
curl -sSL --proto '=https'
==== install.sh
fail "could not download ${file}"
---- replace
true
==== install.sh
|| fail "the download is damaged; try again"
---- replace
|| true
==== install.sh
      download
---- replace
      cd "$(dirname "$0")"
==== install.sh
grep 'not found'
---- replace
grep 'found'
==== install.sh
grep 'not found'
---- replace
grep '=>'
==== install.sh
if [ -n "${lacking}" ]; then
---- replace
if true; then
==== install.sh
      echo "${lacking}"
---- replace
      true
==== install.sh
if command -v ldd >/dev/null 2>&1; then
---- replace
if true; then
==== install.sh
*) fail "unknown option: $1. The only one is --build" ;;
---- replace
*) download; binary=notebook ;;
==== install.sh
  echo "install: $*" >&2
  exit 1
---- replace
  echo "install: $*" >&2
==== scripts/package.sh
install -m 755 target/release/notebook
---- replace
install -m 644 target/release/notebook
==== scripts/package.sh
rm -rf "${out}"
---- replace

==== scripts/package.sh
install -m 644 linux/notebook.desktop "${out}/notebook/linux/"
---- replace

==== scripts/package.sh
 --owner=0 --group=0
---- replace

==== scripts/package.sh
rm -r "${out}/notebook"
---- replace

==== scripts/package.sh
install -m 755 install.sh uninstall.sh
---- replace
install -m 755 install.sh
==== scripts/package.sh
src/presentation/page/vendor/codemirror-LICENSE.txt
---- replace

==== scripts/package.sh
echo "Wrote ${out}"
---- replace

==== scripts/package.sh
cd "$(dirname "${BASH_SOURCE[0]}")/.."
---- replace

==== uninstall.sh
PREFIX="${PREFIX:-${HOME}/.local}"
---- replace
PREFIX="${PREFIX:-${HOME}/local}"
==== uninstall.sh
  "${BINDIR}/notebook" \
---- replace
  \
==== uninstall.sh
  "${APPDIR}/notebook.desktop" \
---- replace
  \
==== uninstall.sh
  "${ICONDIR}/256x256/apps/notebook.png" \
---- replace
  \
==== uninstall.sh
  "${ICONDIR}/scalable/apps/notebook.svg"
---- replace
  "${ICONDIR}/scalable/apps"
==== uninstall.sh
rm -f \
---- replace
rm \
==== uninstall.sh
  update-desktop-database "${APPDIR}" || true
---- replace
  true
==== uninstall.sh
  update-desktop-database "${APPDIR}" || true
---- replace
  update-desktop-database "${APPDIR}"
==== uninstall.sh
  gtk-update-icon-cache -q -t -f "${ICONDIR}" || true
---- replace
  true
==== uninstall.sh
  gtk-update-icon-cache -q -t -f "${ICONDIR}" || true
---- replace
  gtk-update-icon-cache -q -t -f "${ICONDIR}"
==== uninstall.sh
echo "Removed Notebook from ${PREFIX}"
---- replace
echo "Removed Notebook"
==== uninstall.sh
echo "Your notes and settings are kept."
---- replace

MUTANTS

scripts=()
finds=()
replaces=()
section=
while IFS= read -r line; do
  case ${line} in
    '==== '*)
      scripts+=("${line#==== }")
      finds+=("")
      replaces+=("")
      section='find'
      ;;
    '---- replace')
      section='replace'
      ;;
    *)
      last=$((${#scripts[@]} - 1))
      if [[ ${section} == find ]]; then
        finds[last]+=${finds[last]:+$'\n'}${line}
      else
        replaces[last]+=${replaces[last]:+$'\n'}${line}
      fi
      ;;
  esac
done <<<"${spec}"

killed=0
survived=0
stale=0
for index in "${!scripts[@]}"; do
  script=${scripts[index]}
  find=${finds[index]}
  replace=${replaces[index]}
  original=$(<"${root}/${script}")
  rest=${original#*"${find}"}
  if [[ ${rest} == "${original}" || ${rest} == *"${find}"* ]]; then
    echo "stale: ${script}: the text to find does not occur exactly once:"
    printf '  %s\n' "${find}"
    stale=$((stale + 1))
    continue
  fi
  mutated=${tmp}/${script##*/}
  printf '%s\n' "${original/"${find}"/"${replace}"}" >"${mutated}"
  case ${script} in
    install.sh) under=(INSTALL="${mutated}") ;;
    scripts/package.sh) under=(PACKAGE="${mutated}") ;;
    *) under=(UNINSTALL="${mutated}") ;;
  esac
  if env "${under[@]}" "${suite}" -q >/dev/null 2>&1; then
    echo "survived: ${script}: ${find} -> ${replace}"
    survived=$((survived + 1))
  else
    killed=$((killed + 1))
  fi
done

echo "install mutants: ${killed} killed, ${survived} survived, ${stale} stale"
[[ ${survived} -eq 0 && ${stale} -eq 0 ]]
