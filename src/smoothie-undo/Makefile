DESTDIR ?=

install:
	install -Dm755 smoothie-undo $(DESTDIR)/usr/lib/smoothie-undo/smoothie-undo
	install -Dm644 smoothie-undo-prepare.hook $(DESTDIR)/usr/share/libalpm/hooks/00-smoothie-undo-prepare.hook
	install -Dm644 smoothie-undo-arm.hook $(DESTDIR)/usr/share/libalpm/hooks/zzz-smoothie-undo-arm.hook
	install -Dm644 smoothie-undo-removals.hook $(DESTDIR)/usr/share/libalpm/hooks/00-smoothie-undo-note-removals.hook
	install -Dm644 smoothie-undo-held.hook $(DESTDIR)/usr/share/libalpm/hooks/zzz-smoothie-undo-held.hook
	install -Dm644 -t $(DESTDIR)/usr/lib/systemd/system smoothie-undo-check.service smoothie-undo-after.service smoothie-undo-mark.service smoothie-undo-give-back.service smoothie-undo-initrd.service smoothie-undo-sleep.service
	for target in hibernate hybrid-sleep suspend-then-hibernate; do \
		install -dm755 $(DESTDIR)/usr/lib/systemd/system/$$target.target.wants && \
		ln -sf ../smoothie-undo-sleep.service $(DESTDIR)/usr/lib/systemd/system/$$target.target.wants/smoothie-undo-sleep.service || exit 1; \
	done
	install -dm755 $(DESTDIR)/usr/lib/systemd/system/sysinit.target.wants
	ln -sf ../smoothie-undo-mark.service $(DESTDIR)/usr/lib/systemd/system/sysinit.target.wants/smoothie-undo-mark.service
	install -dm755 $(DESTDIR)/usr/lib/systemd/system/boot-complete.target.requires
	ln -sf ../smoothie-undo-check.service $(DESTDIR)/usr/lib/systemd/system/boot-complete.target.requires/smoothie-undo-check.service
	install -dm755 $(DESTDIR)/usr/lib/systemd/system/multi-user.target.wants
	ln -sf ../smoothie-undo-after.service $(DESTDIR)/usr/lib/systemd/system/multi-user.target.wants/smoothie-undo-after.service
	install -Dm644 initcpio-install $(DESTDIR)/usr/lib/initcpio/install/smoothie-undo
	[ -e $(DESTDIR)/etc/smoothie-undo/watch ] || install -Dm644 watch $(DESTDIR)/etc/smoothie-undo/watch
	install -Dm644 -t $(DESTDIR)/usr/lib/smoothie-undo/watch.d watch.d/smoothie.conf
	install -dm755 $(DESTDIR)/etc/smoothie-undo/watch.d
	install -Dm644 smoothie-undo-now.service $(DESTDIR)/usr/lib/systemd/system/smoothie-undo-now.service
	install -Dm644 smoothie-undo-cancel.service $(DESTDIR)/usr/lib/systemd/system/smoothie-undo-cancel.service
	install -Dm644 emergency.service.d/smoothie-undo.conf $(DESTDIR)/usr/lib/systemd/system/emergency.service.d/smoothie-undo.conf
	install -Dm644 -t $(DESTDIR)/usr/lib/systemd/user smoothie-undo-notice.path smoothie-undo-notice.service
	install -dm755 $(DESTDIR)/usr/lib/systemd/user/graphical-session.target.wants
	ln -sf ../smoothie-undo-notice.path $(DESTDIR)/usr/lib/systemd/user/graphical-session.target.wants/smoothie-undo-notice.path
	install -Dm644 50-smoothie-undo.rules $(DESTDIR)/usr/share/polkit-1/rules.d/50-smoothie-undo.rules
	install -Dm644 com.smoothielinux.undo.policy $(DESTDIR)/usr/share/polkit-1/actions/com.smoothielinux.undo.policy
	install -Dm644 sysctl.conf $(DESTDIR)/usr/lib/sysctl.d/50-smoothie-undo.conf
	[ -n "$(DESTDIR)" ] || systemctl daemon-reload
	[ -n "$(DESTDIR)" ] || mkinitcpio -P

.PHONY: install
