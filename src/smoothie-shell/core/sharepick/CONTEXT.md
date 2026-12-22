# smoothie-share-picker

xdg-desktop-portal-hyprland's share picker: the choice itself is asked by smoothie-core (`share.pick`,
INTERFACE 3.5d; modules/share/CONTEXT.md for what xdph gives and takes). Installed in
`lib/smoothie/libexec`; xdph is pointed at it by `xdph.conf.in` and its unit's drop-in.

- The lists come in the environment: `XDPH_WINDOW_SHARING_LIST` (`HANDLE[HC>]CLASS[HT>]TITLE[HE>]ADDRESS[HA>]`,
  ADDRESS decimal) and `XDPH_OUTPUT_SHARING_LIST` (`LENGTH:NAME:X:Y:W:H;`, the name counted in
  bytes since it may hold the separators). xdph blanks `'"$\`` and every `]` after a `>` in
  classes and titles, so the marks can't appear inside them.
- xdph reads stdout only after the picker exits, and takes the text after the first
  `[SELECTION]` up to the line's end.
- A pick waits as long as the person takes, while core answers `core.ping` (asked every 20 s,
  on a second connection, within 5 s). A core that misses two checks in a row counts as
  dismissed: the helper exits, and xdph is never held by a wedged core. It never falls back to
  the stock picker then: core's sheet may still be up, and a second picker would land over it.
