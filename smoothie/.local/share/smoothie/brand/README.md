# Smoothie mark

A glass of smoothie that is also a desktop: the drink is three tiled windows, the lid is the shell's
bar, and a straw comes out of it. The drawings come from the kit in `recursos/kit` (its guide has the
sizes, colours and what to avoid).

| File | Use |
|---|---|
| `smoothie-mark.svg` | Brand colours, 48 px and up: boot screen, about page |
| `smoothie-mark-small.svg` | Brand colours, 32 px and below: tray, tab |
| `smoothie-mark-mono.svg`, `-small-mono` | Follows the theme: `currentColor`, the drink at 62 % |
| `smoothie-mark-solid.svg`, `-small-solid` | One ink, no transparency: engraving, single-colour print |
| `smoothie-mark-white.svg` | On photos and brand-coloured backgrounds |
| `smoothie-app-icon.svg`, `-small` | Rounded-square app icon on ink |
| `smoothie-mark.txt`, `-small.txt` | Text-art mark for terminals (38×18 and 18×9): `$1` lid and straw, `$2` raspberry, `$3` mango, `$4` blueberry. `tools/brand-text` writes the colours in for fetch |

In the text mark each part has a character of its own weight (`=`, `#`, `%`, `0`): fetch spins logos in
3D and reads a character's weight as height, so the windows stand out from the lid; a mark filled
with one character spins as a flat coin.

The small drawings are separate on purpose: under 48 px the lid's dots close up and the cuts between
the windows get thinner than a pixel.

Colours: raspberry `#FF4D8D`, mango `#FFB533`, blueberry `#8B5CFF`, cream `#FFF6EC`, ink `#1C1420`.
Leave clear space of a quarter of the mark's width on every side.

Everything is plain filled paths (no masks, clip paths or gradients), so Qt's SVG
renderer, librsvg and browsers draw it the same. Make PNG or ICO files from these
with `rsvg-convert -w SIZE` (and `magick` for ICO); don't commit the results.
After a change to the mark, run `src/smoothie-shell/ui/fonts/smoothieicons.py` (the shell's icon font)
and `src/smoothie-plymouth/make-art` (the boot screen).

## App icons

Smoothie's own apps wear one family of icons,
`smoothie/.local/share/icons/hicolor/scalable/apps/com.smoothielinux.APP.svg`, named in the app's
desktop entry like any other app's. The files keep these colours in every theme, and other programs
show them so; inside the shell the cream takes the theme's text colour and the raspberry its accent.
`src/smoothie-shell/ui/src/design/appiconpicture.cpp` looks for those two exact colours,
and an icon without both is drawn as any other app's.

- Each is an outline (8 of 128 units) in cream `#fff6ec`, filled in its lower part.
- One raspberry `#ff4d8d` fruit in each, a circle, whole or half shown, as a part of the thing: the Store's
  door, the Calculator's last key.
- Fills and strokes only, no masks or gradients, as for the mark.
