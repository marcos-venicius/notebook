#!/usr/bin/env bash
#
# Draws assets/notebook.png, the 256 by 256 picture of the desktop's icon, from
# assets/notebook.svg (NFR-04). Run it again whenever the SVG changes; both are
# kept in the repository, so installing needs neither this script nor a
# browser. Adapted from csview.
#
# Usage: scripts/icon.sh
set -euo pipefail

root=$(git rev-parse --show-toplevel)
chrome=$(command -v google-chrome || command -v chromium || true)
if [[ -z ${chrome} ]]; then
  echo "icon: needs google-chrome or chromium" >&2
  exit 1
fi

work=${root}/target/icon
mkdir -p "${work}"
cat >"${work}/index.html" <<HTML
<!doctype html>
<html>
  <body style="margin: 0; background: transparent">
    <img src="file://${root}/assets/notebook.svg" style="display: block" />
  </body>
</html>
HTML
# On a transparent background: the icon's rounded corners stay see-through.
"${chrome}" --headless --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --default-background-color=00000000 --window-size=256,256 \
  --screenshot="${root}/assets/notebook.png" "file://${work}/index.html" 2>/dev/null
echo "icon: wrote assets/notebook.png"
