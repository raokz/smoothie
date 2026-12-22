ID                = claude
PREFIX           ?= /usr
DESTDIR          ?=
CARGO_TARGET_DIR ?= $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/smoothie/ext-$(ID)-target
PROGRAM           = $(CARGO_TARGET_DIR)/release/smoothie-ext-$(ID)
SHARE_DIR         = $(PREFIX)/share/smoothie/extensions/$(ID)
LIB_DIR           = $(PREFIX)/lib/smoothie/extensions/$(ID)
ICON_DIR          = $(PREFIX)/share/icons/hicolor/scalable/apps

all: program

program:
	cargo build --release --locked --target-dir $(CARGO_TARGET_DIR)

check:
	python3 ../../smoothie-shell/tools/extensioncheck.py share

install: program check
	install -C -Dm755 $(PROGRAM) $(DESTDIR)$(LIB_DIR)/run
	install -C -Dm644 -t $(DESTDIR)$(SHARE_DIR) $(filter-out share/CONTEXT.md,$(wildcard share/*))
	install -C -Dm644 -t $(DESTDIR)$(ICON_DIR) $(wildcard icons/*.svg)

dev-install: program check
	mkdir -p $(dir $(SHARE_DIR)) $(LIB_DIR) $(ICON_DIR)
	ln -sfnT $(CURDIR)/share $(SHARE_DIR)
	install -C -m755 $(PROGRAM) $(LIB_DIR)/run.new && mv -f $(LIB_DIR)/run.new $(LIB_DIR)/run
	ln -sfn -t $(ICON_DIR) $(abspath $(wildcard icons/*.svg))

.PHONY: all program check install dev-install
