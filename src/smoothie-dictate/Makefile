# The dictation code in lib/smoothie/dictate: the smoothie_dictate package and install.sh, which makes
# each account's venv and fetches its models when dictation is turned on (smoothie-dictate install)
PREFIX ?= /usr
DEST    = $(DESTDIR)$(PREFIX)/lib/smoothie/dictate

install:
	install -Dm755 -t $(DEST) install.sh
	install -Dm644 -t $(DEST) fetch.py requirements.txt
	install -Dm644 -t $(DEST)/smoothie_dictate smoothie_dictate/*.py
	install -Dm644 -t $(DEST)/tests tests/*.txt

.PHONY: install
