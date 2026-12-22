# smoothie-link: the laptop daemon (`smoothie-link`, the daemon crate). setup.sh runs install.sh, which
# runs `make install` detached: the first build compiles ~200 crates (a few minutes), later ones
# only what changed. The build tree lives in the cache, not in the repo. The Android library
# (android/) is built on its own, for the app (android/CONTEXT.md).
# `make install PREFIX=... DESTDIR=...` (PREFIX /usr unless given): the daemon in
# $(PREFIX)/lib/smoothie/libexec (the smoothie-link people type is the script in lib/smoothie/bin), the
# committed app in $(PREFIX)/share/smoothie/link.
PREFIX ?= /usr
LIBEXEC = $(DESTDIR)$(PREFIX)/lib/smoothie/libexec
APP_DIR = $(DESTDIR)$(PREFIX)/share/smoothie/link
APP     = $(wildcard app/smoothie-link.apk app/smoothie-link.apk.version)
TARGET = $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/smoothie/link-target

all:
	cargo build --release --locked --target-dir $(TARGET) -p smoothie-link

install: all install-app
	install -Dm755 $(TARGET)/release/smoothie-link $(LIBEXEC)/smoothie-link.new
	mv -f $(LIBEXEC)/smoothie-link.new $(LIBEXEC)/smoothie-link

install-app:
	$(if $(APP),install -C -Dm644 -t $(APP_DIR) $(APP))

check:
	tools/check

.PHONY: all install install-app check
