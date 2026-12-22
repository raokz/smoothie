# clicks: a sound for every key press and click

`sounds` owns the choice and tells this module `clicks.set {"key": Cuts|null, "click":
Cuts|null, "volume": 0..1}`, where Cuts is `{"press": [path, ...], "release": [path, ...],
"space"|"enter"|"backspace"|"right": path}` (all but `press` optional; a sound without variants
is `{"press": [path]}`), at its start and on every change of the effective key or click sounds or
the System sounds volume; this module's start sends `sounds.clicks_started` so a restart of either side is
caught up (sounds/CONTEXT.md, "Clicks"). An empty `press` is
`bad_request`. The reply comes once every file is decoded (or with `unavailable` when ffmpeg
can't read one; nothing changes then). Not an acting command: it only plays sound, so a dev core
sounds presses too.

`Cuts` and `burst_wav` are shared with `sounds`: the catalog, the folder and the wire use the same
roles, and a Keys or Clicks preview is rendered here, with the engine's mapping, variation and
mixer, so it sounds like typing does.

## Off costs nothing

Off is both files null or a volume of 0, and it is the default. Then there is no thread, nothing
decoded, no library loaded and no device open (`tests/clicks.rs` checks the threads and
`/proc/PID/maps` of a core that only runs this module). Turning it off joins the thread, whose
end drops the plugin's socket, the ALSA output (which frees ALSA's parsed configuration and with it
the PipeWire plugin) and its dlopen handle: libasound and libpipewire leave the process's
maps.

While the session is locked the thread is stopped as well (followed through the `session`
topic). Besides keeping the lock screen silent, it means nothing of ours reads the keyboard
while a password is typed. The decoded sounds are kept, so unlocking starts at once.

`gamemode.mutes_clicks` (followed through the `gamemode` topic) stops it the same way: two
reasons for being quiet, either one is enough, and both are read again at start, so a restart
lands right. Nothing is written for it; the choice stays as `sounds` sent it, so the sounds
return by themselves when the flag drops.

## Hearing presses (the smoothie-clicks plugin)

- Hyprland tells us, through its `smoothie-clicks` plugin (src/hypr/plugins/smoothie-clicks/README.md: the
  socket, its message, what it leaves out). Core opens no input device and is in no group for it
  (docs/PRIVILEGE-RULES.md). `presses.rs` connects while the thread runs, which is what makes the
  plugin listen to keys at all.
- A message says down or up, what kind of key or button it is and a number that pairs a release with
  its press, never which key. Key repeat and typing from virtual keyboards never arrive; a touchpad
  tap is the click Hyprland makes of it.
- No socket (the plugin isn't loaded, or is being reloaded by an update): the thread watches
  Hyprland's folder with inotify until it is moved into place, so there is no retry timer. The watch
  is there before the connection is tried, so a socket that comes in between is seen.

## Playing (ALSA, not a player per press)

- A press must sound within a few tens of milliseconds and presses overlap, so one output stream
  is mixed here. A `pw-play` per press would be a process and a new PipeWire stream per key,
  and just opening a stream takes 35-250 ms (below).
- ALSA's `default` device is pipewire-alsa (in packages.txt), dlopened.
  `snd_pcm_set_params` with 20 ms of latency gives a 5 ms period; one period is mixed and
  written at a time, the blocking write paces the loop.
- The stream is stopped (`snd_pcm_drop`) 2 s after the last press with nothing still ringing:
  a stopped stream is an idle PipeWire node (pw-top shows it `I`), so the graph stops and
  WirePlumber suspends the card as usual. It stays connected for a minute so the next burst of
  typing starts at once: restarting a stopped stream took under 0.2 ms to take the first period,
  while opening one took 35-125 ms with the card awake and ~250 ms with it asleep. After a
  minute of no presses it is closed (its connection is ~3 PipeWire threads and ~5 MB, mostly
  the plugin's libraries). A write that fails (PipeWire restarted) closes it; the next press
  opens a new one.
- Samples are decoded once per path with `ffmpeg -f s16le -ar 48000 -ac 2`, at most 1 s each,
  and kept while the choice holds (a path in several roles is decoded once). A key pack is ~19
  cuts of 50-100 ms: ~160 KB of samples while on (157 KB for the brown ABS pack).
- The stream is `PipeWire ALSA [smoothie-core]`. WirePlumber would restore a stored volume onto it;
  `smoothie/.config/pipewire/client.conf.d/smoothie-core.conf` (setup.sh keeps that folder real) gives
  streams of the `smoothie-core` binary `state.restore-props = false`, so it stays at 1.0 and the
  engine's gain is the only volume, and `smoothie.system-sound = true`, which keeps it out of the
  Sound panel's Apps (sounds/CONTEXT.md, "Playing"). The ALSA device string can't carry that property (pcm
  pipewire takes only its fixed fields), and `PIPEWIRE_ALSA` in core's environment would reach
  every program core starts.

## Which cut a press plays

- A press plays a random cut of the press pool (one switch, many recordings). Space, Enter (the
  keypad's too), Backspace and the right button play their own cut when the pack has one. A key
  can't keep one voice: that would take knowing which key it is.
- Its release plays the release cut at the index its press drew, or a random one when the release
  pool is shorter, at 0.6 of the press's gain; no release cuts, no sound.
- Keys with their own feedback (volume, brightness, media, power, F13-F24) make no sound: the plugin
  leaves them out.
- Every strike varies: gain ±10 %, rate ±2 % (pitch and length together), drawn per voice. The
  mixer resamples each voice by linear interpolation between frames at its own rate; mixing
  60 s of 16 strikes a second took 46 ms (0.08 % of a core).

## Measured

- With any stream playing PipeWire's graph runs: +0.74 W (8.76 vs 8.02 W).
- PipeWire's CPU with a 5 ms-period stream open, summed over its processes (the daemon, the
  effects front and the effects chain): through `default` 3.85 % of a core
  (1.80 + 0.35 + 1.70); linked straight to the speaker (`node.autoconnect = false` and our
  own links) 1.85 %. The direct
  link is not used: WirePlumber has no per-stream way past a smart filter (audio/CONTEXT.md),
  so it needs links made by hand that follow the default device, and it skips the
  speaker tuning (its input gain alone is -8 dB), so clicks would sound different from
  everything else.
- Press to sound: `snd_pcm_delay` at a press is 36-38 ms with the stream running (our 20 ms
  buffer, kept full by the blocking write, plus PipeWire's side), plus up to one 5 ms period
  before the press is read. The first press after the card fell asleep (5 s after the stream
  stopped) also waits for the card to wake.
- The thread: 1-2 % of a core while a stream plays (8 presses a second), nothing at rest.
