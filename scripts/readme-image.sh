#!/usr/bin/env bash
#
# Draws docs/notebook.png, the picture at the top of the README, from
# docs/window.png, a screenshot of Notebook's window taken at twice its size,
# and the icon. Run it again whenever either changes. Adapted from csview.
#
# Usage: scripts/readme-image.sh
set -euo pipefail

root=$(git rev-parse --show-toplevel)
chrome=$(command -v google-chrome || command -v chromium || true)
if [[ -z ${chrome} ]]; then
  echo "readme-image: needs google-chrome or chromium" >&2
  exit 1
fi

work=${root}/target/readme-image
mkdir -p "${work}"
cat >"${work}/index.html" <<HTML
<!doctype html>
<html lang="en-US">
  <head>
    <meta charset="utf-8" />
    <base href="file://${root}/" />
    <style>
      @font-face {
        font-family: Inter;
        font-weight: 100 900;
        src: url("src/presentation/page/fonts/inter-latin.woff2");
      }
      body {
        display: flex;
        flex-direction: column;
        align-items: center;
        gap: 26px;
        width: 1200px;
        height: 630px;
        margin: 0;
        padding-top: 46px;
        box-sizing: border-box;
        overflow: hidden;
        color: #dad7cf;
        font-family: Inter;
        background:
          radial-gradient(600px 360px at 22% 18%, rgb(159 203 255 / 30%), transparent),
          radial-gradient(600px 360px at 82% 8%, rgb(31 111 235 / 24%), transparent),
          #171a1d;
      }
      header { display: flex; align-items: center; gap: 18px; }
      header img { width: 54px; height: 54px; }
      header b { font-size: 44px; letter-spacing: -0.03em; }
      header span { margin-left: 10px; color: #a9a8a3; font-size: 24px; }
      .window {
        width: 1060px;
        border-radius: 14px;
        box-shadow: 0 0 0 1px #34393e, 0 30px 60px rgb(0 0 0 / 50%);
        transform: perspective(1400px) rotateX(9deg);
        transform-origin: top center;
      }
    </style>
  </head>
  <body>
    <header>
      <img src="assets/notebook.svg" alt="" />
      <b>Notebook</b>
      <span>Notes in Markdown, always formatted</span>
    </header>
    <img class="window" src="docs/window.png" alt="" />
  </body>
</html>
HTML
"${chrome}" --headless=new --disable-gpu --hide-scrollbars --no-first-run \
  --user-data-dir="${work}/profile" --allow-file-access-from-files \
  --window-size=1200,630 --force-device-scale-factor=2 \
  --screenshot="${root}/docs/notebook.png" "file://${work}/index.html" 2>/dev/null
echo "readme-image: wrote docs/notebook.png"
