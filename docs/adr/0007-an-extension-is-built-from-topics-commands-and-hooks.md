# An extension is built from topics, commands and hooks

Moving Claude out of core showed every case it needed from core (keeping the laptop awake,
quieting notifications already known about, finding a window) turning into a mechanism of its
own. Instead the contract is three general primitives, and each case is built from them:
**topics** it follows (`[uses] topics`), **commands** it calls (`[uses] commands`), and
**hooks**: a core event sent to a running extension before it happens, answered `pass`,
`cancel` or `wait` (ask again shortly); no answer in time is `pass`. The manifest lists each
hook and narrows what it is sent (`notify.incoming` only for the apps it names). Its UI parts
are files on named layers (`bar`, `panel`, `card`, `background`), not fixed slots. A program
links one crate, `smoothie-ext` (the wire and the serving loop), never core's own code, so core can
change inside without breaking an extension.

Keeping the laptop awake is the command `power.inhibit {what, why}`, held until released or the
connection ends; core owns when sleep is due and the limits that override a hold. logind's own
block locks lost: Smoothie's limits couldn't override them without ignore-inhibit through polkit,
and an idle lock would also stop the screen locking.
