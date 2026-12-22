#!/bin/sh
set -e
W=$(cd "$(dirname "$0")" && pwd)
UI=$(cd "$W/../../../src/smoothie-shell/ui" && pwd)
TC=${TC:-${XDG_CACHE_HOME:-$HOME/.cache}/smoothie/wasm-tc}
BUILD=${BUILD:-${XDG_CACHE_HOME:-$HOME/.cache}/smoothie/web-build}
. "$TC/emsdk/emsdk_env.sh" >/dev/null 2>&1
QT=$TC/Qt/6.12.1
mkdir -p "$BUILD"
python3 "$W/reach.py" "$UI" "$UI/qml/settings/index.json" "$W/page/demo-core.js" >"$BUILD/left-out.txt"
sh "$QT/wasm_singlethread/bin/qt-cmake" -S "$UI" -B "$BUILD" -G Ninja \
    -DQT_HOST_PATH="$QT/gcc_64" -DCMAKE_BUILD_TYPE=Release \
    -DSMOOTHIE_UI_BROWSER_ASSETS="$W" -DSMOOTHIE_UI_BROWSER_LEFT_OUT="$BUILD/left-out.txt" \
    >"$BUILD/configure.log" 2>&1 || { tail -40 "$BUILD/configure.log"; exit 1; }
status=0
cmake --build "$BUILD" -j"${JOBS:-6}" -- -k 0 >"$BUILD/build.log" 2>&1 || status=$?
grep -E 'error:|FAILED' "$BUILD/build.log" | head -60
tail -2 "$BUILD/build.log"
exit $status
