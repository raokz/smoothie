# smoothie-ext

What an extension's program links (modules/ext/CONTEXT.md in the daemon, INTERFACE 3.25i):
`wire` (the messages), `connection` (`Listener`, `connect`, `Core`, `Events`) and `util`, the
small helpers core and extensions share. Core's `util` re-exports `util`'s modules, so each is
written once.

## Text and number rules (util/py.rs)

Some logic and goldens depend on CPython's text and number rules, so py.rs copies them exactly
for the inputs that reach them: `str.isspace()` includes U+001C..U+001F; `splitlines()` breaks on \n,
\r, \r\n, \v, \f, \x1c, \x1d, \x1e, \x85, U+2028 and U+2029 with no empty last piece;
`int()`/`float()` take surrounding whitespace, one sign, and single underscores between digits
(Python also takes other scripts' digits and has no upper bound; neither reaches the sysfs
values and files read here, and an int past i64 is None); `float()` takes `inf`, `infinity` and
`nan` in any case; `round()` halves to even; `//` and `%` floor, the remainder taking the
divisor's sign; `sum()` of floats is Neumaier-compensated since Python 3.12, so it can differ
from a plain loop in the last bits; Rust's `{:.N}` rounds the exact binary value with halves to
even, as CPython does. `now_s` is wall-clock time and `mono` is monotonic time (which stops in suspend).

## Kernel files (util/sysfs.rs)

`text` reads a sysfs or procfs file stripped, `int` parses it with py.rs's `int`. Core re-exports
them from `util::sysfs`, and smoothie-power-state reads batteries and chargers with them.

## inotify (util/inotify.rs)

Reads until EAGAIN so one wake-up returns every event the kernel has.

## Ages (util/age.rs)
- Core publishes timestamps and the ui words them with `Format.ago` (ui/qml/design/base/Format.qml).
  `age::ago` exists only for text the ui cannot compose (launcher
  row subtitles); a test pins their wording to Format.ago. Change both together. From 7 days on
  `ago` is a date ("3 Nov" this year, "Mar 2025" older), in local time.
- `age::clock` (m:ss, h:mm:ss) is the daemon-only twin of `Format.clock`, for composite strings
  (a vpn status line, a calendar timer sub); lone durations are published as seconds.
- Byte sizes are never worded by the daemon: publish bytes, the ui uses `Format.bytes` (KB/MB/GB,
  SI, one decimal under 10) and `Format.bytesOf(done, total)` ("312 of 840 MB").

## Time asleep (util/clock.rs)

`time_asleep` is `CLOCK_BOOTTIME − CLOCK_MONOTONIC`: how long the machine was suspended since
boot. It grows only across a sleep, so a jump between two looks means the machine slept.
