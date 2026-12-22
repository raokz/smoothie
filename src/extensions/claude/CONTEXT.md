# claude: the Claude Code sessions, and going to them

An extension (modules/ext/CONTEXT.md in core, INTERFACE 3.25i): `smoothie-ext-claude` is its `run`.
It links only `core/smoothie-ext` (helpers shared with core under `smoothie_ext::util`), nothing else of
core's code. Its own cargo workspace (`[workspace]` in `Cargo.toml`), with core's lints copied
in. Goldens in `goldens/claude.jsonl`.

## The program and the wire

- `main.rs` takes the socket systemd passed (`Listener::from_systemd`), accepts one connection,
  serves it until core hangs up, then exits 0; the socket unit starts a fresh run on the next
  connection. Logs go to stderr (the journal), at info unless `SMOOTHIE_EXT_LOG` says otherwise.
- `serve(core, events, &places)` (lib.rs) is the whole program; tests drive it over
  `smoothie_ext::connect` on a socket pair.
- Published (core names them `ext.claude.NAME`): `sessions` (list), `summary` and `popup`
  (states).
- Its verbs (`Event::Call`, op without prefix): `jump`, `mark_seen`, `later`, `lid_awake`; codes
  `bad_request`, `failed`, `unknown`. A running extension always acts: a dev core never starts
  one.
- Followed core topics (`Event::Topic`, sent whole on connecting and on each change, `null` while
  unpublished, kept in `CoreTopics`): `hypr.clients` (rows `{id: address, class, title, pid,
  focus_history, ...}`), `hypr.active` (`{window, class, title, fullscreen, pid}`),
  `arrangement.lid`.
- Core commands it calls: `hypr.focus_window {address}` (jump), `power.inhibit`, `power.release`
  (awake). The hold belongs to the connection: core drops it when the connection ends, so a
  crash or an exit ends the hold, and while connected it lasts until released (so nothing
  watches `power.inhibitors`).
- Shown (`Event::Shown`): the panel is `ext.claude.panel`, the bar tooltip `ext.claude.tooltip`.
- Hooks are answered at once by a front task (`answering_hooks_at_once`) from the known kinds
  the loop last shared (`KnownKinds`): core waits only 200 ms for an answer, and the loop may be
  reading transcripts or waiting on core. Calls and everything else go on to the loop, in order.

## Places (`Places::from_env`)

- Claude's folder: `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
- Its own folder (`state`): `$RUNTIME_DIRECTORY` (the unit's `RuntimeDirectory=smoothie-ext-%I`,
  kept between runs), else `$XDG_RUNTIME_DIR/smoothie-ext-claude`; made when missing. It holds
  `claude-seen.json` and `lid-awake`. The unit can't see `%t/smoothie-shell`, so nothing goes there.
- The runtime dir (`$XDG_RUNTIME_DIR`): where VS Code's `vscode-*-main.sock` files are.
- The XDG data dirs: where VS Code's desktop entry is found for its icon.

## How it follows them (no polling)

- inotify on Claude's `sessions/` (made when missing: Claude Code never run yet); a burst is
  read once, 40 ms after it starts.
- A pidfd per session's process, readable the moment it exits: a crashed session's file stays
  behind, and the session still leaves the list at once.
- The seen times (`claude-seen.json`: session id -> the status time you saw), in its own folder,
  which only it writes: read at start, written by `mark_seen`.
- While the panel or the tooltip (the pointer resting on the bar's indicator, whose tooltip says
  the times and steps too) is shown: the transcripts of sessions at work (their step, at most
  every 400 ms) and the times every 30 s.

## Facts from Claude Code's files

- `sessions/<pid>.json`: a file without a pid is skipped. One caught mid-write (unparsable)
  keeps the session it was, if it was one. `kind` other than `interactive` (`claude -p`, the
  SDK) and `spare` sessions aren't listed. Times are ms; they are divided by 1000 into float
  seconds (goldens compare them).
- A pid can be reused: the session is alive only while field 22 of `/proc/PID/stat` (start
  time) equals the file's `procStart`.
- The transcript is `projects/FOLDER/<id>.jsonl` (FOLDER: the cwd with every non-alphanumeric
  as `-`), else that file name in any project's folder.
- Only the last 256 KiB of a transcript is read: Claude rewrites the title line every few
  turns, so the latest is near the end. A read of exactly 256 KiB drops its first line even
  when nothing was cut.
- The step: scanning back, the first non-sidechain assistant line with a `tool_use` gives it;
  a user line that isn't a `tool_result` first means "" (your message came after any step).
- The title: your name for the session (`nameSource: user`), else `custom-title`, else
  `ai-title`, else your last message's first line, else "New session" for a fresh one (idle
  within 2 s of starting), else the folder.

## Rules

- String rules as the goldens record them (`smoothie_ext::util::py` and `age`): lengths in code
  points, whitespace including U+001C..U+001F, non-string JSON values as text (lists and objects
  come out as JSON: tool inputs don't hold those where a string is read), truthiness.
- A session already done for 30 min when first noticed counts as seen (not news).
- `asked` counts each change into needing you; `questions` those that are a question.
- List order: asking you (longest waiting first), then finished and unseen, then working, then
  the rest (latest first in each); ties by pid.
- VS Code's icon: the `Icon=` of its desktop entry, found by every name it has shipped under
  (the first readable file per name in the data dirs' `applications/`, skipped when `Hidden`),
  then `com.visualstudio.code`.

## The verbs

- `jump {id}` -> `{found}`. A VS Code session: the window whose `[SSH: host]` title names the
  session's host (none in the title for a local session) showing the chat, else the one used
  last on the cwd's deepest folder that names one, else the only VS Code window. Then `code
  --open-url vscode://anthropic.claude-code/open?session=ID`, only if the running VS Code's
  `vscode-*-VER4-main.sock` exists in the runtime dir (VER4: the first 4 characters of the
  version in its `product.json`; a version that can't be read counts as reachable). A terminal:
  the window whose pid is an ancestor of the session's; several: the one whose title holds the
  session's title, else the used last. Not found: `found: false`, nothing focused or started. A
  terminal session of another machine isn't found (its pid isn't here).
- `mark_seen {ids}`: finished sessions get their status time written to the seen file (temp
  file + rename), entries of sessions no longer listed dropped.
- `later`: the pop-up's Later.
- `lid_awake {on}`: the lid toggle (below).

## Remote-SSH sessions (`remotes.rs`, `link.rs`)

- A VS Code window titled `... [SSH: host] ...` runs Claude Code on that host, so its session
  files live there. One `ssh -T -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=30
  -o ServerAliveCountMax=3 HOST "bash -c '<remote_script.sh>'"` per host with such a window; the
  script loops once a second there and sends only changes (`L` block: `S pid starttime body` per
  session file, `-` for a dead process; `T id` block: the transcript's last-title/prompt/step
  lines), ending when stdin closes (the link dropped = killed on drop). Only bash, awk,
  coreutils. `TAIL` in the script is the 256 KiB read size. No password prompts (BatchMode): an
  unreachable host shows nothing and is retried after 10, 30, 60, 120, then every 300 s (a
  connection that delivered anything resets to 10 s; the first retry after a silent failure is
  30 s).
- Hosts come from `hypr.clients` (VS Code classes only), looked at on each change of it. A link
  stops when its last window goes. A host starting with `-` is never passed to ssh.
- A remote session is listed when interactive and not `spare`, and the process start time sent
  with it is non-empty and equals the file's `procStart` (when it has one). Its `Session.host` is
  the host; everything after (unseen, order, `asked`, titles) is the local code. No pidfd, no
  transcript watch: a new remote tail counts as the list changing the first time for a session,
  then only republishes while the panel or tooltip is shown (400 ms settle).
- Tests fake core's end of the wire (`tests/common`). `tests/claude_act.rs` also fakes `ssh` and
  `code` on PATH, so it is one test alone in its file; `tests/claude_sessions.rs` needs no PATH.
  Never point a test at a real host.

## Keeping the laptop awake (`awake.rs`)

- While a session on this machine works (a Remote-SSH one doesn't keep this laptop up), it
  holds sleep (`power.inhibit`) with `busy_text` as its why and the icon `smoothie-ext-claude`
  (`icons/`, installed into hicolor as an app's icon is: a still Clawd), which the lock screen
  shows; the hold ends when none works.
- `lid-awake` in its own folder is the lid toggle (shown as `summary.lid_awake`): with it on,
  the hold covers the lid too. It lasts one shut: when `arrangement.lid` goes from shut to open,
  the toggle goes off, held or not. An ask or a release that failed keeps the hold it had and
  is tried again at the next rescan or lid change.

## The pop-up (`popup.rs`)

- `popup` `{rows: [ids], summary, seq}`: the sessions that started asking (permission or
  question) since the extension started, each ask once: an ask is (id, status time). `seq`
  counts arrivals (the ui's Clawd waves on a new one). A finished turn gets none (the bar hops).
  A fresh run starts over, so asks already waiting when core connects are left to the bar.
- Not put up when the panel is open (it lists them), when the chat is in front of you (VS Code:
  the focused window's active tab is its chat; a terminal: its window has focus), or over
  anything fullscreen.
- `later` and the panel opening clear the card; a jump that finds the window takes that row
  off. Clawd stays orange until answered either way.
- The `notify.incoming` hook (`{id, again, app, app_id, summary, body}`) drops Claude Code's own
  notification ("Claude needs your permission/input") when you already know of that kind of
  session's ask: on the card, or in front of you (`cancel`). Over fullscreen it stays (the
  center's call: `pass`). A Claude asking note with no known ask yet is a maybe (`wait`): the
  status file can land just after it. The manifest narrows the hook to the exact app names
  and ids of VS Code (Insiders too), kitty and Ghostty, since core matches whole names; the substring
  matching in `popup.rs` then tells a terminal's note from VS Code's. A new sender goes in both.
