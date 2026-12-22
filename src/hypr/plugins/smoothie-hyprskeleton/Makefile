# Build:   make
# Install: make install   (to $(DESTDIR)$(PREFIX)/lib/smoothie/plugins, PREFIX /usr unless given; safe while loaded)
# Load:    hyprctl plugin load $SMOOTHIE_PREFIX/lib/smoothie/plugins/smoothie-hyprskeleton.so
# Rebuild after every Hyprland update; a stale build refuses to load (no crash).

CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
# Default symbol visibility is required: Hyprland's globals (g_layoutManager etc.)
# are C++ inline variables in its headers, and only resolve to the running
# compositor's copies when visible. Each plugin keeps its names in its own named namespace (smoothie_hyprskeleton).
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
PKGS     = pixman-1 libdrm hyprland hyprgraphics pangocairo libinput libudev wayland-server xkbcommon
PREFIX  ?= /usr
DEST     = $(DESTDIR)$(PREFIX)/lib/smoothie/plugins

all: smoothie-hyprskeleton.so

# Rebuild whenever Hyprland changes. The stamp is a copy of version.h, refreshed
# only when its contents differ (pacman keeps the package's file dates).
HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

SRC := $(wildcard *.cpp)
HDR := $(wildcard *.hpp)
SHARED := $(wildcard ../shared/smoothie_hypr/*.hpp)

FEEL_NAMES = ENTER LEAVE FADE FIT LEAVE_LIMIT_MS
include ../shared/feels.mk

smoothie-hyprskeleton.so: $(SRC) $(HDR) feels.hpp $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) $(SRC) -o $@ `pkg-config --cflags $(PKGS)`

install: smoothie-hyprskeleton.so
	install -C -Dm755 smoothie-hyprskeleton.so $(DEST)/smoothie-hyprskeleton.so

clean:
	rm -f smoothie-hyprskeleton.so feels.hpp $(HYPR_STAMP)

.PHONY: all install clean
