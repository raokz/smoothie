# share: which screen, window or area an app may share

The picking half of a screen share (INTERFACE 3.5d). xdg-desktop-portal-hyprland (xdph) still
captures; it runs `smoothie-share-picker` (core/sharepick) in its stock picker's place and blocks on
it, so one pick is up at a time.

## What xdph gives and takes

- The picker gets the windows (`handle` is the low 32 bits of xdph's own pointer to the
  toplevel, which is what it takes back; `address` is the Hyprland window's), the screens by
  connector, and its default for restore tokens (`--allow-token`). It never says which app asked.
- The list is made once, as xdph starts the picker. A window opened after it has no handle that
  can be learned (the pointer lives in xdph), though xdph would find it by one: such a window is
  still a row, `late`, so its workspace shows and a click on it isn't taken by a window under it.
  No restore token is ever asked for (`r` in the selection): every share is asked again, so
  `--allow-token` is ignored.
- It takes one `[SELECTION]` line; an area is on one screen, in that screen's logical px. With no
  line (a dismissal) the app's request fails. Workspaces can be shared too; the picker doesn't
  offer it.

## Who asks

The app's own call to the portal frontend (`org.freedesktop.portal.ScreenCast.SelectSources`) is
seen on a monitor connection (`BecomeMonitor`, one match rule) and its sender's pid named by
`Requester::of` (its app unit's desktop entry), as the keyring prompter names its callers. It is
a guess by time, not a link: a call up to 3 s before or after the pick began names it. The call
the frontend makes to xdph carries only an app id (empty for an app that isn't sandboxed), so it
names less. Two apps asking at once could swap names; without the monitor the row has none.

When the asker is a hooked browser (`util/browser_sites`), its hook is asked `screen-asked`
(peer checked): the one site whose share it allowed in the last 5 s, else null. It becomes the
requester's `site`, given only with an `app`.

## Where the windows are

`hypr.overview` per offered screen (through the hub), so stacking, the scrolling layout's
windows out of view and the bar's workspace labels are the overview's. Asked again whenever
`hypr.monitors` or `hypr.workspaces` changes while a pick is up (the ui moves between
workspaces with `hypr.focus_workspace`; a window opening, closing or moving changes a
workspace's count). A window resized or moved in place changes neither, so its frame stays where
it was until something else does. What each screen showed and which screen had focus are read when the
pick begins and put back when it ends, whichever way it ends and before the reply goes, so a
screen share starts on what was showing; each screen is focused before its workspace (an empty
one Hyprland dropped would come back on the focused screen), the focused screen last, so focus
lands where it was.

## Config

xdph reads only `$XDG_CONFIG_HOME/hypr/xdph.conf` (no flag), so its unit's drop-in
(`picker.conf`) points `XDG_CONFIG_HOME` at `share/smoothie/xdph` for that process alone; an
`xdph.conf` of the person's own isn't read. With core not answering within 1 s, or refusing,
the helper runs `hyprland-share-picker` with `XDG_CONFIG_HOME` taken away again.
