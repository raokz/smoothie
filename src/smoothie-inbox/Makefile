# `make install PREFIX=... DESTDIR=...` puts smoothie-inbox in $(PREFIX)/bin (PREFIX /usr unless given).
PREFIX ?= /usr
BIN     = $(DESTDIR)$(PREFIX)/bin
TARGET = $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/smoothie/inbox-target

all:
	cargo build --release --locked --target-dir $(TARGET)

install: all
	install -Dm755 $(TARGET)/release/smoothie-inbox $(BIN)/smoothie-inbox.new
	mv -f $(BIN)/smoothie-inbox.new $(BIN)/smoothie-inbox

test:
	cargo test --release --target-dir $(TARGET)

check:
	tools/check

.PHONY: all install test check
