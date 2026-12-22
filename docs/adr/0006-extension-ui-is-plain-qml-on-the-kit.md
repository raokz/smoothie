# Extension UI is plain QML on the Kit

An extension's bar item and panel must look and move like the rest of the shell. They are plain
`.qml` files in its package, loaded by smoothie-ui only when shown, importing only `QtQuick` and
`Smoothie.Kit` (the public, versioned part of the design system); their calls go through an object
scoped to the extension. The package build and `tools/check` reject any other import, URLs,
paths outside its folder, and network and link-opening calls. That check is static: Qt's URL
interceptor and network factory cover the whole engine and never learn which file asked.

These limits are advisory: QML runs inside smoothie-ui and cannot be sandboxed. That is accepted
while every extension is Smoothie's own. A third-party extension's UI will be declarative (rows,
toggles and labels that smoothie-ui draws), so none of its code runs in smoothie-ui.

The losing options: a compiled QML plugin per extension (rebuilt for every Qt and smoothie-ui
update, and no safer); an extension drawing its own surface (Wayland can't place it in the bar,
and it loses the shared motion and glass).

Status: accepted, 2026-12-17.
