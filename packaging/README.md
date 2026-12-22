# Packages and releases

What turns a commit into the packages every machine updates from, and into the ISO. When to ship and
how a release is named: `docs/RELEASES.md`.

| | |
|---|---|
| `arch-day` | The day of the Arch Archive everything is built against, and machines take Arch from |
| `smoothie/` | The recipe of every package made from this repository, hardware fixes included |
| `smoothie-keyring/`, `smoothie-mirrorlist/`, `smoothie-snapshot/` | The signing key, `[smoothie]`'s address and Arch's day, as packages |
| `smoothie-store-data/` | The Store's catalog and pictures of the build's day |
| `otf-geist/`, `aur/` | What Smoothie needs that Arch doesn't have |
| `build` | Builds and signs them, into a pacman repository |
| `iso` | Builds the ISO from that repository |
| `publicar` | Puts either on GitHub |

## The machine that builds

Arch Linux, with its mirrorlist on `arch-day`'s day (Hyprland's plugins and the shell are built for
one exact version of Hyprland and of Qt), a user `builder` whose gpg holds the packages' secret key,
the packages of `packages.txt` with its `dev:` lines, and for the ISO `arch-install-scripts archiso
syslinux systemd-ukify sbsigntools grub libisoburn mtools dosfstools minisign` and `aur/shim-signed`.
The first time, install `smoothie-keyring` and `smoothie-mirrorlist` from `build`'s repository and point
the builder's own `/etc/pacman.d/smoothie-mirrorlist` at it: `Server = file:///build/repo`.

## The keys

None is in this repository, and losing one can't be undone with a push:

| Key | Signs | Its public half |
|---|---|---|
| gpg | the packages and their list | `smoothie-keyring/`, `src/smoothie-iso/lib.sh` |
| minisign | the system image the installer writes | `src/smoothie-installer/release.pub` |
| MOK pair | the ISO's boot image, for Secure Boot | on the ISO |

## A release

```sh
SMOOTHIE_KEY=FINGERPRINT packaging/build v2026.12.22 2026.12.22
SMOOTHIE_KEYS=/root/keys packaging/iso v2026.12.22 2026.12.22
packaging/publicar paquetes
packaging/publicar iso 2026.12.22
```

## In CI

`.github/workflows/iso.yml` runs the same two steps on a GitHub-hosted runner, in a privileged
Arch container of `arch-day`'s day, and leaves the ISO as a workflow artifact. It needs the keys
above as repository secrets: `SMOOTHIE_GPG_PRIVATE_KEY` (and `SMOOTHIE_GPG_PASSPHRASE` only if
that key has one), `SMOOTHIE_MINISIGN_KEY`, `SMOOTHIE_MOK_KEY` and `SMOOTHIE_MOK_CRT`. Dispatched
with `publish=true`, it then runs `publicar` in the same order; a pushed `vAAAA.MM.DD` tag only
builds.
