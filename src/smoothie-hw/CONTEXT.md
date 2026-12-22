# smoothie-hw

The hardware fixes: changes only some machines need, one `smoothie-hw-ID` package each, installed
only where the fix's match fits (docs/adr/0003). Words: GLOSSARY.md.

## Layout

- `fixes/ID.toml`: one fix. `name`, `why` (what breaks without it, in a few sentences), `links`
  (the upstream bug, driver or wiki page), `packages` (Arch packages it needs: the package's
  depends), `until_kernel` (the kernel that made it unneeded), `after_install` (a program under
  the prefix and its arguments, run after install, upgrade and every checkout apply, never in a
  chroot), `[[when]]` and `[[unless]]`. One fix is one thing that ends at one time: two problems
  of one model that a BIOS or kernel could fix apart are two fixes (`hp-zbook-ultra-g3a-panel`,
  `-resume`).
- `files/ID/`: the fix's files as installed under `/usr` (`lib/modprobe.d/smoothie-hw-ID.conf`,
  `lib/udev/rules.d`, `lib/udev/hwdb.d`, `lib/systemd/system`, `lib/smoothie/root`, `share/libinput`,
  `share/uwsm/env-hyprland.d`). Kernel parameters: `lib/smoothie/hw/cmdline.d/ID.conf`, plain words
  (`#` lines are comments). A machine the installer set up boots a unified image that carries its
  own command line: `make install` links the file as `/etc/cmdline.d/smoothie-hw-ID.conf`, which
  mkinitcpio adds to `/etc/kernel/cmdline` (the installer's boot image check expects the planned
  line, then exactly the words of each `/etc/cmdline.d/smoothie-hw-ID.conf`'s fix file; any other
  `.conf` there fails it). A GRUB machine gets them through root/etc/default/grub.d/smoothie.cfg. One
  file per fix, `ID.conf`: only that one is linked. Its units are enabled
  by its own `lib/systemd/system-preset/80-smoothie-hw-ID.preset`, never by smoothie-system's preset.
  `make install` adds the marker `lib/smoothie/hw/fixes/ID`.
- `held/`: fixes drafted but not shipped, each with why (below). The matcher doesn't read it.
- `apply`: the same on a checkout, run by root/apply.sh (`check`, `apply`); ledgers in
  `/var/lib/smoothie/hw-{files,fixes,packages}`: a fix enters `hw-fixes` once `hw installed` ran for
  it, a package leaves `hw-packages` once pacman removed it, so a failed run is redone (check reports a fix not yet in `hw-fixes`); a failing
  `after_install` doesn't hold it back, as it runs on every apply anyway. It makes the
  `/etc/cmdline.d` links too, for an installer-made machine run from a checkout. Its
  packages are installed explicitly (no `smoothie-hw-ID` package depends on them on a checkout) and
  removed only when no package needs them. It prints `initcpio` / `grub` for root/apply.sh,
  which makes the boot image and menu once for everything.
- `Makefile`: `install ID=`, `install-table` (run by tools/install's system side, so smoothie-system
  carries every fix's toml in `/usr/share/smoothie/hw`), `ids`, `check`.

## Matching

`root/etc/smoothie/hw` (installed as `/usr/lib/smoothie/root/hw`) is the only reader of the toml files:
`matches`, `packages` (smoothie-hw-ID, then the fix's packages), `store` (every fix's, for the ISO),
`deps ID`, `plan` (install / remove lines against pacman's database; a fix any of whose `[[when]]`
has `usb` is never removed by it, only ended by `until_kernel`: the device may just be unplugged), `why ID`; as root,
`installed`, `upgraded` and `removing` (IDs, or pacman's target paths on stdin; `removing`
disables the units the fix's preset names, and needs no toml). `--fixes DIR` and
`--sysroot DIR` for tests and the checkout. A fix file that doesn't read fails the whole run.

A fix fits when any `[[when]]` fits, no `[[unless]]` does, and the oldest installed kernel
(`/usr/lib/modules/*/vmlinuz`) is older than `until_kernel`. Every key of one table must fit:

| key | fits when |
|---|---|
| `driver = "NAME"` | a device is bound to that driver (`/sys/bus/*/drivers/NAME/<device>`) |
| `module = "NAME"` | the module is loaded |
| `pci = ["VVVV:DDDD", "VVVV:*", "VVVV:LOW-HIGH"]` | a PCI device has one of those ids |
| `[when.pci_driver]` `ids = [...]`, `drivers = ["", "NAME"]` | one PCI device has one of the ids and one of the drivers (`""`: none) |
| `usb = ["VVVV:PPPP"]` | a USB device has one of those ids |
| `dmi = { FIELD = ["glob"] }` | each field given fits one of its globs, case ignored (`sys_vendor`, `product_name`, `product_family`, `product_sku`, `product_version`, `board_vendor`, `board_name`, `bios_version`) |
| `cpu = { vendor = "intel", family = 6, models = [170] }` | the first processor |
| `laptop = true` | a laptop chassis type, or a system battery (a mouse's, `scope=Device`, doesn't count) |
| `display_chips = 2` | at least that many graphics chips (PCI class 0x03) |

A fix whose driver replaces the kernel's lists its own driver among `drivers` too, so the fix
still fits once it works (broadcom-wl).

## Who reads the matches

- The installer's hardware probe (`src/smoothie-installer/engine/src/hardware/machine_needs.rs`)
  runs `hw packages` on the live system and installs them from the ISO's package store, in a
  chroot: `91-smoothie-hw-boot-image.hook` and `92-smoothie-hw-boot-menu.hook` are masked there (it makes
  the boot image and menu itself); `93-smoothie-hw-installed.hook` runs (presets work offline).
- `src/smoothie-iso/build-root` puts `hw store` in the package store.
- root/apply.sh runs `apply` on a checkout.
- smoothie-system's pacman hooks (`root/etc/pacman.d/hooks/9[123]-smoothie-hw-*.hook`): the boot image
  for a fix's module option or kernel parameter, the boot menu for a kernel parameter (only where
  `/boot/grub/grub.cfg` is), `hw installed` / `hw upgraded` for the markers a transaction brought,
  and `hw removing` before a fix package goes.
- The recipe is `packages/smoothie-hw/PKGBUILD` in smoothie-packages: one `package_smoothie-hw-ID` per fix
  calling `_fix`, its `depends+=()` written out so .SRCINFO has them; check() fails when
  pkgname and `make ids` differ, or a package's depends and `hw deps ID`.
- The Store's update (root/etc/smoothie/store-helper, `hardware_fixes`), on a system installed from
  packages: after the upgrade, `hw plan`'s `smoothie-hw-ID` lines installed and removed; a failure
  there is logged and redone by the next update.

## Held

- `hda-power-save`: snd_hda_intel is on nearly every machine, so this is a power policy, not a
  hardware fix: it belongs with smoothie-core's power mode (AC / battery), for HDA and SOF alike.

## Dropped

- `intel-hybrid-cpu` (intel-lpmd + thermald): measured on a Lunar Lake laptop on battery, lpmd
  saved nothing (idle and light load within run-to-run drift) and slowed launches by ~5 ms; it
  never changed Smoothie's EPP. Both depend on upower, which pulls in libimobiledevice and its
  libraries (~7 MB) and one more resident daemon. thermald was not measured: firmware DPTF
  already holds the limits it would.

## Adding a fix

Only a fix a distribution already ships to its users, with the reason written in `why`, and
an upstream link wherever one exists. Write our own files from the facts (ids, parameters):
nothing in the repo names another distribution. Prefer a module option (modprobe.d) to a kernel
parameter where the driver is a module. Then: `fixes/ID.toml`, `files/ID/`, a
`package_smoothie-hw-ID` in the PKGBUILD, a case in `tests/root-helpers/test_hw.py` that the match
fits the hardware it is for and not a near miss.
