# Hardware fixes are packages only matching machines get

Some machines need a change no other machine should have: a module option for one Wi-Fi chip, a
kernel parameter for one laptop model, a re-probe of a driver after every hibernate. Each such
change is a hardware fix, and each group of them (a vendor, a model family, a chip) is its own
package, `smoothie-hw-ID`, built from `src/smoothie-hw`. The system image doesn't carry them. They sit
in the ISO's package store, and the installer adds the ones whose match fits the machine,
offline, the way it adds each graphics maker's packages. Every machine keeps the one table of
matches (`share/smoothie/hw`) and the `hw` root helper that reads it, so hardware that appears
later, or a fix added by an update, still gets its fix: each Store update installs the fix
packages that fit and are missing, and removes those that no longer fit (a BIOS or kernel update
ended them).

The losing options: every fix in the image, inert where nothing matches (what the Galaxy Book
fix was): every machine carries every other machine's files, units and rules. Every fix in the
image, deleted by the installer or Welcome where nothing matches: pacman owns those files, so
the next update puts them back.

What this costs: a fix reaches an installed machine only as a package, so a machine whose
hardware changes gets it from the Store over the network, not from the stick.

Status: accepted, 2026-12-14.
