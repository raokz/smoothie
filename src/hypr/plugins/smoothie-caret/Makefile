# smoothie-caret: where the text caret is, for smoothie-emoji (see main.c and plugin.cpp).
#   smoothie-caret      tiny input method that makes apps report their caret ($(PREFIX)/bin, smoothie-caret.service)
#   smoothie-caret.so   Hyprland plugin: `hyprctl smoothiecaret` ($(PREFIX)/lib/smoothie/plugins, hypr smoothie-caret.lua)
# Build:   make
# Install: make install [PREFIX=/usr] [DESTDIR=...]   (safe while loaded)
# Rebuild after every Hyprland update; a stale plugin refuses to load (no crash).
# input-method-unstable-v2.xml is vendored: wayland-protocols doesn't ship it (it's from wlroots/Purism).

CC       ?= cc
CFLAGS   ?= -O2
CFLAGS   += -std=c11 -Wall -Wextra
CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
# Default symbol visibility is required (see src/hypr/plugins/smoothie-press/Makefile).
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
PKGS      = pixman-1 libdrm hyprland pangocairo libinput libudev wayland-server xkbcommon
PREFIX   ?= /usr
BIN       = $(DESTDIR)$(PREFIX)/bin
PLUGINS   = $(DESTDIR)$(PREFIX)/lib/smoothie/plugins
SHARED   = $(wildcard ../shared/smoothie_hypr/*.hpp)

all: smoothie-caret smoothie-caret.so

input-method-unstable-v2-client-protocol.h: input-method-unstable-v2.xml
	wayland-scanner client-header $< $@

input-method-unstable-v2-protocol.c: input-method-unstable-v2.xml
	wayland-scanner private-code $< $@

smoothie-caret: main.c input-method-unstable-v2-protocol.c input-method-unstable-v2-client-protocol.h Makefile
	$(CC) $(CFLAGS) -I. main.c input-method-unstable-v2-protocol.c -o $@ `pkg-config --cflags --libs wayland-client`

# Rebuild whenever Hyprland changes. Not by version.h's mtime: pacman keeps the
# package's file dates, so an updated header can look older than the last build.
# The stamp is a copy of version.h, refreshed (new mtime) only when its contents differ.
HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

smoothie-caret.so: plugin.cpp $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) plugin.cpp -o $@ `pkg-config --cflags $(PKGS)`

install: smoothie-caret smoothie-caret.so
	install -Dm755 smoothie-caret $(BIN)/smoothie-caret
	install -C -Dm755 smoothie-caret.so $(PLUGINS)/smoothie-caret.so

clean:
	rm -f $(HYPR_STAMP) smoothie-caret smoothie-caret.so input-method-unstable-v2-client-protocol.h input-method-unstable-v2-protocol.c

.PHONY: all install clean
