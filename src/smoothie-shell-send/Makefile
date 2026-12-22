# smoothie-shell-send: the ~1 ms way to talk to the running shell, either one (send.c).
# `make install PREFIX=... DESTDIR=...` puts it in $(PREFIX)/bin (PREFIX /usr unless given).
CC     ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c11 -Wall -Wextra -D_DEFAULT_SOURCE
PREFIX ?= /usr
BIN     = $(DESTDIR)$(PREFIX)/bin

all: smoothie-shell-send

smoothie-shell-send: send.c
	$(CC) $(CFLAGS) -s -o $@ $<

install: smoothie-shell-send
	install -Dm755 smoothie-shell-send $(BIN)/smoothie-shell-send

clean:
	rm -f smoothie-shell-send

.PHONY: all install clean
