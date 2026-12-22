CC     ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c11 -Wall -Wextra -Wconversion $(shell pkg-config --cflags gio-unix-2.0)
LIBS    = $(shell pkg-config --libs gio-unix-2.0)
PREFIX ?= /usr
LIBEXEC = $(DESTDIR)$(PREFIX)/lib/smoothie/libexec

all: smoothie-mount

smoothie-mount: mount.c
	$(CC) $(CFLAGS) -s -o $@ $< $(LIBS)

install: smoothie-mount
	install -C -Dm755 smoothie-mount $(LIBEXEC)/smoothie-mount

clean:
	rm -f smoothie-mount

.PHONY: all install clean
