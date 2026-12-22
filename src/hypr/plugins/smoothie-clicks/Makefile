
CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
PKGS     = pixman-1 libdrm hyprland libinput libudev wayland-server xkbcommon
PREFIX  ?= /usr
DEST     = $(DESTDIR)$(PREFIX)/lib/smoothie/plugins

SRC := $(wildcard *.cpp)
HDR := $(wildcard *.hpp)
SHARED := $(wildcard ../shared/smoothie_hypr/*.hpp)

all: smoothie-clicks.so

HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

smoothie-clicks.so: $(SRC) $(HDR) $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) $(SRC) -o $@ `pkg-config --cflags $(PKGS)`

../smoothie-copilot/rig/fake-keyboard.so:
	$(MAKE) -C ../smoothie-copilot rig/fake-keyboard.so

rig-test: smoothie-clicks.so ../smoothie-copilot/rig/fake-keyboard.so
	./rig/run

install: smoothie-clicks.so
	install -C -Dm755 smoothie-clicks.so $(DEST)/smoothie-clicks.so

clean:
	rm -f smoothie-clicks.so $(HYPR_STAMP)

.PHONY: all install clean rig-test
