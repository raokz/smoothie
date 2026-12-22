# Smoothie's install layout (docs/INSTALL-LAYOUT.md); tools/install does the work.
#   make install [PREFIX=/usr] [DESTDIR=...] [PROJECTS="smoothie-nightlight hypr/plugins/smoothie-glass"|all]
#       the desktop's files, then each project's own `make install` (none unless PROJECTS names them)
#   make install-desktop | install-projects     one half of that
#   make install-system [DESTDIR=...]           the root side (root/), for the smoothie-system package;
#                                               PREFIX /usr only, /etc files listed for its backup=
#   make dev-install [PREFIX=~/.local/share/smoothie/dev]   the same tree as links into this checkout
#   make dev-uninstall [PREFIX=...]             removes what dev-install made
#   make dev-install-ext ID=claude [PREFIX=...] an extension (src/extensions/ID) built and installed
#                                               into the dev prefix; never part of dev-install
# PREFIX is left empty here so each target picks its own default.
PREFIX     ?=
DESTDIR    ?=
SYSCONFDIR ?=
PROJECTS   ?=
export PREFIX DESTDIR SYSCONFDIR PROJECTS

install: install-desktop install-projects

install-desktop:
	tools/install desktop

install-projects:
	tools/install projects

install-system:
	tools/install system

dev-install:
	tools/install dev-install

dev-uninstall:
	tools/install dev-uninstall

dev-install-ext:
	test -n "$(ID)" -a -d "src/extensions/$(ID)"
	$(MAKE) -C src/extensions/$(ID) dev-install PREFIX=$(or $(PREFIX),$(HOME)/.local/share/smoothie/dev)

.PHONY: install install-desktop install-projects install-system dev-install dev-uninstall dev-install-ext
