#!/usr/bin/env bash
# Regenera todo el kit. Necesita python3, node, ffmpeg y playwright.
set -e; cd "$(dirname "$0")"; export NODE_PATH="${NODE_PATH:-$(npm root -g)}"
[ -d node_modules/paper ] || npm i --omit=optional
python3 kit.py; python3 anim.py; python3 pagina.py; python3 guia.py
node exportar.js & A=$!; node guia.js & B=$!; node anim.js & C=$!
wait $A; wait $B; wait $C
python3 sonido.py   # va después de los videos
