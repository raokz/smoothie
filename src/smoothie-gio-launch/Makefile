CC     ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c11 -Wall -Wextra -Wconversion
PREFIX ?= /usr
LIBEXEC = $(DESTDIR)$(PREFIX)/lib/smoothie/libexec

all: smoothie-gio-launch

smoothie-gio-launch: launch.c
	$(CC) $(CFLAGS) -s -o $@ $<

install: smoothie-gio-launch
	install -Dm755 smoothie-gio-launch $(LIBEXEC)/smoothie-gio-launch

clean:
	rm -f smoothie-gio-launch

.PHONY: all install clean
