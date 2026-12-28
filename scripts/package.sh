#!/usr/bin/env bash
#
# Puts in target/package what a release has for download (NFR-09), from the
# binary in target/release: the package that install.sh fetches, with its
# checksum, and the two scripts. The release's workflow runs it.
#
# Usage: scripts/package.sh

set -euo pipefail
export LC_ALL=C.UTF-8

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# As install.sh has it.
name=notebook-x86_64-linux.tar.gz
out=target/package

rm -rf "${out}"
mkdir -p "${out}/notebook/linux" "${out}/notebook/assets"
install -m 755 target/release/notebook "${out}/notebook/notebook"
install -m 644 linux/notebook.desktop "${out}/notebook/linux/"
install -m 644 assets/notebook.png assets/notebook.svg "${out}/notebook/assets/"
# The binary has the fonts and the editor's library in it, whose licenses go along.
install -m 644 LICENSE src/presentation/page/fonts/*-OFL.txt \
  src/presentation/page/vendor/codemirror-LICENSE.txt "${out}/notebook/"
tar -czf "${out}/${name}" --owner=0 --group=0 -C "${out}" notebook
rm -r "${out}/notebook"
(cd "${out}" && sha256sum "${name}" >"${name}.sha256")
install -m 755 install.sh uninstall.sh "${out}/"
echo "Wrote ${out}"
