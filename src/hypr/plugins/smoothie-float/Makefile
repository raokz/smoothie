CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
PKGS     = pixman-1 libdrm hyprland libeis-1.0 libinput libudev wayland-server xkbcommon
PREFIX  ?= /usr
DEST     = $(DESTDIR)$(PREFIX)/lib/smoothie/plugins

SRC    := $(wildcard *.cpp controls/*.cpp)
HDR    := $(wildcard *.hpp controls/*.hpp)
SHARED := $(wildcard ../shared/smoothie_hypr/*.hpp)

all: smoothie-float.so

FEEL_NAMES = ENTER LEAVE FADE UNFOLD
include ../shared/feels.mk

HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

smoothie-float.so: $(SRC) $(HDR) feels.hpp $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) $(SRC) -o $@ `pkg-config --cflags $(PKGS)`

install: smoothie-float.so
	install -C -Dm755 smoothie-float.so $(DEST)/smoothie-float.so

clean:
	rm -f smoothie-float.so feels.hpp $(HYPR_STAMP)

.PHONY: all install clean
