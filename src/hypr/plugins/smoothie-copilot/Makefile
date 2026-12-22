# Build:     make
# Install:   make install   (to $(DESTDIR)$(PREFIX)/lib/smoothie/plugins, PREFIX /usr unless given; safe while loaded)
# Test:      make test      (the sequence, without Hyprland)
# Rig test:  make rig-test  (a private headless Hyprland and a scripted keyboard: rig/run)
# Rebuild after every Hyprland update; a stale build refuses to load (no crash).

CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
# Default symbol visibility is required: Hyprland's globals are C++ inline variables in its
# headers, and only resolve to the running compositor's copies when visible (smoothie-press/Makefile).
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
TESTFLAGS = -O1 -std=c++2b -Wall -Wextra
PKGS      = pixman-1 libdrm hyprland libinput libudev wayland-server xkbcommon
PREFIX   ?= /usr
DEST      = $(DESTDIR)$(PREFIX)/lib/smoothie/plugins

SRC    := $(wildcard *.cpp)
HDR    := $(wildcard *.hpp)
SHARED := $(wildcard ../shared/smoothie_hypr/*.hpp)

all: smoothie-copilot.so

HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

smoothie-copilot.so: $(SRC) $(HDR) $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) $(SRC) -o $@ `pkg-config --cflags $(PKGS)`

test/sequence_test: test/sequence_test.cpp sequence.cpp sequence.hpp Makefile
	$(CXX) $(TESTFLAGS) test/sequence_test.cpp sequence.cpp -o $@

test: test/sequence_test
	./test/sequence_test

rig/fake-keyboard.so: rig/fake_keyboard.cpp $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) rig/fake_keyboard.cpp -o $@ `pkg-config --cflags $(PKGS)`

rig-test: smoothie-copilot.so rig/fake-keyboard.so
	./rig/run

install: smoothie-copilot.so
	install -C -Dm755 smoothie-copilot.so $(DEST)/smoothie-copilot.so

clean:
	rm -f smoothie-copilot.so test/sequence_test rig/fake-keyboard.so $(HYPR_STAMP)

.PHONY: all install clean test rig-test
