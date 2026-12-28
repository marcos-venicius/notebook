#!/usr/bin/env bash
#
# Tests for install.sh, uninstall.sh and scripts/package.sh (NFR-04, NFR-09).
#
# Each case copies what the scripts read into a scratch repository, with a
# stand-in binary, and runs them there against a scratch PREFIX. cargo, curl and
# the desktop's cache tools are stubs on the PATH that note they ran, so nothing
# is built or downloaded and nothing outside the scratch folder changes.
# INSTALL, UNINSTALL and PACKAGE override the scripts under test, which is how
# install.mutate.sh runs this suite against mutated copies.
#
# Usage: scripts/tests/install.test.sh [-q]

set -euo pipefail
export LC_ALL=C.UTF-8

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "${here}/../.." && pwd)
install_script=${INSTALL:-${root}/install.sh}
uninstall_script=${UNINSTALL:-${root}/uninstall.sh}
package_script=${PACKAGE:-${root}/scripts/package.sh}
quiet=${1:-}
tmp=$(mktemp -d)
trap 'rm -rf "${tmp}"' EXIT

passed=0
failed=0

check() {
  local name=$1
  shift
  if "$@" >/dev/null 2>&1; then
    passed=$((passed + 1))
    if [[ ${quiet} != -q ]]; then
      echo "ok - ${name}"
    fi
  else
    failed=$((failed + 1))
    if [[ ${quiet} != -q ]]; then
      echo "not ok - ${name}"
    fi
  fi
}

# A scratch repository at $1 with the scripts under test, the files they
# install and a binary that stands in for the built one.
repository() {
  local repo=$1
  local page=src/presentation/page
  mkdir -p "${repo}/target/release" "${repo}/linux" "${repo}/assets" "${repo}/scripts" \
    "${repo}/${page}/fonts" "${repo}/${page}/vendor"
  cp "${install_script}" "${repo}/install.sh"
  cp "${uninstall_script}" "${repo}/uninstall.sh"
  cp "${package_script}" "${repo}/scripts/package.sh"
  cp "${root}/LICENSE" "${repo}/"
  cp "${root}/${page}/fonts/"*-OFL.txt "${repo}/${page}/fonts/"
  cp "${root}/${page}/vendor/codemirror-LICENSE.txt" "${repo}/${page}/vendor/"
  cp "${root}/linux/notebook.desktop" "${repo}/linux/"
  cp "${root}/assets/notebook.png" "${root}/assets/notebook.svg" "${repo}/assets/"
  printf '#!/bin/sh\necho notebook\n' >"${repo}/target/release/notebook"
  chmod 600 "${repo}/target/release/notebook"
}

# Stubs at $1 for cargo, the cache tools, uname, ldd and curl, noting their
# arguments in $1/calls. curl takes the file its address ends in from
# $1/release, and fails when it is not there, as it does for a 404.
stubs() {
  local bin=$1 tool
  mkdir -p "${bin}"
  for tool in cargo update-desktop-database gtk-update-icon-cache; do
    printf '#!/bin/sh\necho "%s $*" >>"%s/calls"\n' "${tool}" "${bin}" >"${bin}/${tool}"
  done
  printf '#!/bin/sh\necho "Linux x86_64"\n' >"${bin}/uname"
  printf '#!/bin/sh\necho "libfound.so.0 => /lib/libfound.so.0"\n' >"${bin}/ldd"
  cat >"${bin}/curl" <<STUB
#!/bin/sh
echo "curl \$*" >>"${bin}/calls"
while [ "\$#" -gt 1 ]; do
  if [ "\$1" = -o ]; then out=\$2; fi
  shift
done
cat "${bin}/release/\${1##*/}" >"\${out}"
STUB
  chmod 755 "${bin}"/*
}

# has_mode <file> <mode>: whether <file>'s permissions are <mode>.
has_mode() {
  local actual
  actual=$(stat -c %a "$1")
  [[ ${actual} == "$2" ]]
}

# one_exec <entry>: whether the desktop entry has a single Exec line.
one_exec() {
  local count
  count=$(grep -c '^Exec=' "$1")
  [[ ${count} == 1 ]]
}

# same_but_exec <entry> <other>: whether the two entries differ in their Exec
# lines alone.
same_but_exec() {
  grep -v '^Exec=' "$1" >"${tmp}/a" || true
  grep -v '^Exec=' "$2" >"${tmp}/b" || true
  cmp -s "${tmp}/a" "${tmp}/b"
}

# lacks <pattern> <text>: whether <text> does not hold <pattern>.
lacks() {
  ! grep -q "$1" <<<"$2"
}

# fails <command...>: whether the command fails.
fails() {
  ! "$@"
}

# shell: sh, by its path, for a PATH that does not hold it.
shell=$(command -v sh)

# --- Building, from another folder, into PREFIX ----------------------------

repo=${tmp}/repo
bin=${tmp}/stubs
prefix=${tmp}/prefix
repository "${repo}"
stubs "${bin}"
out=$(cd "${tmp}" && PATH="${bin}:/usr/bin:/bin" PREFIX="${prefix}" sh "${repo}/install.sh" --build)
apps=${prefix}/share/applications
icons=${prefix}/share/icons/hicolor
entry=${apps}/notebook.desktop

check "builds in release mode" grep -qx 'cargo build --release --locked' "${bin}/calls"
check "builds before installing: the binary is the one built" \
  cmp -s "${repo}/target/release/notebook" "${prefix}/bin/notebook"
check "the binary can be run" has_mode "${prefix}/bin/notebook" 755
check "the PNG icon is installed" cmp -s "${repo}/assets/notebook.png" "${icons}/256x256/apps/notebook.png"
check "the SVG icon is installed" cmp -s "${repo}/assets/notebook.svg" "${icons}/scalable/apps/notebook.svg"
check "the PNG icon is readable" has_mode "${icons}/256x256/apps/notebook.png" 644
check "the SVG icon is readable" has_mode "${icons}/scalable/apps/notebook.svg" 644
check "the desktop entry is readable" has_mode "${entry}" 644
check "the entry runs the binary by its absolute path" \
  grep -qx "Exec=${prefix}/bin/notebook" "${entry}"
check "the entry has one Exec line" one_exec "${entry}"
check "the rest of the entry is kept" same_but_exec "${repo}/linux/notebook.desktop" "${entry}"
check "the entry names the icon installed" grep -qx 'Icon=notebook' "${entry}"
if command -v desktop-file-validate >/dev/null 2>&1; then
  check "the entry installed is valid" desktop-file-validate "${entry}"
fi
calls=$(<"${bin}/calls")
check "building downloads nothing" lacks "^curl" "${calls}"
check "the desktop database is refreshed" grep -qx "update-desktop-database ${apps}" "${bin}/calls"
check "the icon cache is refreshed" grep -qx "gtk-update-icon-cache -q -t -f ${icons}" "${bin}/calls"
check "it says where the binary went" grep -qx "Installed ${prefix}/bin/notebook" <<<"${out}"
check "it says when the binary is not on the PATH" grep -q "Note: ${prefix}/bin is not on your PATH" <<<"${out}"

# --- Already on the PATH, and the default PREFIX ---------------------------

home=${tmp}/home
mkdir -p "${home}/.local/bin"
out=$(HOME="${home}" PATH="${home}/.local/bin:${bin}:/usr/bin:/bin" sh "${repo}/install.sh" --build)
check "PREFIX defaults to ~/.local" test -x "${home}/.local/bin/notebook"
check "the default entry names the binary in ~/.local" \
  grep -qx "Exec=${home}/.local/bin/notebook" "${home}/.local/share/applications/notebook.desktop"
check "no note when the binary is on the PATH" lacks "Note:" "${out}"

# --- Without the cache tools -----------------------------------------------

bare=${tmp}/bare
mkdir -p "${bare}"
cp "${bin}/cargo" "${bare}/cargo"
for tool in sed install chmod mkdir dirname cat rm grep; do
  found=$(command -v "${tool}")
  ln -s "${found}" "${bare}/${tool}"
done
check "installs without the cache tools" \
  env PATH="${bare}" PREFIX="${tmp}/bare-prefix" "${shell}" "${repo}/install.sh" --build
check "and the entry is still there" test -f "${tmp}/bare-prefix/share/applications/notebook.desktop"
errors=$(env PATH="${bare}" PREFIX="${tmp}/bare-prefix" "${shell}" "${repo}/install.sh" --build 2>&1 >/dev/null)
check "and says nothing of the tools missing" test -z "${errors}"
errors=$(env PATH="${bare}" PREFIX="${tmp}/bare-prefix" "${shell}" "${repo}/uninstall.sh" 2>&1 >/dev/null)
said=$(env PATH="${bare}" PREFIX="${tmp}/bare-prefix" "${shell}" "${repo}/install.sh" --build)
check "nor of libraries, with no way to look for them" lacks "lacks" "${said}"
check "nor does the uninstall" test -z "${errors}"

# --- A cache tool that fails -----------------------------------------------

failing=${tmp}/failing
stubs "${failing}"
for tool in update-desktop-database gtk-update-icon-cache; do
  printf '#!/bin/sh\nexit 1\n' >"${failing}/${tool}"
done
check "a cache tool failing does not fail the install" \
  env PATH="${failing}:/usr/bin:/bin" PREFIX="${tmp}/failing-prefix" sh "${repo}/install.sh" --build
check "nor the uninstall" \
  env PATH="${failing}:/usr/bin:/bin" PREFIX="${tmp}/failing-prefix" sh "${repo}/uninstall.sh"

# --- A build that fails ----------------------------------------------------

broken=${tmp}/broken
stubs "${broken}"
printf '#!/bin/sh\nexit 101\n' >"${broken}/cargo"
check "a build that fails stops the install" \
  fails env PATH="${broken}:/usr/bin:/bin" PREFIX="${tmp}/broken-prefix" sh "${repo}/install.sh" --build
check "and installs nothing" test ! -e "${tmp}/broken-prefix"

# --- The package of a release ------------------------------------------------

package=notebook-x86_64-linux.tar.gz
(cd "${tmp}" && bash "${repo}/scripts/package.sh") >"${tmp}/packaged"
out=${repo}/target/package
check "it says where the package is" grep -qx "Wrote target/package" "${tmp}/packaged"
actual=$(cd "${out}" && echo *)
check "a release has the package, its checksum and the scripts" \
  test "${actual}" = "install.sh ${package} ${package}.sha256 uninstall.sh"
check "the scripts are those of the repository" \
  cmp -s "${out}/install.sh" "${repo}/install.sh"
check "both of them" cmp -s "${out}/uninstall.sh" "${repo}/uninstall.sh"
tar -tzf "${out}/${package}" | grep -v '/$' | sort >"${tmp}/a"
sort >"${tmp}/b" <<'LIST'
notebook/Inter-OFL.txt
notebook/JetBrainsMono-OFL.txt
notebook/LICENSE
notebook/Literata-OFL.txt
notebook/assets/notebook.png
notebook/assets/notebook.svg
notebook/codemirror-LICENSE.txt
notebook/linux/notebook.desktop
notebook/notebook
LIST
check "the package has what is installed, and the licenses" cmp -s "${tmp}/a" "${tmp}/b"
owners=$(tar --numeric-owner -tvzf "${out}/${package}" | awk '{print $2}' | sort -u)
check "its files are of no one in particular" test "${owners}" = 0/0
echo old >"${out}/old"
mode=$(tar -tvzf "${out}/${package}" notebook/notebook | cut -c1-10)
check "its binary can be run" test "${mode}" = "-rwxr-xr-x"
check "packaging again starts over" bash "${repo}/scripts/package.sh"
check "with nothing of the last time" test ! -e "${out}/old"

# --- Installing the latest release, through a pipe ---------------------------

net=${tmp}/net
stubs "${net}"
cp -r "${out}" "${net}/release"
address=https://github.com/marcos-venicius/notebook/releases/latest/download
piped=${tmp}/piped
mkdir -p "${tmp}/temporary"
# through_pipe <stubs> <prefix>: runs install.sh as `curl | sh` does.
through_pipe() {
  (cd "${tmp}" && TMPDIR="${tmp}/temporary" PATH="$1:/usr/bin:/bin" PREFIX="$2" sh <"${repo}/install.sh")
}
said=$(through_pipe "${net}" "${piped}")
check "it downloads the package" grep -q "^curl .*${address}/${package}\$" "${net}/calls"
check "and its checksum" grep -q "^curl .*${address}/${package}.sha256\$" "${net}/calls"
check "only over HTTPS, stopping at an error" grep -q "^curl -fsSL --proto =https " "${net}/calls"
calls=$(<"${net}/calls")
check "nothing is built" lacks "^cargo" "${calls}"
check "the binary is that of the release" \
  cmp -s "${repo}/target/release/notebook" "${piped}/bin/notebook"
check "and can be run" has_mode "${piped}/bin/notebook" 755
check "the entry runs it" \
  grep -qx "Exec=${piped}/bin/notebook" "${piped}/share/applications/notebook.desktop"
check "with its icons" cmp -s "${repo}/assets/notebook.svg" \
  "${piped}/share/icons/hicolor/scalable/apps/notebook.svg"
check "what was downloaded is removed" rmdir "${tmp}/temporary"
mkdir -p "${tmp}/temporary"
check "nothing is said of libraries when all are there" lacks "lacks" "${said}"

# refused <stubs> <words>: whether installing with those stubs fails saying
# <words>, with nothing installed and nothing left behind.
refused() {
  local said status=0
  rm -rf "${tmp}/refused"
  # shellcheck disable=SC2310 # its failing is what is looked at
  said=$(through_pipe "$1" "${tmp}/refused" 2>&1) || status=$?
  [[ ${status} == 1 && ${said} == *"install: $2"* && ! -e ${tmp}/refused ]] &&
    rmdir "${tmp}/temporary" && mkdir "${tmp}/temporary"
}

for file in "${package}" "${package}.sha256"; do
  mv "${net}/release/${file}" "${tmp}/away"
  check "a download that fails installs nothing: ${file}" refused "${net}" "could not download ${file}"
  mv "${tmp}/away" "${net}/release/${file}"
done
cp "${net}/release/${package}" "${tmp}/away"
echo more >>"${net}/release/${package}"
check "nor does one that is damaged" refused "${net}" "the download is damaged"
mv "${tmp}/away" "${net}/release/${package}"

printf '#!/bin/sh\necho "Linux aarch64"\n' >"${net}/uname"
check "another processor is told to build" refused "${net}" "there is no binary for Linux aarch64."
printf '#!/bin/sh\necho "Linux x86_64"\n' >"${net}/uname"

for lacking in curl tar gzip sha256sum; do
  few=${tmp}/few-${lacking}
  mkdir -p "${few}"
  cp "${net}/uname" "${few}/uname"
  for tool in curl tar gzip sha256sum; do
    if [[ ${tool} != "${lacking}" ]]; then
      ln -s "${shell}" "${few}/${tool}"
    fi
  done
  said=$(PATH="${few}" PREFIX="${tmp}/few" "${shell}" "${repo}/install.sh" 2>&1) || true
  check "it says when there is no ${lacking}" test "${said}" = "install: needs ${lacking}"
done

printf '#!/bin/sh\necho "libwebkit2gtk-4.1.so.0 => not found"\necho "libc.so.6 => /lib/libc.so.6"\n' >"${net}/ldd"
said=$(through_pipe "${net}" "${piped}")
check "it says which library the system lacks" grep -q "libwebkit2gtk-4.1.so.0 => not found" <<<"${said}"
check "and only that" lacks "libc.so.6" "${said}"
check "and what to install" grep -q "libwebkit2gtk-4.1-0 on Ubuntu" <<<"${said}"

# Cut short anywhere, the script does nothing.
size=$(wc -c <"${repo}/install.sh")
head -c "$((size - 12))" "${repo}/install.sh" >"${tmp}/cut.sh"
: >"${net}/calls"
(cd "${tmp}" && PATH="${net}:/usr/bin:/bin" PREFIX="${tmp}/cut" sh <"${tmp}/cut.sh") >/dev/null 2>&1 || true
check "a script cut short does nothing" test ! -s "${net}/calls" -a ! -e "${tmp}/cut"

status=0
said=$(PATH="${net}:/usr/bin:/bin" PREFIX="${tmp}/odd" sh "${repo}/install.sh" --biuld 2>&1) || status=$?
check "an unknown option is refused" test "${status}" = 1 -a "${said}" = "install: unknown option: --biuld. The only one is --build"
check "and installs nothing" test ! -e "${tmp}/odd"

# --- Uninstalling ----------------------------------------------------------

touch "${prefix}/bin/other" "${apps}/other.desktop"
: >"${bin}/calls"
out=$(cd "${tmp}" && PATH="${bin}:/usr/bin:/bin" PREFIX="${prefix}" sh "${repo}/uninstall.sh")
check "the binary is removed" test ! -e "${prefix}/bin/notebook"
check "the desktop entry is removed" test ! -e "${entry}"
check "the PNG icon is removed" test ! -e "${icons}/256x256/apps/notebook.png"
check "the SVG icon is removed" test ! -e "${icons}/scalable/apps/notebook.svg"
check "other files stay" test -e "${prefix}/bin/other" -a -e "${apps}/other.desktop"
check "uninstalling refreshes the desktop database" grep -qx "update-desktop-database ${apps}" "${bin}/calls"
check "uninstalling refreshes the icon cache" grep -qx "gtk-update-icon-cache -q -t -f ${icons}" "${bin}/calls"
check "it says where it removed Notebook from" grep -qx "Removed Notebook from ${prefix}" <<<"${out}"
check "it says that the notes and the settings stay" grep -qx "Your notes and settings are kept." <<<"${out}"
check "uninstalling twice is fine" env PATH="${bin}:/usr/bin:/bin" PREFIX="${prefix}" sh "${repo}/uninstall.sh"
HOME="${home}" PATH="${bin}:/usr/bin:/bin" sh "${repo}/uninstall.sh" >/dev/null
check "uninstall defaults to ~/.local" test ! -e "${home}/.local/bin/notebook"

if [[ ${quiet} != -q || ${failed} -gt 0 ]]; then
  echo "install: ${passed} passed, ${failed} failed"
fi
[[ ${failed} -eq 0 ]]
