DESTDIR ?=
THEME = $(DESTDIR)/usr/share/plymouth/themes/smoothie
HOOKS = $(DESTDIR)/usr/share/libalpm/hooks

install:
	install -Dm644 -t $(THEME) smoothie.plymouth smoothie.script
	install -Dm644 -t $(THEME)/1x 1x/*.png
	install -Dm644 -t $(THEME)/2x 2x/*.png
	install -Dm644 smoothie-plymouth.hook $(HOOKS)/91-smoothie-plymouth.hook

.PHONY: install
