# A device's call on the laptop (`calls/`)

Device → laptop, and presses back. The app posts a call from the phone's ongoing-call
notification; the laptop serves it to smoothie-shell's Inbox as the call card. Answer takes the call
on the laptop over Bluetooth hands-free, sound and mic here, and at the same moment presses
answer on the phone (the app answers a dialer's call through Telecom): Android never shows a
silenced ringing call over hands-free, and the link can take 15 s, so the phone answers and
hands-free brings the answered call's sound. Decline and Hang up of a call on the phone are pressed on the phone (the
app ends a dialer's call through Telecom); only when the phone can't do it does a hands-free
call end over hands-free, the sound staying on the phone. A hands-free call is one the phone's call system knows, so its hands-free
side reports it: a cellular call, and a call of an app that places its calls through that system
(WhatsApp and the like).

Files: `call.rs` (one device call, its dict, `Own`), `held.rs` (the held calls and the view),
`events.rs` (what the actor is told), `actions.rs` (answer, hang up, mute, release, stop),
`errand.rs` (the one task under way, an answer or an end: its start, its cancelling), `hands_free.rs` (taking
the call: link, wait for the call), `answer.rs` (the answer and the wait for its sound), `end.rs`
(ending a call on the phone over hands-free), `over.rs` (watching the call here), `transport.rs` and `lines.rs`
(PipeWire's Telephony: its calls, the call sound, bounded calls), `uplink.rs` (mute), `server.rs`
(the bus object), `words.rs` (the sentences).

## Packets

Device → laptop:
- `mars.call {key, state: "ringing"|"active", name, number?, video, since?, hands_free?, can: [..], status?}`:
  posted or changed. `key` is the notification key (at most 512), `name` 300 characters, `number` 64
  (control characters dropped); no name falls back to the number, then "Unknown". An unknown
  `state`, no key or a wrong type drops it. `since` is ms; without it the laptop's clock at the
  first packet of an active call counts. `can` lists the intents the notification carries
  (`answer`, `decline`, `hang_up`); Samsung's may carry only `hang_up`, even while ringing.
  `status` (80 letters, cut between whole letters) is the notification's text while the call is
  active: the phone's own words for what the call is doing, without its text-direction marks
  (joiners stay: words in Persian and Indic scripts need them); a text with a running clock in
  it ("Connected 00:42") is not sent, since it would be a packet a second. Samsung's is empty for a call someone answered and "Direct
  voicemail" when the phone's own voicemail took it (after about 19 s of ringing; the phone
  reports that call as active).
- `mars.call.ended {key}`: that call's notification went away; other calls of the device stay.
- `mars.call.active {keys}`: the device's full set, sent after each snapshot; the device's calls
  whose key isn't listed are dropped.
- `mars.call.pressed {key, what, done, needs?: "open_here"|"unsupported"|"phone_calls"}`: the answer to a press.

Laptop → device: `mars.call.press {key, what: "answer"|"decline"|"hang_up"}` (a `can` of `answer` is ignored). `answer` goes with
every take that starts; its reply only matters when it `needs` `phone_calls` (a notice, no note:
the take's own end sets the note), and it is never reported overdue.

All five are in `mars.capabilities`.

## Held calls

Calls are kept in memory per (device, key). Dropped on `mars.call.ended`, by a `mars.call.active`
that doesn't list them, when the device's link ends (checked on every devices change) and when it
is forgotten. A call taken on the laptop does not depend on them (see "The call here"). Of all held, the ringing one shows, else the newest. A new `mars.call` replaces the device's call and clears `note`.

## The bus

The daemon owns `org.smoothie.Inbox.Phone` on the session bus, always (a laptop with no phone has
`Call` empty and `Chats` false, which core leaves out of accounts, bar count and recent chats),
at `/org/smoothie/Inbox`, interface `org.smoothie.Inbox1`.
- Properties: `State` "connected", `Unread` 0, `Chats` false, `Account` the name of the device
  whose call shows (empty without), `Call` an `a{sv}`. PropertiesChanged for `Call` and `Account`
  when the shown call changes.
- `Call`: `{id: key, state, name, line: number, since: s, video, phone: true, answer, here, muted,
  taking, ending, decline, hang_up, status?, note?}`; an empty dict without a call. `answer` is true when the call
  shown is ringing, is a hands-free call (`mars.call` carries `hands_free: true`, read in
  `call.rs`, default false: the app sets it for the phone's dialer and for an app that holds
  Android's `MANAGE_OWN_CALLS`, so a call of an app that rings on its own never offers Answer),
  the bluetooth crate says the phone is ready, no errand is under way
  and no call is here yet (so a second, waiting call never offers Answer; call waiting
  itself is not handled). The crate's readiness is bonded here, connected now (BlueZ `Connected`,
  any bearer: the phone is in range with Bluetooth on), hands-free gateway UUID listed, adapter
  powered; its changes (a watch) republish the call. There is no per-device switch for calls yet:
  a device that sends calls has them on. `here` is true only for the call that was answered here
  (by key; the key follows the phone's notification if it is replaced by another active one) and
  then shows the snapshot taken at the answer (active, `since` the answer time) instead of the
  phone's possibly older state, with the name, number and `video` of the phone's newest packet
  for that key (a phone names the caller a second or two into ringing); `muted` while its mic is muted. `taking` and `ending` are true only on the call the errand under way is for (another call shown
  meanwhile is neither, and gets Decline or Hang up only from its `can`: one errand at a time; a call being answered here gets them only from its `can` too). `decline` is true while ringing
  when `can` has `decline` or `hang_up`; `hang_up` while active when `can` has it, and always
  while `here`. Both are also true, whatever `can` says, for a hands-free call of a phone that is
  hands-free ready while no call is here: the laptop ends it itself. `status` is the packet's, only for an active call that isn't here (the card
  starts its line with it, so a call the phone's voicemail took reads "Direct voicemail" and not
  "Call"). `note` is a short sentence from `words.rs`, set after a failed press or answer,
  cleared by the next `mars.call` of that call.
- `Answer()`: fails at once with "The call is being answered here" while an answer is under way
  and with "Answer on your phone" when `answer` is false. `answer` is also false while the phone
  has an active call that isn't here. Otherwise the actor spawns the take (`hands_free::take`) and
  the method returns Ok as soon as the take has started (the core times commands out at 30 s, the
  take's worst case is about 30 s). The card follows `taking: true` ("Answering") and, whichever
  way the take ends, the republished dict carries `here` or the `note`. The steps are under
  "The take, step by step".
- A `Call1` is matched to the call by the phone's Bluetooth address (the gateway's `Address`)
  and state `incoming` or `waiting`. If the card's call has a number, only an incoming call whose
  `LineIdentification` ends like it matches; with no number, a call matches only when it is the
  one incoming call. Otherwise nothing is answered.
- `HangUp()`: refused with "The call is being answered here" for the call an answer is under
  way for (the take is never cancelled by a hang up), and ignored while that call's end is;
  another call's goes to the app as a press during either errand. For the call that is here,
  or when only the snapshot of it shows, `Call1.Hangup`. Any other call is ended by the phone
  first: "decline" while ringing or "hang_up" while active goes to the app as a press, which ends
  a dialer's call through Telecom and another app's through its own notification button (about
  0.3 s, no Bluetooth page, the sound untouched; the app's rules are in `../../../app`). Only
  when the app answers `done` other than true, or the press can't be sent, does a hands-free call
  on a phone that is hands-free ready, with no call here and no errand under way, end over
  hands-free (`end.rs`, `ending` true meanwhile): the link is made as for an answer, `RejectSCO` is set true on the new gateway so the
  sound stays on the phone, `Call1.Hangup` is called on the ringing call that matches and the
  link is dropped, about 4 s in all, 8 s at most (`END_LIMIT`). A call the laptop hung up (this
  end done, or the call here over) keeps `ending` true until the phone says it ended, 3 s at
  most (`CLOSING_LIMIT`), so its buttons don't come back for the moment between the two; a
  Hang up of it meanwhile is ignored, and other calls are as if nothing were under way. Which
  way a Hang up goes is one rule, `Standing::hang_up` in `actions.rs`. When the card's call is active,
  the call hung up is a line that is `active`, `held`, `dialing` or `alerting` (the app calls
  all of these active): the one whose number is the card's; failing that, and only when the
  card's call is the phone's only held call, the one line whose number or the card's is unknown
  (of several such, the one `active`). A line that may be another call is never hung up: a held
  cellular call beside an app's call the phone doesn't list stays. The task only hangs up and reports; the actor drops the link
  (`drop_later`). If that end fails too (no link, no matching line, a refused hang up, the task
  lost; not when the ringing call turned out answered on the phone) and the call still shows in
  the same state, its failure is the note and the notice; without the fallback the press's
  answer gives them (below). A call that ends or is answered on the phone meanwhile ends the
  errand without a word. A branch that
  can't act says so in a notice.
- `Mute(b)`: fails with "This call is not on this laptop" unless `here`. Runs in a task: `pw-dump`
  finds the phone's uplink node and `wpctl set-mute` sets it, each bounded to 3 s. The uplink is
  the node with the phone's `api.bluez5.address` (or its address in the name) and class
  `Stream/Input/Audio`: for a phone's call PipeWire makes two streams of its own,
  `bluez_input.ADDRESS.N` (`Stream/Output/Audio`, the caller, linked to the default output) and
  `bluez_output.ADDRESS.N` (`Stream/Input/Audio`, the laptop's mic towards the phone), both
  `media.role` Communication, and WirePlumber links them by itself (seen live 2026-12-21;
  `Audio/Sink` is also accepted). No PipeWire client library is in the workspace. A failure is
  logged and shown as a notice, and `muted` stays as it was.
- Events travel on one unbounded channel, so packets keep their order.

## BlueZ's own hands-free plugin must be off

`bluetoothd` has to run with `--noplugin=hfp` (the drop-in `smoothie-nearby.conf`; `root/apply.sh`
restarts Bluetooth when it changes, since a drop-in changes nothing in a bluetoothd already
running). With `--experimental`, BlueZ 5.88 loads its own hands-free unit
(`profiles/audio/hfp-hf.c`), and `ConnectProfile(0000111f)` then goes to it instead of
PipeWire: BlueZ answers success, the plugin's session setup fails (`Session setup error: 4,
dropping connection` in bluetoothd's journal) and PipeWire's Telephony never lists a gateway.
Seen live 2026-12-21; without the plugin the same call gave PipeWire its gateway in 2.7 s.

## The take, step by step

Measured with an S26 Ultra (One UI 9) on 2026-12-21: from the press to sound on the laptop,
3.0 s (connect 1.8 s, gateway 0.5 s later, the call 0.3 s after that, answer and sound at once).
With the link already up the same answer takes under a second.

1. The actor marks the phone "call here" when it starts the errand (`errand.rs` `start`) and
   lets go once, through `drop_later`, however the errand ends (`start` itself lets go of an
   errand it would replace, as the marks are counted); the task itself never marks or drops. Until the phone is unmarked the gate leaves it alone, its media
   too (`../../../bluetooth/CONTEXT.md`, "A device's own sound stays on the device").
2. Subscribe to Telephony's `InterfacesAdded` and to its calls' `PropertiesChanged`
   (`transport::Listing`; a call's state and number can change after it was listed; calls are announced from their gateway's path, and
   the root object manager lists only gateways, so `lines::listed` asks the root, then each
   gateway, and fails if any listing fails). If neither a call nor a gateway for the phone's
   address is listed, connect: `ConnectProfile(0000111f)`, all inside 15 s (`REACH_LIMIT`; the
   phone rings for about 35 s). BlueZ's answers: AlreadyConnected is "not ours"; a page timeout
   (`br-connection-page-timeout`, about 5 s: the phone didn't hear the page) is paged again at
   once; InProgress means BlueZ is busy with some other connect or service search on that device
   and is asked again every 0.5 s. Busy for 6 s with no classic link to the phone is BlueZ's
   stuck state (a connect it never finished; see the bluetooth CONTEXT): the phone is
   disconnected as a device once (`Device1.Disconnect`, which is what clears BlueZ's list; its
   LE link drops for about a second and comes back by itself) and asked again 1.5 s later.
   That is done only while the errand has time left for the settle and one more page (6.5 s),
   so an answer does it and an end, with its 8 s, never does: its fallback is the press. A
   connect cut off by the 15 s may still land in BlueZ afterwards: the drop that follows is a
   no-op then, and the gate drops the link when it shows, the phone being unmarked by then.
3. Wait for the call by those signals: PipeWire asks the phone for its calls when the link is
   set up, so a call that already rings shows as `incoming` with its number (0.3 s after the
   gateway when measured). A gateway that lists no such call for 3 s (`LISTING_LIMIT`) means the
   phone doesn't report this call over hands-free (an app that holds `MANAGE_OWN_CALLS` and
   rang without the call system): "Answer on your phone", and an end falls back to the press. A matched call that
   is `waiting` fails at once with "Answer on your phone" and is never answered. The ringing
   call wanted is the one ringing line with the card's number; failing that, and only when the
   card's call is the phone's only held call, the one ringing line whose number or the card's
   is unknown (`lines::Wanted`, the same rule as for a live line: a line that may be another
   call is never answered or declined). When by that same rule the line is listed `active` or
   `held`, the call is answered already, by the answer press or on the phone (another call that
   is active beside a waiting one doesn't count, nor does a line left `disconnected` from an
   earlier call): step 4 is skipped and the take waits for the sound (step 5). A hands-free unit
   that connects during a call becomes the phone's active one and gets the call's sound itself.
   A silenced ringing call (Do Not Disturb, or silenced by the user) is never listed:
   `BluetoothInCallService` reports it as idle, no number (AOSP main; seen on a Galaxy S26 with
   Do Not Disturb on, 2026-12-22). It is listed once the answer press has answered it.
4. `answer.rs`: `RejectSCO` is set false and read back, then `Call1.Answer` (`ATA`). The phone
   makes the unit that answered its active hands-free device, answers, and opens the sound link
   itself (HFP 1.7, 4.13.2). **`Activate()` is never called before the answer**: it sends
   `AT+BCC`, which Android refuses with `+CME ERROR: 3` ("operation not allowed") unless the
   laptop is its active hands-free device already, and on the S26 that refusal also took the
   active role away again (seen live; this was the "Answering…" that never answered). An
   `Answer` that Telephony refuses as InvalidState means the call no longer rings: answered
   meanwhile, which goes on to step 5, or gone ("ended before answered"). Any other error or a time-out:
   1 s later the call's state is re-read, active goes on, gone is "ended before answered".
5. The sound must be `active` within 4 s (`pending` extends the wait to 6 s). With in-band
   ringing it often is before the answer. If it isn't, `Activate()` once (allowed now: the laptop
   answered, so it is the active device; this is also how a call that is active on the phone
   moves here, 0.7 s when tried) and wait again. Still not `active`: the caller is not dropped,
   the call stays on the phone, `here` stays false, the link is released and the note says "The
   call's sound stayed on the phone".

Every D-Bus call and process is bounded (3 s). On failure the link the laptop made (or may have
made) is dropped, the phone unmarked, and `note` and a desktop notice carry one of four
sentences: "The phone couldn't be reached over Bluetooth", "The call's sound stayed on the
phone", "The call ended before it was answered", "Answer on your phone". When the answer press
answered the call, a failed take leaves it answered on the phone, the note saying why its sound
stayed there. One answer at a time.

## The take and the call here

An answer under way (`Underway`, errand `Answer`) is cancelled, its link dropped and its caller told "The call ended
before it was answered", when the call's key leaves the held calls (`mars.call.ended`,
`mars.call.active`, the link ending, the device forgotten) AND PipeWire lists no call under the
phone's gateway (a lost link or notification alone never cancels it; the take itself fails when
PipeWire reports the call gone), and when the take task ends without reporting (a guard sends
`ErrandLost`). An end under way is cancelled the same way, without the words. A daemon stop aborts it too.

The actor keeps one `Here` (device, key, a snapshot of the call, the phone's address, the
Telephony gateway and call paths, `muted`, whether the laptop made the link, and a watcher task
(`over.rs`) that dies with it). The watcher ends the call when the `Call1` or its gateway is
removed (the cleanly listed call is missing), its `State` reads `disconnected` or
`org.pipewire.Telephony` changes owner (the call counts as hung up only when the `Call1` went
or read `disconnected`; a lost gateway or service leaves it as a call on the phone); a failed listing or lost signal never ends it, the watch
is retried with a back-off. It also watches the transport's `State`: out of `active` and
`pending` for 3 s ends `here` without hanging up, with the note "The call's sound moved to the
phone", and the link is released, so the call goes back to the phone. Besides that, only the
device being forgotten and the daemon stopping end the call here. A Wi-Fi link drop or a lost
notification does not; the card then shows the snapshot, and Hang up still hangs up the
hands-free call. At a daemon stop a call here always gets `RejectSCO` true and its classic
link dropped, even on a link the phone made, so no sound stays on the laptop
(the call goes on on the phone). Release runs in a task and each release or failed take's drop is
chained after the one before; a new take waits (11 s at most, two full drops) for the last: the phone's classic
link is dropped (only when the laptop made the link, or its connect may still be running in
BlueZ: `Hold::Made` and `Hold::Asked`; BlueZ answers about
2 s later, 5 s are allowed), then the claim is let go. The unmark also clears the phone from the gate's
hushed list so a gateway left over is refused again. A link the phone had up already is left
to the gate, which drops an unmarked phone's classic link. The phone is never disconnected as a device, since it may be the
laptop's LE keyboard and mouse.

## A press that fails

Presses are tracked by (device, key, what) in `../presses.rs` (shared with notifications), 15 s each.
The card disables its buttons on a press and re-enables them when the Call dict changes, so each
failure sets `note` on the Call dict (PropertiesChanged) beside a desktop notice, unless a
Hang up of a hands-free call then ends over hands-free in its place (`Actor::ends_instead`):
- `.pressed` with `needs: "open_here"` -> notice "Turn on Open notifications here on <device> to
  decline from this laptop", note "Turn on Open notifications here on the phone to decline from
  here".
- `needs: "unsupported"` (Android below 14, or a laptop without the marker) -> notice "<device>
  can't be declined from this laptop", note "The phone can't decline from the laptop".
- `needs: "phone_calls"` (the app may not end the phone's own calls yet; it asks on the phone)
  -> notice "Allow Smoothie Link on <device> to end calls from this laptop", note "Allow Smoothie Link
  to end calls on the phone, then try again".
- `done: false` with no `needs` -> notice "<device> couldn't press that", note "The phone didn't
  take the press".
- No `.pressed` in 15 s -> notice "<device> didn't answer", note "The phone didn't answer in time".
- The link is gone at the press -> "<device> isn't connected" (no note: nothing is waiting).

Contents are never logged.
