# An extension's program runs as a unit core starts by connecting to its socket

An extension's background part needs its own process (a crash or a slow extension must not take
core down) and must cost nothing while unused. Each runs as the user unit `smoothie-ext@ID.service`
behind `smoothie-ext@ID.socket`, which systemd holds: core connecting is the start, on a trigger
its manifest names (a path changing) or at once for one that runs while on, because it must
hold a connection; the extension exits by itself when idle. On that connection core refuses
any name outside `ext.ID.*` and any core command the manifest doesn't list. The unit hides
core's sockets, the front door and smoothie-ui's, and core refuses every role to a peer in a
`smoothie-ext@` unit, so the extension's socket is its way to core. This keeps an honest
extension inside its names; it is no wall against a hostile one until smoothie-box (the user's bus
is still open to it, and with it `systemd-run`), which is why every extension is ours for now (what opens it to others:
`docs/EXTENSIONS-PUBLIC.md`).
Another process of the user that connects there speaks as that extension, which gains it
nothing over being a `ctl`.

The losing options: an Extension role on core's main socket (any process of the user can claim
a role, and the extension would run whether used or not); loading extensions into core (no
stable Rust ABI, one crash ends everything); WASM inside core (a large runtime, and core would
still do the file watching for it); one shared host for all extensions (one bad extension stops
the rest); a plain child of core, which lost to the unit because Activity, logs,
restart on crash and the later smoothie-box sandbox all work on units.

Status: accepted, 2026-12-17.
