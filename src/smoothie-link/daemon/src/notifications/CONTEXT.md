# A device's notifications on the laptop (`notifications/`)

Device → laptop only. The app (`../../../app/CONTEXT.md`, "Notifications on the laptop") picks
which notifications travel; the laptop shows what it is told through
`org.freedesktop.Notifications` (smoothie-shell's notify module) and routes the answers back.

## Packets

Device → laptop:
- `mars.notification {key, app, appName, title, text, icon?, actions: [{id, label}], screens?:
  [{id, label}], reply?: {id, label}, opens?, chat, silent, clearable, posted?}`: posted or updated. `key`
  is Android's notification key, `app` the package, `icon` the 16-hex hash of the app's icon PNG
  (`hash::hash_of`). `screens` are the buttons that open a screen on the device; they take their
  place among `actions` by id. Read by `note.rs`: title 300, text 4000, labels 60 characters, at
  most 3 buttons of both kinds together; no key, a bad package or no words drops it. `opens` is true
  when a tap on the notification opens a screen the device can read. `posted` (ms) tells a dismissed note from one posted again with the same words.
- `mars.notification.removed {key}`: gone on the device (any reason).
- `mars.notification.active {keys}`: sent after the batch a link opens with (or a `.resend`);
  every shown note of that device not listed is closed. A packet that finds the queue full
  is dropped, and once the queue is empty the devices are asked to send everything again.
- `mars.notification.icon {app, icon, png?}`: the answer to an ask. No `png` means the device
  can't serve it; the ask is dropped. Saved only when that device was asked for that icon;
  refused over 128 KiB, not a PNG, or not matching its hash.
- `mars.notification.replied {key, error?}`: what became of a reply.
- `mars.notification.pressed {key, action, url?, opened?, locked?}`: what a pressed `screens`
  button turned out to be: `url` when it was a web link or a map link (`geo:`,
  `google.navigation:`), none when its screen is inside the app; `opened` when the device opened
  that screen itself (nothing is shown here), `locked` when it would have but was locked or
  asleep. Taken only within 15 s of a press this laptop sent for that key and action
  (`presses.rs`, shared with calls); otherwise a device could open links here unasked and go around **Opens links**.

Laptop → device: `mars.notification.action {key, action, label}`, `.reply {key, action, label,
text}` (text at most 4000 characters; `action` is the index, `label` its title so the device can
find it if the index moved; a click on the note itself is the action `tap` with no label), `.dismiss {key}`, `.icon.ask {app, icon}`, `.resend {}` (send every
active notification again, silent, then `.active`).

## Icons (`icons.rs`, `asks.rs`)

- An ask is stamped: one device is asked at a time; another ask goes out after 30 s, or when
  that device links again; an ask unanswered for 10 minutes is given up. Forget drops a device's
  asks, never leaving an empty entry.
- Kept in `notification-icons/APP-HASH.png` in the state folder, shared by every device, with
  `uses.json` (which devices showed each icon, last use in hours). Up to 3 icons per app (two
  devices with different icons of one app keep both), 200 in all, the least recently used
  dropped. Forget drops the icons only that device used; a PNG `uses.json` doesn't list is
  removed at start.

## On the desktop

- App name "Phones and tablets", icon `phone-symbolic`, the summary `"<App> on <device>"`
  U+2063 title, so notify shows the device's app as the app and groups by app and device. No
  title: the text is the heading. The body is escaped (notify reads bodies as markup).
- The app's icon is the note's picture (`image-path`); a note whose icon isn't saved yet shows
  without and is replaced, silently, when it arrives.
- `resident`: an action press leaves the note; the device's own update or removal closes it.
  A press answers within 15 s or the notice "<device> didn't answer" shows (`presses.rs`, shared with calls).
- A click on the note itself is the `default` action, given only to a note that came with
  `opens`; it is sent as the action `tap` and answered like a `screens` button, below. Without
  `opens` (an older app, Android before 14, a tap that runs the app's own code) a click only
  hides the toast.
- A `screens` button can't be opened on the device from here: Android (tried on 16) lets no app
  in the background open another app's screen, whoever asks. The device reads the button
  instead of opening it (the app's CONTEXT, "Notifications on the laptop"): a web link opens
  here with `xdg-open`, the same check as a link a device shares (`open_url`); anything else
  gets the notice "Continue on <device>", naming the button and the app, unless the person let
  the device open them (the app's CONTEXT, "Open notifications here"): then nothing, or "Unlock
  <device> to continue" while it is locked.
- A map link opens here as a Google Maps web address (`map_link.rs`), built from its parts and
  never passed on as it came: `geo:` becomes a search for its `q` (a `lat,lng(label)` loses the
  label), or for its point when there is no `q`; `google.navigation:` becomes directions to its
  `q`, keeping `mode` and `avoid`. One that names no place (`geo:0,0`), or whose address would
  pass 2048 characters, gets the notice instead. A `geo:` point with a `q` only steers the search
  on a device; the web address has no place for it and it is dropped.
- A button that runs the app's own code (a broadcast or a service) is pressed and nothing more
  is known: neither side hears whether that code went on to open a screen on the device. A
  vendor's own apps may (a calendar's "Directions" opened the map there); other apps are
  refused by Android.
- `silent` (the device wouldn't sound, or the link-open batch) → low urgency and
  `suppress-sound`. `chat` → category `im.received`.
- A reply is the `inline-reply` action. `NotificationReplied` sends `.reply`; `.replied` without
  `error` closes the note (notify shows "sent"), with one replaces it with `x-smoothie-reply-error`.
  A device that isn't linked gets "<device> isn't connected" at once, a note without a reply
  action "This notification no longer takes a reply". An id not in the book is another app's
  (smoothie-inbox asks replies too) and is left alone; a device that doesn't answer within 15 s
  gets an error on the note (`replies.rs`); a note whose words aren't in memory (daemon
  restarted, device not linked since) can't show an error.

## The book (`shown.rs`)

- Per device, key → laptop id, a fingerprint of what was shown (everything but `silent` and
  `clearable`), clearable, and the actions' and reply's ids and labels. Kept with the dismissed
  list in `$XDG_RUNTIME_DIR/smoothie-link/notifications.json` (no runtime folder, or `--state`: not
  kept), so a daemon restart neither duplicates nor orphans notes and a reboot starts clean.
  Titles and texts live only in memory.
- An update with the same fingerprint changes nothing; another replaces the note by id.
- The book belongs to one server: its unique bus name is kept, and another owner (the shell
  restarted, its ids start over) empties it, so a stale id never replaces another app's note.
  If that dropped notes, every linked device that lists `.resend` is asked for its notes once a
  server owns the name again.
- `NotificationClosed` reason 2 (the person dismissed it) sends `.dismiss` when clearable and
  remembers key, fingerprint and post time (200 per device, kept with the ids): the same notification sent again
  by a link opening is dismissed again, not shown. Expiry and our own closes only drop the id.
- At most 40 notes a device; the oldest is closed here, not on the device.
- A link dropping leaves the notes: they are still true on the device, and a Wi-Fi blip would
  otherwise close and re-toast all of them. The next link's `active` tidies up. An action
  pressed while unlinked gets the notice "<device> isn't connected", naming the button; it isn't
  kept for the next link, where it could run long after the press. A link that is already dead but
  not yet noticed still takes the press: for a click or a `screens` button the missing answer
  shows, for any other button nothing says it was lost. `Forget` closes every note of the device.

Contents are never logged.
