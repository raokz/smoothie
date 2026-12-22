# Holds on sleep

- `power.inhibit` is core's own keep-awake, not a logind inhibitor. Its limits (3 h, a low
  battery, 90 °C under a shut lid) must override a hold, and a logind block lock only gives way
  to `ignore-inhibit`, which would override every app's lock too. Logind's idle inhibitor would
  also stop hypridle's lock step. Stay Awake (`../awake.rs`) is the screen's, and stays logind.
- A hold's `icon` is a theme icon's name only (letters, digits, `.`, `_`, `-`, no leading dot,
  at most 64), never a path: a holder can't make the lock screen open a file of its choosing.
- A hold ends with its client's connection (`Hub::client_gone`), so a crashed holder never keeps
  the laptop up. Core's own `hub.ask` has no connection and is refused: a module that holds
  makes a client of its own and drops it with itself; an extension holds through its own connection.
- Sleep is due only when something asks: hypridle's sleep step (`smoothie-idle-sleep` sends
  `send power idle-sleep`; with no core it sleeps itself) or arrangement under a held lid.
  Nothing polls while nothing is due; the 30 s limit check runs only while sleep is due and held.
- The power key (`smoothie-power-key` sends `send power key`) asks no hold, as before: on a machine
  with a battery of its own (`Sys::batteries`, the rule the rest of power uses) it sleeps at
  once; without one (a desktop, a VM) it toggles the `session` panel, the power menu.
- What is due decides which holds count: an idle sleep waits on any hold, a shut lid only on
  holds with `lid`. A shut lid that comes while idle sleep is due makes it the stricter one.
  hypridle's `back` ends only an idle sleep; the lid opening (`arrangement.lid`, followed, and
  read again at start) ends a shut lid's.
- Holds and what is due live in `Power`, not the watcher, so a module restart keeps them and
  hold ids never repeat (`KeptHolds`, put back by the watcher's `Drop`).
- The front door is one-way: if power is restarting when `send power idle-sleep` comes, that
  sleep is lost until hypridle's next idle. Power never changes a hold: whether a lid hold lasts
  one shut is its holder's choice.
