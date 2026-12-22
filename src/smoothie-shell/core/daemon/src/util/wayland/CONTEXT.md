# A small Wayland client

For the protocols that only send a few events (`session`'s lock notifier, `power`'s input idle
signal), with the wire format written out, so no libwayland. `Connection::open` lists the globals
and returns once the compositor has named them all; `bind` is `Unsupported` without the interface
at the version asked for. The caller picks its object ids from `FIRST_FREE_OBJECT` up, fixed, as
nothing is ever destroyed: each follower has a connection of its own and drops it whole. It can't
pass file descriptors.
