# smoothie-clicks

Tells smoothie-core that a key or a mouse button went down or up, so key and click sounds play
without core reading the keyboard. Reading it takes the `input` group, which would let every
program the person runs read every key (docs/PRIVILEGE-RULES.md); Hyprland has the keys already.

## What it says

`$XDG_RUNTIME_DIR/hypr/INSTANCE/.clicks.sock`, a `SOCK_SEQPACKET` socket. One message of 4
bytes per strike, nothing else and nothing back:

| Byte | Meaning |
|---|---|
| 0 | kind: 0 a key, 1 Space, 2 Enter (keypad's too), 3 Backspace, 4 a button, 5 the right button |
| 1 | 0 down, 1 up |
| 2-3 | pair, this machine's byte order: a counter, the same for a press and its release |

Never which key: letters, digits, modifiers and the rest are all kind 0, and the pair only counts.
A sound pack has cuts of its own for Space, Enter and Backspace, so those are named. What a
listener does learn is when keys are struck and where words end.

- **Nobody listening, nothing heard.** The key and button listeners exist only while something is
  connected, and core connects only while key or click sounds are on and not muted.
- **Never while locked.** Asked of Hyprland at every key, whoever is listening.
- **Only keys pressed by hand.** Dictation and other programs type through virtual keyboards; a key
  counts when a real keyboard holds it. Clicks from a virtual pointer do count.
- Volume, brightness, media and F13-F24 keys are left out: they have feedback of their own.

The socket sits in Hyprland's own folder, which is the person's alone. A sandboxed app can't reach
it. Their other programs can, as they can Hyprland's control socket.

## Trying it

`make rig-test` runs it in a private Hyprland (`../shared/rig`) with smoothie-copilot's scripted
keyboard and the rig's pointer.

An error in a handler turns the plugin off with a notification: the sounds stop, nothing else does.
