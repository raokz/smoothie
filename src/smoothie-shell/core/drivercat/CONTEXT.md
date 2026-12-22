# smoothie-driver-catalog

The driver catalog: which packages make which hardware work where stock Arch doesn't. One
format and one reader for every copy, so the daily job, `smoothie-store check` and core's
`drivers` module never disagree on what a valid catalog is.

## Copies

- Source: `smoothie/.local/share/smoothie/store/drivers.toml`, edited by hand. Shipped as is in
  `$SMOOTHIE_PREFIX/share/smoothie/store/drivers.toml` (`tools/install` copies the whole `store`
  folder; a dev prefix links it), so a machine has a catalog before any download.
- Published: the daily smoothie-store-data job checks the source (`smoothie-store-build drivers`) and
  uploads the same bytes as `drivers-v1.toml` beside the Store catalog (`DRIVERS_URL`).
- Fetched: `$XDG_STATE_HOME/smoothie/store/drivers-v1.toml`, replaced by `smoothie-store check` when
  older than a day, only with a file that passes these checks. `fetched_file` is `None` when
  neither `XDG_STATE_HOME` nor `HOME` is absolute.
- A reader takes the copy with the highest `serial` that parses (`newest_valid(Copies)`; a tie
  goes to the fetched copy). File times decide nothing: a fetch re-stamps an old file, and a
  package install stamps the shipped one. `shipped_file_in` and `fetched_file_in` name the
  copies under another share or state folder, for tests.
- TOML everywhere, not JSON from a build step: a dev prefix's `share/smoothie/store` is a link to
  the checkout, so a generated file there would land in the repo, and a second format needs a
  second reader. `v1` in the published and fetched names is the format's major version.

## Two readers

- `DriverCatalog::strict` (storebuild, CI): refuses unknown keys anywhere, unknown words,
  duplicate ids, a device in two entries, bad ids and a kind with the wrong stock rule, so a
  typo fails the job instead of silently dropping a field.
- `DriverCatalog::lenient` (machines): ignores unknown keys and skips an entry it can't use
  (unknown kind or stock, a bad field, a duplicate), returning each in `skipped` with the
  strict reader's reason for the caller to log. A newer catalog with a new kind still works on
  an old machine. Only a broken top level refuses the file: not TOML, no `version = 1`, no
  `serial`, `driver` not `[[driver]]` entries.

## Top level

- `version = 1`: the format's major version, the `v1` of the file name.
- `serial`: a whole number raised with every change. The job refuses a file whose bytes differ
  from the published asset while its serial is not higher (`smoothie-store-build drivers SOURCE
  OUT PUBLISHED`); no published asset, or one without a serial, accepts any.

## Entries

- `id`, `from`: lowercase words joined by `-`. `id` is unique. `from` says who ships the
  mapping live (`smoothie` for our own); a borrowed entry counts as tested when its source ships it.
- `kind`: fingerprint, camera, network, bluetooth, graphics, sound. `name`: what people read.
- `usb`, `pci`: lowercase `vvvv:pppp`, as sysfs writes `idVendor`/`idProduct` and PCI
  `vendor`/`device`. `acpi`: a HID as `/sys/bus/acpi/devices/*/hid` has it, upper case, either
  PNP style (3 letters + 4 hex, `INT3472`) or ACPI style (4 letters or digits + 4 hex,
  `OVTI02E1`). At least one device; a device is in one entry only. Read once into `Device`
  (`UsbId`, `PciId`, `AcpiHid` from `smoothie-hardware-ids`, a crate of their own so code that only
  reads hardware never pulls in this parser); their `FromStr` takes either case, so sysfs text
  parses into the same values, and the catalog refuses any spelling but the one it prints.
- `packages` (one or more), `replaces` (optional): pacman names. `replaces` are put back when
  the driver is removed; the first is the stock package (`Driver::stock_package`).
- `stock`: how core tells stock now covers the device, fixed by the kind. `libfprint`
  (fingerprint): the USB id is in libfprint's supported list. `module` (every other kind): the
  kernel driver named in `module` (`uvcvideo`) is bound to the device, or for USB to one of its
  interfaces. A module entry also names `offered_module`, the kernel driver its packages bring,
  so core can tell the offered driver bound from any other (a USB camera's audio interface is
  bound to `snd-usb-audio` whichever camera driver is in use). Both are required and make
  `Stock::Module {stock, offered}`; either is refused on a libfprint entry.
- `stock_from` (optional): the version of the stock package from which it supports the device
  (`1.96.0`); needs `replaces`. Core compares it with the repo's version.
- `why`: an https address that explains the entry (the project, the bug).
