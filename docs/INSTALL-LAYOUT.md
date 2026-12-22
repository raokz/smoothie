# Install layout

Smoothie is installed under one prefix, `SMOOTHIE_PREFIX` (`/usr` for a package). Every reader finds
Smoothie's programs and files through it (shell `${SMOOTHIE_PREFIX:-/usr}`, Lua `smoothie_prefix`). The top-level `Makefile` (work done by `tools/install`) lays the tree out.

## The tree

| Path under the prefix | What | From the checkout |
|---|---|---|
| `bin/` | the built programs (each project's `make install`), and a link `NAME -> ../lib/smoothie/bin/NAME` for each script with a `learn:` line and for `smoothie-app` (startup entries name it bare) | |
| `lib/smoothie/bin/` | every script | `smoothie/.local/share/smoothie/bin` |
| `lib/smoothie/libexec/` | internal helpers, built (`smoothie-gio-launch`, `smoothie-mount`, `smoothie-link`, `smoothie-share-picker`) and scripts (`smoothie-first-login`, `smoothie-refresh`, `smoothie-desktop-recover`, ...) | `smoothie/.local/share/smoothie/libexec` |
| `lib/smoothie/shims/` | `xdg-open`, first on the session's PATH | `smoothie/.local/share/smoothie/shims` |
| `lib/smoothie/plugins/`, `lib/smoothie/qml/`, `lib/smoothie/dictate/` | Hyprland plugins, the Calculator's QML plugin, the dictation code | their projects |
| `lib/smoothie/efi/windows.efi` | the start menu's way into a Windows on another disk, copied to the EFI partition by the installer | `src/smoothie-windows-boot` |
| `lib/systemd/user/` | user units, slices and drop-ins (`hypridle.service.d`, ...) | `smoothie/.config/systemd/user` |
| `lib/systemd/user-preset/90-smoothie.preset` | the units on by default | `tools/90-smoothie.preset` |
| `share/smoothie/hypr/` | Smoothie's Hyprland settings and `hypridle.conf` | `hypr/.config/hypr` |
| `share/smoothie/extensions/ID/`, `lib/smoothie/extensions/ID/run` | an extension's manifest and ui parts, and its program; only from its own package (`smoothie-ext-ID`), never from `make install` | `src/extensions/ID/share`, its built program |
| `share/smoothie/theme/` | schemes, templates, catalogs | `theme` |
| `share/smoothie/{brand,browser,data,store,welcome}/`, `features.toml` | data | `smoothie/.local/share/smoothie` |
| `share/smoothie/cleanup.toml` | the cleanup budgets' defaults | `smoothie/.config/smoothie` |
| `share/smoothie/feels.json`, `settings-index.json` | the shell's springs and the Settings search index, read at run time | `src/smoothie-shell/ui`, installed by smoothie-shell's own `make install` (`install-data`) |
| `share/smoothie/dbus/` | activation files for names other packages also serve (notifications, keyring prompts, FileManager1), put in front per account by a link each in `~/.local/share/dbus-1/services` | `smoothie/.local/share/smoothie/dbus`, `smoothie/.local/share/dbus-1/services` |
| `share/dbus-1/services/` | the Calculator's and the portal backend's activation files | `smoothie/.local/share/dbus-1/services` |
| `share/applications/`, `share/xdg-desktop-portal/portals/` | desktop entries, `smoothie.portal` | `smoothie/.local/share` |
| `share/applications/hyprland-mimeapps.list` | the session's default apps (Files, the viewer, mpv, Neovim), a data folder's list that comes below the person's own and `/etc/xdg`'s | made by `tools/mimeapps` |
| `share/pipewire/`, `share/wireplumber/` | PipeWire and WirePlumber settings and scripts | `smoothie/.config`, `smoothie/.local/share/wireplumber` |
| `share/uwsm/env-hyprland.d/50-smoothie` | the session's environment: `SMOOTHIE_PREFIX`, PATH, toolkit settings. uwsm sources `uwsm/env-DESKTOP.d/*` from every XDG data and config folder, `/usr/share` first and `~/.config` last, so the person's own env files win | `uwsm/.config/uwsm/env.in` |
| `share/smoothie/zsh/` | `zshrc` (loads `setup.zsh`, the shell's setup and Oh My Zsh, then `aliases.zsh`) and `user-zshrc`, the `~/.zshrc` smoothie-first-login makes | `zsh/` |
| `share/smoothie/{kitty,foot}/` | the terminals' settings, which the account's config loads | `kitty/.config/kitty`, `foot/.config/foot` |
| `share/smoothie/nvim/` | Neovim: LazyVim with Omarchy's plugins and keys, which the account's `init.lua` runs, and in `user/` the `~/.config/nvim` smoothie-first-login makes | `nvim/` |
| `share/smoothie/{btop,vscode,electron}/` | btop's, VS Code's and the flags files' defaults, copied into home once | `btop`, `vscode`, `electron` |
| `SYSCONFDIR/xdg/gtk-{3,4}.0/settings.ini` | GTK's settings, under the person's own | `gtk/.config` |
| `SYSCONFDIR/makepkg.conf.d/smoothie.conf` | AUR builds without tests, LTO or debug packages | `smoothie/.config/pacman/makepkg.conf` |
| `SYSCONFDIR/xdg/xdg-desktop-portal/hyprland-portals.conf` | which portal serves what (`/etc` for `/usr`; the package xdg-desktop-portal-hyprland owns the `share` one) | `smoothie/.config/xdg-desktop-portal` |
| `share/smoothie/xdph/hypr/xdph.conf` | xdg-desktop-portal-hyprland's settings: `smoothie-share-picker` is its share picker. xdph reads only `$XDG_CONFIG_HOME/hypr/xdph.conf`, so its unit's drop-in (`picker.conf`) sets `XDG_CONFIG_HOME` to `share/smoothie/xdph` for it alone | `src/smoothie-shell/core/sharepick/xdph.conf.in` |

`tools/mimeapps` reads the entries of Files and the viewer from the checkout and mpv's from the
build machine (`SMOOTHIE_MPV_ENTRY`, `/usr/share/applications/mpv.desktop`), so a package build needs
mpv installed (a makedepends of smoothie-desktop) and fails without it, where a dev prefix leaves
mpv's lines out until it is. Neovim's lines are a fixed list in the tool: its own entry
declares none of the data formats. A checkout machine's `root/apply.sh` takes
away the older list it wrote in `/etc/xdg/hyprland-mimeapps.list`, which would hide this one.

A file that names a program path is a template, `NAME.in`, with `@SMOOTHIE_PREFIX@` replaced at
install: the units, the D-Bus files and the uwsm env. Desktop entries name bare programs and
find them on PATH.

Left out of a package (only a checkout uses them): `smoothie-hypr-plugins`,
`smoothie-plugins-repair`, `smoothie-calculator-rebuild` and their units,
and the build queue's shims.

## Per account

`smoothie-first-login.service` (enabled by the preset) runs before the session starts and makes,
only where missing, `~/.config/hypr/hyprland.lua` (it requires `$SMOOTHIE_PREFIX/share/smoothie/hypr/hyprland`,
reading `SMOOTHIE_PREFIX` when Hyprland loads it, so one file serves `/usr` and a dev prefix),
`user.lua`, `monitors.lua`, `idle-steps.conf`, and for an account new to Smoothie the Welcome and
dictation-off seeds. Over Smoothie's other defaults it makes the person's files the same way: for zsh,
foot and kitty a small file that loads the prefix's, their own lines after it (`~/.zshrc`,
`foot.ini` and `kitty.conf` with an `include`), for a dev prefix a `makepkg.conf` that
sources its etc's, and a copy of btop's and the Electron flags file (those read only their own
file). An account with no `~/.config/nvim` gets
`share/smoothie/nvim/user`, whose `init.lua` runs Smoothie's, and its plugins are fetched by a unit of
their own, as Oh My Zsh is. Smoothie's aliases are in `share/smoothie/zsh/aliases.zsh`;
a person's own go in `~/.zshrc` or `$ZSH_CUSTOM`. It never writes over a file that exists. It runs again at every session
start (`graphical-session-pre.target`), also when the user manager outlived the last session. It also links each file of
`share/smoothie/dbus` into `~/.local/share/dbus-1/services` where nothing is there (a link, so an
update follows), FileManager1's only while Settings leaves Files the file manager (`[files]
file_manager`; switched off, its link goes).

An app that isn't part of Smoothie gets its files only once it is installed, by
`smoothie-app-defaults.service`: at each login, and when `smoothie-app-defaults.path` sees one of their
programs come or go. VS Code gets a copy of `settings.json` and the code flags (Code - OSS the flags
only), herdr a `config.toml` that draws it in the terminal's colours, which follow the theme, and VS
Code, its kin and Zed the theme, from `smoothie-theme`. `smoothie-theme` takes its own files back once
the app is gone, unless the account has used that editor; settings files stay, as the person's. A
new such app goes in `smoothie-theme` or `smoothie-app-defaults`, and its program in the path unit.

## make install

    make install [PREFIX=/usr] [DESTDIR=...] [SYSCONFDIR=...] [PROJECTS=...]

`install-desktop` copies the files above (only those git keeps, never untracked ones; every file outside git).
`install-projects` runs `make -C src/P install PREFIX=... DESTDIR=...` for each `P` in
`PROJECTS` (`smoothie-nightlight hypr/plugins/smoothie-glass`, or `all`: every project whose Makefile
installs under `PREFIX`), so a package recipe installs one project at a time. `PROJECTS` is empty
unless given.

## make dev-install

    make dev-install [PREFIX=~/.local/share/smoothie/dev]
    make dev-uninstall [PREFIX=...]

The same tree for a machine run from this checkout:

- Files and scripts are links into the checkout, so an edit is live (folders such as
  `share/smoothie/hypr` and `lib/smoothie/bin` are one link each). The dev-only scripts and the build
  shims are there too.
- Programs, plugins and smoothie-shell's data are what each project's `make install PREFIX=...`
  puts there (setup.sh runs them), never links to build trees: an install is the moment a build
  goes live. dev-install leaves those real files as they are.
- Templates are rendered with the dev prefix, into the prefix and where the session reads them:
  user units (and the hypridle drop-in) in `~/.config/systemd/user`, the Calculator's D-Bus file
  in `~/.local/share/dbus-1/services`. The claimed D-Bus names (all but FileManager1's, which follows
  Settings > Files and is smoothie-first-login's) are linked there as smoothie-first-login links them.
- `~/.config/environment.d/50-smoothie.conf` sets `SMOOTHIE_PREFIX`, puts the prefix's shims, scripts
  and programs first on PATH, the prefix's `share` first in `XDG_DATA_DIRS` (uwsm's env file,
  desktop entries) and its `etc/xdg` first in `XDG_CONFIG_DIRS` (GTK's settings, the portals). It takes effect at the next login.
- `share/smoothie/dev-checkout` holds the checkout's path, for tools that only make sense there.
- Extensions aren't part of it: `make dev-install-ext ID=claude` builds one, links its
  `share` folder and copies its program into the prefix, as its package would put them (a copy,
  so clearing the build cache leaves it running).

It never replaces a file it didn't make, outside the prefix; links to nothing or into the
checkout (stow's) it does replace. Run again, it adds what is new and removes the links it made
whose source is gone. What it made is listed in `share/smoothie/dev-installed`, and
`dev-uninstall` removes exactly that.

## A machine run from a checkout (setup.sh)

`setup.sh` exports `SMOOTHIE_PREFIX=~/.local/share/smoothie/dev`, runs `tools/install dev-install` and
then `smoothie-first-login` before anything else writes the account's state, builds every project
with `PREFIX` set to the prefix, and stows only what the prefix doesn't serve to home readers
(`smoothie` without the `.in` templates and the claimed D-Bus files; uwsm's env comes from the
prefix's `share/uwsm`). SUPER+SHIFT+R runs `lib/smoothie/libexec/smoothie-refresh`: with a dev prefix
(`share/smoothie/dev-checkout`) that checkout's `setup.sh`; installed from packages, it reloads
Hyprland (swapping the plugins pacman replaced) and restarts the shell.

The Arch packages come from `packages.txt` (read only through `root/packages`): a checkout
installs every line (setup.sh and `root/apply.sh`), an installed machine gets them as the `smoothie`
meta package's depends, built in the packages repo. Its `dev:` lines (`root/packages dev`) are
the tools only a checkout builds with (cmake, ninja, rust, sccache, mold, ...): the meta package
leaves them out, and nothing an installed machine runs may call them. base-devel is not one:
the Store builds AUR packages with makepkg.

A machine set up before the prefix moves on its next run. Before dev-install, each copy setup.sh
used to install in home (`~/.local/bin`, `~/.local/share/smoothie/{libexec,plugins}`,
`~/.local/lib/smoothie/qml`) is copied into the prefix where it has none, so units and keys that name
the prefix work before the builds overwrite them (and if a build fails); a carried copy makes its
project build again. Right after dev-install the user manager gets `SMOOTHIE_PREFIX`, the prefix's PATH
and `XDG_DATA_DIRS` (the old shims folder taken off PATH), before any unit is restarted, and each
templated unit sets `SMOOTHIE_PREFIX` itself. A unit whose program isn't there yet is not restarted.
The running Hyprland gets the same through `hl.env` (only its environment, also when an older
Hyprland than the installed one runs). Enable links left dangling by units that became templates
are made again, and stow no longer links the shims (their old links go). `hyprland.lua`'s old
require line is rewritten by `smoothie-first-login` at the next login, before Hyprland starts (it does
nothing while a Hyprland of the account runs, which would reload and load every plugin again); it
also makes a stowed `~/.config/hypr` real files and carries an old `monitors.conf` into
`monitors.lua`. Until that login, `hyprland.lua` keeps loading plugins and helpers where the old
layout has them, and the old home copies stay; they go on the first run whose Hyprland started
with the prefix. `smoothie-gio-launch` stays a link to the prefix's while the session's
`GIO_LAUNCH_DESKTOP` still names it.

Smoothie's defaults for zsh, the terminals, btop, VS Code, the flags files and makepkg were stow's
links into the checkout, written through by apps and people. `tools/move-defaults` (run before
`smoothie-first-login`) makes each the account's own: a link still as git has it goes (and
`smoothie-first-login` makes the file over the prefix's); one written through is kept, for `~/.zshrc`
and Oh My Zsh's `aliases.zsh` only the lines added after Smoothie's, under the file that loads Smoothie's
(else the whole file), and the checkout's copy is made git's again, the edited one kept in
`~/.local/state/smoothie/moved-defaults`. stow no longer links them.

When `SMOOTHIE_PREFIX` doesn't reach Hyprland, the `hyprland.lua` stub tries the dev prefix
(`~/.local/share/smoothie/dev`) before `/usr`.

## The system side

    make install-system [DESTDIR=...]

The root side (`root/` in the checkout) as the `smoothie-system` package lays it out. Only
`PREFIX=/usr`: root runs these files, so they are never in a prefix a user can write to, and
every unit, hook, rule and caller names `/usr/lib/smoothie/root/NAME` as it is. Files are copies,
root's under the package's fakeroot, writable by root alone; a dev prefix never links them.

| Where | What | From the checkout |
|---|---|---|
| `lib/smoothie/root/` | the root helpers (pkexec, sockets, hooks, udev and units run them) | `root/etc/smoothie` |
| `lib/systemd/system/` | system units and drop-ins (`user@.service.d`, `wg-quick@.service.d`, ...) | `root/etc/systemd/system` |
| `lib/systemd/{networkd,sleep,oomd}.conf.d/` | systemd settings | `root/etc/systemd/*.conf.d` |
| `lib/systemd/system-preset/90-smoothie.preset` | the system units on by default | `pkg/90-smoothie-system.preset` |
| `share/smoothie/hw/ID.toml` | every hardware fix's match, read by `lib/smoothie/root/hw`; the fixes themselves are `smoothie-hw-ID` packages (`src/smoothie-hw`) | `src/smoothie-hw/fixes` |
| `lib/systemd/system-sleep/smoothie` | a link to `lib/smoothie/root/sleep-hook` | |
| `lib/{tmpfiles,sysusers,modprobe,modules-load,sysctl}.d/` | | `root/etc/...` |
| `lib/udev/{rules,hwdb}.d/` | | `root/etc/udev` |
| `lib/pam.d/` | `smoothie-lock`, `smoothie-session` | `root/etc/pam.d` |
| `share/polkit-1/{rules.d,actions}/` | | `root/etc/polkit-1/rules.d`, `root/usr/share/polkit-1/actions` |
| `share/libalpm/hooks/` | pacman hooks (not the plugin and Calculator rebuilds: a checkout's) | `root/etc/pacman.d/hooks` |
| `share/pixmaps/smoothie-logo.svg`, `share/fastfetch/logos/smoothie` | the logo os-release names, fetch's copy | `smoothie/.local/share/smoothie/brand` |
| `share/smoothie/system/` | files the install script puts in `/etc` (below), and `backup`: the package's files in `/etc` | |
| `/etc/...` | read from `/etc` only, or overriding systemd's own of the same name: `sudoers.d/smoothie` (0440), `mkinitcpio.conf.d/smoothie.conf`, `default/grub.d/smoothie.cfg`, `iwd/main.conf`, `ufw/applications.d/smoothie`, `pinentry/preexec`, `xdg/fastfetch/config.jsonc`, `xdg/xdg-terminals.list`, `systemd/system/tmp.mount` (masks systemd's tmpfs), `tmpfiles.d/tmp.conf`. All in `share/smoothie/system/backup`, which the PKGBUILD reads into `backup=` | `root/etc/...` |

`pkg/smoothie-system.install` is the package's install script. On install and upgrade it runs
`systemd-sysusers`, `systemd-tmpfiles --create` for Smoothie's files, `daemon-reload`, and `systemctl
preset` once for each unit the preset names (`/var/lib/smoothie/system-preset-done`, so a unit turned
off stays off); then the helpers' own `apply` steps (Wi-Fi network files, firewall, fingerprint
stack, browser and VS Code hooks, VPN profile list), `mkinitcpio -P` and `grub-mkconfig` when
Smoothie's file for them changed, and, on a running system, the sockets restarted and udev reloaded.

### What can't be a package file

| File | Why | Done by |
|---|---|---|
| `/etc/pam.d/login`, `/etc/pam.d/passwd` | util-linux's and shadow's | the install script, once: Smoothie's copy (gnome-keyring's lines) where the file has none, the old one kept as `NAME.smoothie-old` |
| `/etc/os-release` | systemd-tmpfiles' link to filesystem's | the install script copies `share/smoothie/system/os-release` over it |
| `/etc/fstab` | filesystem's, and the machine's | the installer writes it (boot partition mounted on first use); apply.sh still moves an older checkout's |
| `/etc/resolv.conf` | filesystem's | the install script links resolved's stub where resolved is on |
| `/etc/fwupd/fwupd.conf` | fwupd's, the admin's file (shipped setting nothing) | the install script copies `share/smoothie/system/fwupd/fwupd.conf` there while it sets nothing or is still what Smoothie wrote last (`/var/lib/smoothie/fwupd/fwupd.conf`); never where fwupd isn't installed |
| `/etc/xdg/xdg-desktop-portal/hyprland-portals.conf` | xdg-desktop-portal-hyprland owns the `share` one | not root's: `smoothie-desktop`'s file in `/etc` (`install-desktop`, SYSCONFDIR) |
| `/etc/pacman.conf` | pacman's | the installer; then the install script runs `lib/smoothie/root/repos` at each install and update: `[smoothie]` above core (`/etc/pacman.d/smoothie-mirrorlist`), Arch's core, extra and multilib from the day `/etc/pacman.d/smoothie-snapshot` names; the multilib switch rewrites it too |
| `/etc/systemd/network/*.network`, `zram-generator.conf`, `/etc/sbctl/sbctl.conf` | the machine's choice (only where networkd is Smoothie's, a swap file exists, the @boot-state subvolume exists) | the install script, from `share/smoothie/system` |
| groups, the login shell, `smoothie-session@USER`, `/swapfile`, snapper's limits | per account or per disk | the installer, for the account it makes |

A machine run from a checkout gets the same files from `root/apply.sh`, which copies (never
links) the helpers into `/usr/lib/smoothie/root` and the rest where it always has (`/etc`), and
removes the helpers' old copies in `/etc/smoothie` once nothing in `/etc` names them. Moving such a
machine to the package needs `pacman --overwrite` for those paths.

Tested by `tests/install/run`.
