# Glossaries

- [smoothie-shell](src/smoothie-shell/GLOSSARY.md): the desktop shell (core, the bar and its panels,
  launcher, lens, lock screen, notifications, Settings, Files) and the apps on its design system,
  such as the Store and the Calculator. Words for all of Smoothie (Smoothie, Update, Feature) are here.
- [smoothie-camera](src/smoothie-camera/GLOSSARY.md): every camera, its presets and look, and the camera
  key (Fn+F11); the gate, the indicator and auto framing are planned and marked so.
- [smoothie-link](src/smoothie-link/GLOSSARY.md): phones and tablets: pairing, reach, the link, the
  app, and what moves over it (files, clipboard, sound, camera, extend, pointer sharing).
- [smoothie-inbox](src/smoothie-inbox/GLOSSARY.md): the Inbox: accounts, views, chats, messages,
  replies, reactions, polls, Status posts and mail.
- [hypr](src/hypr/GLOSSARY.md): the Hyprland plugins: swipe, throw and park, morph, shake,
  pointer glide, the click dent, drag reports, the placeholder card, the caret, window glass
  with all its presets, and the Copilot key.
- [smoothie-nightlight](src/smoothie-nightlight/GLOSSARY.md): the Night Light: schedule, warmth, ramps
  and holds.
- [smoothie-dictate](src/smoothie-dictate/GLOSSARY.md): hold-to-talk dictation: the pill, units of
  speech, cleanup, the word list, snippets and hearing.
- [smoothie-undo](src/smoothie-undo/GLOSSARY.md): taking back a system update: the undo point, tries,
  the check, cut-off updates.
- [smoothie-iso](src/smoothie-iso/GLOSSARY.md): building the ISO: build root, bundle, pack and the live
  session.
- [smoothie-hw](src/smoothie-hw/GLOSSARY.md): hardware fixes, the packages only matching machines get,
  and their matches.
- [smoothie-plymouth](src/smoothie-plymouth/GLOSSARY.md): the start-up screens before the disk opens:
  the splash, the mark, the horizon, the disk passphrase, the recovery key and the resolve.

## How they connect

- smoothie-shell is the face of the others: its core has a module per project (camera, link,
  inbox, dictate, the night light), and its UI draws their panels, pages and notifications.
  A word shown there is still defined by the project that owns the concept.
- smoothie-camera takes the phones and tablets smoothie-link offers as cameras; smoothie-shell draws its
  Settings > Camera page and its indicator.
- smoothie-link's drag shelf and Devices panel live in smoothie-shell; its direct group shares the Wi-Fi
  card with smoothie-shell's hotspot.
- hypr shares the overview's pinch and the feels with smoothie-shell, and its window glass is what
  the shell's glass surfaces ask Hyprland for.
- smoothie-dictate types through hypr's smoothie-caret input-method program (the caret plugin only
  reports where the caret is) and hears recordings for smoothie-shell's lyrics.
- smoothie-inbox is drawn by smoothie-shell's Inbox panels and window; its accounts, chats and
  notifications reach the shell through the core's inbox module.
- smoothie-iso's build root is Smoothie's published packages (the `smoothie` meta package from [smoothie]), the
  same packages every machine updates by.
- smoothie-undo's Notification is a smoothie-shell notification; it expects the disk layout and boot image
  the installer makes, which smoothie-iso's build root will carry.
