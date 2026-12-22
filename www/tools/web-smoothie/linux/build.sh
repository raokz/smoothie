#!/bin/sh
# The demo's Linux machine: an Alpine aarch64 tree with the real smoothie-core, as an erofs image cut
# in pieces under $OUT/img with the kernel that boots it (KERNEL, default kernel/build.sh's), and
# the unkernel runtime under $OUT/unkernel
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../.." && pwd)
WORK=${WORK:-${XDG_CACHE_HOME:-$HOME/.cache}/smoothie/web-linux}
OUT=${OUT:-$repo/www/packages/web/public/try}
WALLPAPERS=${WALLPAPERS:-/usr/share/smoothie/wallpapers}
CORE_TARGET=${CORE_TARGET:-$WORK/target}

alpine_release=v3.24
arch=aarch64
rust_target=aarch64-unknown-linux-musl
minirootfs=alpine-minirootfs-3.24.4-aarch64.tar.gz
minirootfs_sha256=4b14c18f7e90a063b61462ea1462a5732c154bf6adad594974fe6487cd98a8de
image_uuid=6d617273-7765-6200-0000-000000000001

for tool in bun cargo curl fakeroot git mkfs.erofs node python3 sha256sum; do
  command -v "$tool" >/dev/null || { echo "build.sh: needs $tool" >&2; exit 1; }
done
[ -d "$WALLPAPERS" ] || { echo "build.sh: no wallpapers in $WALLPAPERS (WALLPAPERS)" >&2; exit 1; }
mkdir -p "$WORK" "$OUT"

(cd "$here" && bun install --frozen-lockfile >/dev/null)
KERNEL=${KERNEL:-$("$here/kernel/build.sh" "$WORK")}

if [ ! -f "$WORK/$minirootfs" ]; then
  curl -sfL -o "$WORK/$minirootfs.part" "https://dl-cdn.alpinelinux.org/alpine/$alpine_release/releases/$arch/$minirootfs"
  mv "$WORK/$minirootfs.part" "$WORK/$minirootfs"
fi
echo "$minirootfs_sha256  $WORK/$minirootfs" | sha256sum -c --quiet

alpine() { python3 -I "$here/alpine.py" --release "$alpine_release" --arch "$arch" "$@"; }
alpine "$here/packages.txt" "$WORK/apk" >"$WORK/guest-packages"

sysroot=$WORK/sysroot
rm -rf "$sysroot"
mkdir -p "$sysroot"
alpine --no-dependencies "$here/sysroot.txt" "$WORK/sysroot-apk" | while read -r apk; do
  tar -xzf "$apk" -C "$sysroot" --exclude=.PKGINFO --exclude='.SIGN*' 2>/dev/null
done
find "$sysroot/usr/lib" -name '*.so*' -delete

(
  cd "$repo/src/smoothie-shell/core"
  CARGO_TARGET_DIR=$CORE_TARGET \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
    SQLITE3_LIB_DIR=$sysroot/usr/lib SQLITE3_STATIC=1 \
    PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR=$sysroot/usr/lib/pkgconfig PKG_CONFIG_SYSROOT_DIR=$sysroot \
    RUSTFLAGS="-L $sysroot/usr/lib -C link-self-contained=yes" \
    cargo build --release -p smoothie-core --target "$rust_target"
)

stage=$WORK/stage
rm -rf "$stage"
DESTDIR=$stage PREFIX=/opt/smoothie "$repo/tools/install" desktop
install -Dm755 "$CORE_TARGET/$rust_target/release/smoothie-core" "$stage/opt/smoothie/bin/smoothie-core"
install -Dm644 "$repo/src/smoothie-shell/ui/qml/settings/index.json" "$stage/opt/smoothie/share/smoothie/settings-index.json"
install -Dm644 "$repo/src/smoothie-shell/ui/feels.json" "$stage/opt/smoothie/share/smoothie/feels.json"
sha256sum "$KERNEL" | cut -d' ' -f1 >"$stage/opt/smoothie/share/smoothie/web-kernel"

image() { # image BOOT_FILES: the image, its files laid out with BOOT_FILES first
  fakeroot "$here/rootfs.sh" "$WORK/root" "$WORK/$minirootfs" "$WORK/guest-packages" "$stage" \
    "$WALLPAPERS" "$1" "$WORK/smoothieweb.tar"
  rm -f "$WORK/smoothieweb.erofs"
  mkfs.erofs --quiet --tar=f --sort=none -zzstd,15 -C65536 -Lkwroot -T0 -U "$image_uuid" \
    "$WORK/smoothieweb.erofs" "$WORK/smoothieweb.tar"
}
record() { node --experimental-wasm-jspi "$here/record.mjs" "$WORK/smoothieweb.erofs" "$WORK/boot-files" "$WORK/boot-ranges" "$KERNEL"; }

: >"$WORK/boot-files"
image "$WORK/boot-files"
record
image "$WORK/boot-files"
record

version=$(node "$here/pack.mjs" "$WORK/smoothieweb.erofs" "$WORK/boot-ranges" "$OUT" | cut -d' ' -f1)
for folder in "$OUT"/img/*/; do
  [ "$(basename "$folder")" = "$version" ] || rm -rf "$folder"
done

cp "$KERNEL" "$OUT/img/$version/unkernel.wasm"
runtime=$here/node_modules/unkernel/dist
rm -rf "$OUT/unkernel"
mkdir -p "$OUT/unkernel/_chunks"
cp "$runtime/web.mjs" "$OUT/unkernel/"
cp "$runtime"/_chunks/*.mjs "$OUT/unkernel/_chunks/"
echo "image $version: $(du -sh "$OUT/img/$version" | cut -f1)"
