CLANG  ?= clang
CFLAGS = -target x86_64-unknown-windows -std=c11 -O2 -ffreestanding -fshort-wchar -mno-red-zone \
         -fno-stack-protector -Wall -Wextra -Wconversion -Werror
LDFLAGS = -target x86_64-unknown-windows -nostdlib -fuse-ld=lld \
          -Wl,-entry:efi_main -Wl,-subsystem:efi_application -Wl,-timestamp:0
PREFIX ?= /usr
EFI     = $(DESTDIR)$(PREFIX)/lib/smoothie/efi

all: windows.efi

%.efi: %.c efi.h
	$(CLANG) $(CFLAGS) $(LDFLAGS) -I. -o $@ $<

install: windows.efi
	install -C -Dm644 windows.efi $(EFI)/windows.efi

# needs qemu, OVMF and mtools
tests/planted.efi: windows.c

check: windows.efi tests/fake-windows.efi tests/planted.efi
	tests/run

clean:
	rm -f windows.efi tests/*.efi

.PHONY: all install check clean
