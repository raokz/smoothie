# Smoothie.Kit

The part of the shell's QML an extension's bar item and panel may use (glossary: Kit). It is a
QML module of its own, compiled into `smoothie-ui` as a static plugin (`Q_IMPORT_QML_PLUGIN` in
`src/main.cpp`), so `import Smoothie.Kit` is the extension's whole view of the shell.

- Each `.qml` here is the Kit's public name for one design part (`Internal.PanelCard {}`). The
  names are the promise. The part itself may change under it, as long as what an extension sets
  keeps working.
- `Kit.theme` and `Kit.tokens` hand out the shell's own `Theme` and `Tokens`. The promise is
  `Theme`'s colour roles and `alpha()`, `shade()`, `mix()`, and of `Tokens` the shared kinds:
  `barSized`, the gaps and paddings, the text alphas (`secondaryAlpha`, `tertiaryAlpha`,
  `quietAlpha`), the motion times (`stateMs`) and the `glyph*` names. A token named for one
  panel or part is that part's, not the Kit's; an extension keeps its own numbers in a file of
  its own (claude's `Look.qml`).
- A bar item may set `roomBefore` (on `Reveal`) for room before it, which the bar drops when it
  is first in its group, and gets `slideRight` when it has the property (true unless it is at
  its place's end). `BarCard` is the card that comes down under the item: it places itself under
  `iconSpan`, and `up` shows it.
- `Extension` (C++) gives a file its extension's names. It takes the id from the folder that
  file lives in: the segment after `/share/smoothie/extensions/` in its context's base URL, read in `classBegin` so a
  binding on `topic(name)` already has it. So an
  extension can't name itself as another. `call(verb)` sends `ext.ID.verb`, `topic(name)` gives
  `ext.ID.name`, `toggle(part)` and `setShown(part)` act on `ext.ID.part`, and `iconSpan(output)` on `ext.ID`
  (the bar item registers its icon under `ext.ID` and each of its panels' and cards' names). Parts it set shown are
  cleared when it goes. A
  call with no reply function has its failures logged.
- There is no `Core` and no `Shell` here. Extension UI calls only its own verbs. A core command
  it needs goes through its background part, where core checks the manifest's `uses`.
- Guarding is static: `tools/extensioncheck.py` (in `tools/check`, and run on a package's files
  when it is built) fails on any import but `QtQuick` and `Smoothie.Kit`, on URLs, on paths that
  leave the folder, and on network and open-URL calls. Nothing guards at runtime. Qt's URL
  interceptor and network factory cover the whole engine and are never told which file asked,
  so they can't single out an extension. The check catches a first-party extension's mistakes,
  not a hostile one: a `Topic` takes any name, and the file's context can see the loader's ids.
  The wall for outside extensions is Declarative UI, where none of their code runs in `smoothie-ui`
  (ADR 0006, `docs/EXTENSIONS-PUBLIC.md`).
- Kit files don't hot reload in the rig: the mirror covers only the `Smoothie` module, so
  `Smoothie.Kit` comes from the build.
