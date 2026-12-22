PREFIX           ?= /usr
DESTDIR          ?=
CACHE             = $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/smoothie
CARGO_TARGET_DIR ?= $(CACHE)/shell-core-target
UI_BUILD          = $(CACHE)/shell-ui-build
CORE_BINARIES     = smoothie-core smoothie-core-ctl smoothie-recolour smoothie-depth smoothie-cleanup smoothie-pinentry smoothie-store
CORE_HELPERS      = smoothie-share-picker
BIN_DIR           = $(DESTDIR)$(PREFIX)/bin
LIBEXEC_DIR       = $(DESTDIR)$(PREFIX)/lib/smoothie/libexec
SHARE_DIR         = $(DESTDIR)$(PREFIX)/share/smoothie

all: core ui

core:
	cd core && cargo build --release --locked --target-dir $(CARGO_TARGET_DIR) $(addprefix -p ,$(CORE_BINARIES) $(CORE_HELPERS))

ui-tree:
	grep -qsx 'CMAKE_HOME_DIRECTORY:INTERNAL=$(CURDIR)/ui' $(UI_BUILD)/CMakeCache.txt || rm -rf $(UI_BUILD)
	cmake -S ui -B $(UI_BUILD) -G Ninja -DCMAKE_BUILD_TYPE=Release \
		-DCMAKE_EXE_LINKER_FLAGS_RELEASE=-s -DCMAKE_SHARED_LINKER_FLAGS_RELEASE=-s -DCMAKE_MODULE_LINKER_FLAGS_RELEASE=-s \
		-DSMOOTHIE_UI_QML_CACHEGEN=on -DSMOOTHIE_UI_RIG=off >/dev/null

ui: ui-tree
	cmake --build $(UI_BUILD)

calculator: ui-tree
	cmake --build $(UI_BUILD) --target smoothie-calculator

install-calculator: calculator
	DESTDIR=$(DESTDIR) cmake --install $(UI_BUILD) --prefix $(PREFIX) --component calculator

install-data:
	install -C -Dm644 ui/qml/settings/index.json $(SHARE_DIR)/settings-index.json
	install -C -Dm644 ui/feels.json $(SHARE_DIR)/feels.json

install: all install-data
	install -C -Dm755 -t $(BIN_DIR) $(addprefix $(CARGO_TARGET_DIR)/release/,$(CORE_BINARIES))
	install -C -Dm755 -t $(LIBEXEC_DIR) $(addprefix $(CARGO_TARGET_DIR)/release/,$(CORE_HELPERS))
	DESTDIR=$(DESTDIR) cmake --install $(UI_BUILD) --prefix $(PREFIX)

.PHONY: all core ui-tree ui calculator install-calculator install-data install
