# Extensions are pacman packages from Smoothie's repo

An extension (Claude first, WhatsApp, Home Assistant) must be absent from disk until someone
chooses it, update with the system and come off cleanly. Each one is a pacman package,
`smoothie-ext-ID`, from Smoothie's own repo, installed and removed in the Store, which lists extensions
in their own section and in search. None is ever in `packages.txt`, and none is installed
unasked: a machine that loses a built-in feature to an extension is asked once, never given it.

The losing option: a download format of our own (a zip fetched by core into the home folder).
It would need its own signing, updates and removal, and the Store installs only from pacman and
the AUR (src/smoothie-shell/docs/adr/0001).

What this costs: a third-party extension later needs a repo or an AUR package, not a file
someone can drop in.

Status: accepted, 2026-12-17.
