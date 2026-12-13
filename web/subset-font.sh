#!/usr/bin/env bash
# Cut DejaVu Sans Mono (the regular face, 340 KB) down to what tudoku's
# screen draws, as web/fonts/DejaVuSansMono-subset.woff2: the page's
# TudokuMono. Needs fonttools and brotli (`pip install fonttools brotli`,
# in a venv) and DejaVuSansMono.ttf from the DejaVu 2.37 release,
#   https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2
# Run it as `web/subset-font.sh path/to/DejaVuSansMono.ttf`. Rerun it when
# the screen starts drawing a character outside UNICODES, after adding the
# character there. ０-９, ⏱ and 🎓 are left out on purpose: the browser
# draws them from a system font, and the page's CSS keeps them on the grid.
set -euo pipefail
src=$(realpath "${1:?usage: web/subset-font.sh path/to/DejaVuSansMono.ttf}")
cd "$(dirname "$0")/fonts"

# Printable ASCII; · — • …; the arrows ← ↑ → ↓ ↻; the box drawing (light,
# heavy, mixed, dashed and rounded); █ ▶ ◈ ★ ✎ ✓ ✖.
UNICODES="U+0020-007E,U+00B7,U+2014,U+2022,U+2026,U+2190-2193,U+21BB,\
U+2500-2503,U+250C,U+250F,U+2510,U+2513,U+2514,U+2517,U+2518,U+251B,\
U+2520,U+2523,U+2528,U+252B,U+252F,U+2533,U+2537,U+253B,U+253C,U+253F,\
U+2542,U+254B,U+254D,U+254F,U+256D-2570,U+2588,U+25B6,U+25C8,U+2605,\
U+270E,U+2713,U+2716"

# The page draws one character per cell: no shaping, hinting or glyph names.
# A character missing from the font stops the script.
pyftsubset "$src" --output-file=DejaVuSansMono-subset.woff2 --flavor=woff2 \
  --unicodes="$UNICODES" --no-ignore-missing-unicodes \
  --layout-features='' --drop-tables+=GSUB,GPOS,GDEF,FFTM \
  --no-hinting --no-glyph-names
echo "wrote web/fonts/DejaVuSansMono-subset.woff2" \
  "($(wc -c < DejaVuSansMono-subset.woff2 | tr -d ' ') bytes)"
