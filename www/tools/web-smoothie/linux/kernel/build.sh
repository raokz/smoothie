#!/usr/bin/env bash
# kernel/build.sh WORK: unkernel's bundle (the UP kernel, the patch to the SMP one, the base
# initramfs) built from the commit the unkernel package was cut from, with kw_smoothie.config merged
# over its configs; prints the bundle's path. The first run takes about 50 minutes (a patched
# wasm-ld from LLVM's sources); later runs rebuild only what changed.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$1
commit=8c60aa603a3e57e385b2abc7217702faf9a6cf81
zig_version=0.16.0
zig_sha256=70e49664a74374b48b51e6f3fdfbf437f6395d42509050588bd49abe52ba3d00
src=$work/unkernel-src

if [ ! -d "$src/.git" ]; then
  rm -rf "$src.tmp"
  git clone -q https://github.com/pithings/unkernel.git "$src.tmp"
  mv "$src.tmp" "$src"
fi
if [ "$(git -C "$src" rev-parse HEAD)" != "$commit" ]; then
  git -C "$src" checkout -q -- kernel/build.sh
  git -C "$src" fetch -q origin
  git -C "$src" checkout -q --detach "$commit"
fi
git -C "$src" apply --check "$here/extra-config.patch" 2>/dev/null && git -C "$src" apply "$here/extra-config.patch"

zig_dir=$src/vendor/toolchain/zig-x86_64-linux-$zig_version
if [ ! -x "$zig_dir/zig" ]; then
  tarball=$src/vendor/downloads/zig-x86_64-linux-$zig_version.tar.xz
  mkdir -p "$src/vendor/downloads" "$src/vendor/toolchain"
  [ -f "$tarball" ] || curl -sfL -o "$tarball" "https://ziglang.org/download/$zig_version/zig-x86_64-linux-$zig_version.tar.xz"
  echo "$zig_sha256  $tarball" | sha256sum -c --quiet
  tar -xJf "$tarball" -C "$src/vendor/toolchain"
fi

[ -d /usr/lib/llvm21/bin ] && PATH=/usr/lib/llvm21/bin:$PATH
export ZIG=$zig_dir/zig KW_EXTRA_CONFIG=$here/kw_smoothie.config KW_SMP=1 JOBS=${JOBS:-$(nproc)}
cd "$src"
./setup.sh --check >&2
"$ZIG" build -Dkwemu-jit=true >&2
kernel/build.sh smp >&2
kernel/build.sh kernel >&2
[ -f vendor/build/initramfs/base.cpio ] || kernel/build.sh base >&2
kernel/build.sh lower >&2
echo "$src/vendor/build/bundle/unkernel.wasm"
