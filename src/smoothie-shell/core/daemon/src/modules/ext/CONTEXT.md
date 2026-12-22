# ext: the installed extensions

Words: Extension, Manifest, Trigger, Hook (src/smoothie-shell/GLOSSARY.md). Decisions: docs/adr/0004
(pacman packages), 0005 (a unit core starts, on a socket core makes), 0007 (topics, commands and
hooks). The wire: INTERFACE 3.25i; an extension's program links `core/smoothie-ext` for it.

## Where an extension is

- Its manifest: `$SMOOTHIE_PREFIX/share/smoothie/extensions/ID/manifest.toml`, the folder's name is its
  id. Read once when core starts: topics are declared once per core start, so a live core
  restarts itself (`smoothie-core.service`, `installs.rs`) when the set of manifests differs from
  the one it started with. First the module's own loop ends each removed one's link and stops
  its units (the watcher waits for that): a link left running would reconnect and start the
  socket again, and the next core would never stop it. It looks again 2 s
  after the last change of the extensions folder's entries (`StateFileWatch::any_entry`, which
  also follows the folder coming into being) or the end of a pacman transaction (`db.lck`
  going): an upgrade rewrites `ID/manifest.toml` in place, and a new folder may come before its
  manifest; a transaction that changed no manifest goes no further. A pacman lock that can no
  longer be watched leaves the folder watch alone. While `store.job` holds a job that hasn't ended and the Store's backend is `ready`,
  the restart waits for it: the job survives the restart, but Settings would miss its end. A
  manifest that doesn't read leaves only its own extension out (logged).
- Its program: `$SMOOTHIE_PREFIX/lib/smoothie/extensions/ID/run`, started by `smoothie-ext@ID.service`.
- Its socket: `%t/smoothie-ext/ID.sock`, held by `smoothie-ext@ID.socket`. Connecting to it is the
  start (systemd starts the service on the first connection). When the socket isn't there,
  core starts the socket unit once and connects again.
- Its units are named with the id's dashes escaped as `systemd-escape` does
  (`smoothie-ext@my\x2dnotes.service`, `link::unit_instance`; an id holds only a-z, 0-9 and -,
  so no other character needs it): a dash in a unit or slice name means nesting to systemd, so the
  template's `%i` (escaped) names units and its slice and `%I` (the plain id) names paths. The
  `ext` topic publishes each one's `unit`, `slice` and `package`, so no other module rebuilds
  those names.

## On and off

`[extensions] off` in settings.toml lists the ids switched off (`ext.switch`; Activity's
`activity.feature` for an extension's surface hands over to it, which is why an extension may
not use `activity.feature`, nor any `ext.*`). An off extension gets no connection, so it is
never started, hooked or told anything; its topics keep their last value. Switching off writes
the list first (a failed write changes nothing), then closes the link: its sender goes, so the
commands already queued are passed on and the session ends as `Removed`; a link still running
after 2 s is cut. Only then are `smoothie-ext@ID.service` and its socket stopped, by a live core
only, so no reconnect can start them again; each stop job is waited for (at most 10 s), so a
quick on again can't meet a stop still queued. A unit that can't be stopped (no user manager) is
logged and the switch still counts: core starts an extension's socket only by connecting, so it
stays down from the next login on. Each extension runs in `app-smoothie\x2dextensions-ID.slice`
(a child of `app-smoothie\x2dextensions.slice`), which is how Activity counts it apart.

## Waking

- Both kinds are connected once when core starts, so each can publish what it has.
- `while-on`: connected again whenever its connection ends: at once after a run of 30 s or more,
  otherwise after 1 s, 5 s, 30 s, 2 min, then every 5 min (also when it didn't start), or at
  once for a command. systemd's own start limits still apply under that.
- `triggers`: after its connection ends, core watches the trigger folders (made when missing)
  and connects again at the first change in one, or when a command for it comes. A watched
  folder deleted or moved away is made and watched again at its path, which wakes nothing. While
  connected the changes are its own business, but one during a run means one more run after it;
  runs that keep ending in such a re-run wait the same 1 s, 5 s, 30 s... between them, and a run
  with no change during it resets that. A folder that can't be watched is logged and the rest
  still wake it.
- A pause before a retry ends early only for a command, never for a trigger.
- An extension decides by itself when it is idle and exits; core keeps the values it last
  published, so it publishes its empty state before it goes.

## What core checks

- Only `ext.ID.NAME` topics the manifest's `[topics]` names, in its kind (state: an object,
  list: an array); anything else is logged and dropped.
- Only verbs in `commands` reach it (`unknown` otherwise); only `[uses] commands` go from it to
  core (`denied` otherwise, answered on the wire). A manifest may not name an `ext.*` command:
  extensions don't call each other.
- Each connection is a `ctl` client of the hub of its own (`Hub::add_client`), and its calls to
  core come from that client (`Hub::ask_from`), never as core's own (client 0, `role: None`,
  which modules such as capture trust). Their args must be an object.
- A live core refuses every role to a peer in a `smoothie-ext@` unit (`role_check.rs`), and the unit
  can't see `%t/smoothie`, `%t/smoothie-dev`, `%t/smoothie-shell`, the front door `%t/smoothie-shell.sock` (a file
  of its own in `%t`) or `%t/smoothie-ext`. That keeps an honest extension to its socket; it is no
  wall against a hostile one (the user's bus, `systemd-run`, its own cgroup and the home folder
  are all open to it) until smoothie-box (`docs/EXTENSIONS-PUBLIC.md`). Other daemons' sockets in `%t` (smoothie-caret,
  smoothie-nightlight, smoothie-dictate) stay visible too. An unreadable `/proc/PID/cgroup` counts as an
  extension's.
- A line is at most 16 MiB (`util::lines`); a write to it that doesn't finish in 5 s (it stopped
  reading) ends the session.
- Inside one connection the extension is trusted with its own names only; any process of the
  user may connect to `%t/smoothie-ext/ID.sock` and speak as that extension, which gains it nothing
  over being a `ctl`.

## Its UI parts

`[[ui]] name, file, layer` (`layer` `bar` with `run = "start" | "end"` (start when left out) and `at = "first" | "last"` (last), `panel` or `card`) name
QML files beside the manifest (a bare name, `[A-Za-z][A-Za-z0-9_-]*.qml`, so nothing outside its
folder); at most one is on the bar. The `ext` topic lists every installed extension's parts with
those files' whole paths; the ui loads them. The bar part's surface is `ext.ID`, the extension's
id in the bar's default order (bar/CONTEXT.md, "Item runs"); a panel's or card's is
`ext.ID.NAME` (PanelSlot gives it that `name`, whatever the file says; a card is kept warm), so
`toggle ext.ID.panel` opens it and `ui.shown` tells the extension. No built-in id has a dot, so
none can clash. Settings > Bar draws an extension's item as its stand-in. The topic is published
on dev cores too: it starts nothing.

## Hooks and followed topics

- `[hooks] "POINT" = { KEY = [...] }`: each hook point (`hooks.rs`) names the keys that narrow
  what it sends, and a manifest must give each at least one value (`notify.incoming`: `apps`,
  matched against a notification's app name or desktop id, case aside), so an extension sees
  only what it named. Hooks belong to a live connection: hooked when it starts, unhooked when it
  ends, so an extension that isn't running is skipped, not started; a manifest with hooks must say
  `wake = "while-on"`, since waking a program takes longer than a hook is waited for. A hook asked
  but answered too late is forgotten at the next ask.
- `[uses] topics`: core topics (never `ext` or `ext.*`) sent whole on connecting and after each
  change. The session's own client watches them (`Hub::watch`), which counts as following: a topic
  made only while followed is made, and one with arguments is opened. A name core lacks is left out,
  with a warning.

## Shown

The surfaces in `ui.shown` named `ext.ID` or `ext.ID.*` are told to it on connecting and on every
change (`{"tell": {"shown": [...]}}`), so it can read what only a shown panel needs.

A dev core runs the module observing: it starts nothing and refuses every command.
