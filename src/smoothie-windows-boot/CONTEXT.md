# smoothie-windows-boot

`windows.efi`, an EFI program that starts the Windows of another disk from Smoothie's start menu.
The installer's boot step (`src/smoothie-installer/engine/src/steps/boot_setup.rs`) copies it to
`EFI/smoothie/windows.efi`, signs it with `sbctl` and writes `loader/entries/windows.conf` when the
plan says `starts_windows`: systemd-boot finds a Windows by itself only on its own EFI partition.

- It asks the firmware to start Windows once (`BootNext`) and restarts, rather than handing over.
  BitLocker seals its key to what was measured on the way to Windows' loader; with systemd-boot and
  this program in the way it would ask for the recovery key at every start.
- A firmware entry counts only when it names `\EFI\Microsoft\Boot\bootmgfw.efi` and that partition is
  there now with that file, so an old entry of a removed disk doesn't restart into nothing.
- With no such entry (a firmware reset, a disk moved from another computer) it starts Windows' loader
  directly. That loader is signed by Microsoft, whose keys Smoothie's Secure Boot setup keeps.
- No EDK2 or gnu-efi: `efi.h` declares the few calls it makes, and their order in the tables is the
  UEFI specification's.
- `make check` starts it in QEMU with OVMF beside a stand-in for Windows on a second disk: with a
  firmware entry (`tests/planted.c` makes it), without one, and with no Windows at all.
