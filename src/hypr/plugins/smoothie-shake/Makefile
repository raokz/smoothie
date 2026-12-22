
CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
PKGS     = pixman-1 libdrm hyprland libinput libudev wayland-server xkbcommon xcursor hyprcursor librsvg-2.0 cairo
PREFIX  ?= /usr
DEST     = $(DESTDIR)$(PREFIX)/lib/smoothie/plugins

SRC := $(wildcard *.cpp)
HDR := $(wildcard *.hpp)
SHARED := $(wildcard ../shared/smoothie_hypr/*.hpp)

all: smoothie-shake.so

HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

smoothie-shake.so: $(SRC) $(HDR) $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) $(SRC) -o $@ `pkg-config --cflags $(PKGS)` `pkg-config --libs xcursor hyprcursor librsvg-2.0 cairo`

install: smoothie-shake.so
	install -C -Dm755 smoothie-shake.so $(DEST)/smoothie-shake.so

clean:
	rm -f smoothie-shake.so $(HYPR_STAMP)

.PHONY: all install clean
