# qml/share

The screen share picker. Core's side is the `share` module
(`core/daemon/src/modules/share/CONTEXT.md`): one `share` row in `prompts` while an app waits,
answered with `prompt.answer {id, target}` or `prompt.cancel`. DesktopParts opens the
slot when the row appears; the picker closes itself when it goes, whoever ended it.

- No capture of its own. It is a see-through overlay on one screen over the live desktop, so
  what shows is what would be shared. Window frames come from the row (`hypr.overview`'s
  monitor-relative logical rects, bottom to top), so a click takes the topmost window under it.
- A click on a window shares it at once: its hover frame already shows what goes out. A click
  anywhere else, the Whole screen button or Enter with nothing picked, picks the screen; a drag
  past 6 px draws an area (one under 8 px a side is dropped). The screen and an area wait for
  Share or Enter, since a stray click or a first try at an area would show too much.
  Esc steps back: an area being drawn, then the pick, then cancels; it also spends a press still
  held, so letting go after it shares nothing. Enter or a window click in the first 300 ms only
  picks, so a key or click still held from the dialog that asked shares nothing. A refused answer
  (the screen went) drops the pick. The pills take every press on them, rim included, so none
  falls through to the window under them.
- Both pills are opaque glass (`ground: 1`, not `blurred`), as in Lens: they sit over live windows
  in the picker's own layer, where the compositor's blur doesn't reach, so a see-through ground
  let the windows' text and lines show through the pill's words.
- The strip and a workspace's own key (the row's `key`, as the overview types it) show another
  workspace for real (`hypr.focus_workspace`); core puts
  every screen back when the pick ends, so the ui never restores anything itself. The row's
  `screens` follow, and a chosen window that is no longer offered is dropped.
- With several screens the picker sits on the focused one, and a press on another
  (`OtherScreens`) moves it there and drops the pick: an area is on one screen.
- Nothing is remembered for a next time: every share asks again, so there's no switch for it.
- A `late` window (opened after the portal made its offer) can't be chosen: its frame is muted,
  says so on hover, and a click on it picks the screen as on any empty spot. The screen and an
  area still take it in.
- Frames ride a workspace swipe (`WorkspaceSwipe`, the page's shift each frame): the page it
  leaves moves by the shift and the one it brings in follows a page behind. A move with no
  gesture (the strip, a key) can't be followed, so the frames fade out for Hyprland's workspace
  slide (`workspaceSlideMs`, its `workspaces` animation) and come back on the new rows.
- No requester means core couldn't tie the call to an app: the note says "An app", never a
  guess from the focused window. A requester's `site` (a browser's page that just asked) is
  only ever said with the app beside it ("meet.example.com in Zen Browser"): any app can answer
  for itself on the browser socket, so the site alone could pass an app off as a website.
- `send share preview` shows a made-up row (three workspaces, an app named) for the rig, which
  has no Hyprland and so no overview to build a real one; its answers only close the picker.
