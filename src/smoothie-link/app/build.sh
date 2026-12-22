#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
source=${SMOOTHIE_LINK_APP:-$HOME/dev/smoothie/smoothie-link}
sdk=${SMOOTHIE_LINK_SDK:-$HOME/Android/Sdk}
out=$source/build/outputs/apk/release

[ -x "$source/gradlew" ] || { echo "no app source at $source (set SMOOTHIE_LINK_APP)" >&2; exit 1; }
(cd "$source" && env -u ANDROID_SDK_ROOT ANDROID_HOME="$sdk" ./gradlew --quiet assembleRelease)

read -r file code name < <(python3 -I -c '
import json, sys
element = json.load(open(sys.argv[1]))["elements"][0]
print(element["outputFile"], element["versionCode"], element["versionName"])
' "$out/output-metadata.json")
sha=$(sha256sum "$out/$file" | cut -d' ' -f1)

install -m644 "$out/$file" "$here/smoothie-link.apk.new"
mv -f "$here/smoothie-link.apk.new" "$here/smoothie-link.apk"
printf 'versionCode=%s\nversionName=%s\nsha256=%s\n' "$code" "$name" "$sha" >"$here/smoothie-link.apk.version.new"
mv -f "$here/smoothie-link.apk.version.new" "$here/smoothie-link.apk.version"
echo "smoothie-link $name ($code), $(du -h "$here/smoothie-link.apk" | cut -f1): $here/smoothie-link.apk"
