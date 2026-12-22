# linux

The machine behind the demo's `?vm` mode: an Alpine aarch64 tree running the real smoothie-core,
booted in the tab by unkernel (Linux compiled to WebAssembly, `package.json` pins it). The page
side is `page/linux.js` (boot, saved machine, core link), `page/fs-sw.js` (the image) and
`page/hypr-web.js` (Hyprland's sockets, answered from the browser's `WebDesktop`).

`build.sh` writes `$OUT/img` and `$OUT/unkernel`; `package.sh` writes the rest of the page, so
run both. It needs `erofs-utils`, `fakeroot`, Node 24 (with JSPI), bun, the Rust target
`aarch64-unknown-linux-musl`, and the default wallpapers in `WALLPAPERS`
(`/usr/share/smoothie/wallpapers`, where `root/apply.sh` puts them). Downloads and builds go in
`WORK` (`~/.cache/smoothie/web-linux`).

## The kernel

unkernel's npm package ships a kernel without Wi-Fi, so `kernel/build.sh` builds its bundle from
the unkernel commit the package was cut from, into `WORK/unkernel-src`, with `kw_smoothie.config`
merged over unkernel's configs (`extra-config.patch` adds the `KW_EXTRA_CONFIG` hook to its
`kernel/build.sh`; its `check_config` fails the build when Kconfig drops an option). The first
run builds a patched wasm-ld from LLVM's sources (about 50 minutes, 5 GiB); it needs clang with
the wasm64 target (clang 23 fails on unkernel's arch headers; 21 works, and the script puts
Arch's `/usr/lib/llvm21/bin` first when it is there) and fetches Zig 0.16. `KERNEL=path` skips it.

The kernel goes in the image's own folder (`img/<version>/unkernel.wasm`, cached by `fs-sw.js`
beside the pieces) and its sha256 into the image (`/opt/smoothie/share/smoothie/web-kernel`), so a new
kernel is a new version and never meets a machine saved on the old one.

## smoothie-core for the guest

A static musl build linked by `rust-lld`. The static libraries it links (SQLite, xkbcommon, xz)
come from Alpine's `-static` packages (`sysroot.txt`) unpacked into a sysroot, with their shared
objects deleted so the linker can't pick them. musl has no `malloc_trim`, so
`util/heap.rs` compiles it for glibc only.

## The image

- erofs, zstd level 15 in 64 KiB clusters: 89 MB against 288 MB of ext4. lz4hc reads no faster
  in the tab and is 20 MB bigger. Fixed UUID and timestamps (`-T0`), so the same tree gives the
  same bytes and the same version.
- `--sort=none` lays data out in the tar's order. `rootfs.sh` writes the files a boot opens first
  (the list `record.mjs` takes from a booted machine's `/proc`), so a first visit reads one
  front run of the image, not pieces scattered over all of it. The build boots twice: once to
  learn the boot files, once more on the ordered image to record which bytes a boot reads.
- `pack.mjs` cuts it into 1 MiB pieces under `img/<version>/` (the version is the image's
  sha256, 16 hex), with `manifest.json` naming the pieces a boot reads, and `img/current.json`
  naming the live version. A piece's address never changes its bytes, so it is cached forever.
  Cloudflare serves files up to 25 MiB, so one image file would not deploy anyway.
- The page asks for `img/<version>/smoothieweb.erofs`, a file that doesn't exist: `fs-sw.js` answers
  its range reads from the pieces, kept in Cache Storage per version and dropped when the
  version changes. It fetches the manifest's boot pieces in parallel before the kernel asks.
  unkernel reads the disk from a dedicated worker, and those fetches go through the page's
  service worker too.
- After the first boot the page saves the machine (`vm.snapshot`, about 60 MB) in the origin's
  private file system, named by image version, CPUs and memory; the next visit restores it and
  the core is up in about a second. A restore needs the same image, devices and CPU count, and a
  different kernel never restores an old snapshot, so all of those are in the name.

## The guest

- `files/start` runs from inittab: the system bus, BlueZ, then as `user` the session bus,
  PipeWire with WirePlumber (`kwsnd.conf`: the one ALSA device unkernel gives is the sink),
  the theme and smoothie-core in the dev profile with every module allowed to act. Nothing it
  changes leaves the tab.
- `/run/smoothie-sys` is the sysroot the core reads (`SMOOTHIE_SYSROOT`): links to the real tree, except
  `sys/class/power_supply`, which `linux.js` fills with the visitor's battery from the Battery
  API. unkernel's kernel has no power-supply driver to fake one with.
- Wi-Fi is real 802.11 between the two radios of `mac80211_hwsim`: `files/wifi/start` runs
  hostapd on wlan1 with three networks (My-Home, which iwd knows and joins at boot, Tim's
  iPhone with a password, Andy's Café open), dnsmasq handing out their addresses, and iwd on
  wlan0 only (`-p phy0`), which the core reads as on any Smoothie machine (`user` is in `netdev`,
  which iwd's bus policy lets in). With no wmediumd every network has the same signal.
- Hyprland's two sockets are `socat` relays to vsock ports 5101 (requests) and 5102 (events) on
  the host (CID 2), where `hypr-web.js` listens. `HYPRLAND_INSTANCE_SIGNATURE=web`.
  While every core module starts at once, socat's relay of a query can take longer than the
  500 ms core gives it; core reads again every second until one answers.
- `packages.txt` lines starting with `-` are left out with what only they bring: `libcamera`
  pulls in most of a GPU stack, and the guest has no camera.
