# browser

The browser is a build target of this folder: Qt for WebAssembly (emscripten) compiles the same
shell UI that the desktop builds, and the website's "try it" demo (`www/tools/web-smoothie`) serves
the result. `if(EMSCRIPTEN)` in `ui/CMakeLists.txt` picks the browser sources; in C++ the switch
is Qt's `Q_OS_WASM`, in QML `Shell.inBrowser` (a constant bool). The desktop build never compiles
anything in this folder.

## What the browser build replaces

- `main.cpp` replaces `src/main.cpp`: no sockets to a runtime dir, no instance lock, no Wayland.
  It loads the fonts, opens the `WebDesktop`, starts `CoreClient` on the name `smoothie-core`, loads
  `Main`, and binds the `smoothie*` functions the page calls (open an app, keys, wheel, windows).
  It also defines `qInitResources_wasmfonts`: the Qt wasm build ships without its own fonts,
  but its platform plugin still calls their loader, so the link needs an empty one.
- `WebDesktop` is the compositor the page lacks: layers (background to lock), app frames in
  the three layouts of Settings > Windows (tiling, a scrolling strip of half-width columns,
  floating), five workspaces, focus, gaps and the Alt key bindings. Every change to its windows,
  focus or workspace is told to the page once per event-loop turn through
  `globalThis.smoothieDesktopChanged`, and `smoothieWindows` gives the page the state as JSON (each
  window's target rect, not its rect mid-animation, plus the workspace, the primary screen's
  name and the layout). `layersurface.cpp` and
  `appsurface.cpp` place their items in it instead of making Wayland surfaces.
- A file named like a desktop one (`layersurface`, `calculatorstart`, `keygrab`, `frametiming`,
  `appsurface`, `locksurface`, `desktopapplication`, `keptclipboard`, `backgroundeffect`, `launch`,
  `sessionlock`, `livecapture`, `videofeed`, `wallclock`, `tipwindow`) implements the same shared
  header. CMake lists the header once and compiles this folder's `.cpp` instead of the desktop one
  (`SMOOTHIE_UI_PLATFORM_PARTS`). A header keeps its desktop-only members behind `Q_OS_WASM`.
- The desktop-only sources (`SMOOTHIE_UI_DESKTOP_SOURCES`: installer, PDF, screen capture, GStreamer
  video, instance lock, hot reload, argument parsing) are not compiled.
- `TerminalView` paints the terminal's cell grid from frames the page sends; `WindowRim` paints
  the window rim. `qml/browser/` holds the browser-only QML (`WebTerminal`, window decor).
- `include/malloc.h` makes `malloc_trim` a no-op.

## The core link

The shell code talks to the core through `LineSocket` (`core/linesocket.h`): `QLocalSocket` on the
desktop, `JsLineSocket` here. `JsLineSocket` has the calls the shared code uses (`connectToServer`,
`disconnectFromServer`, `abort`, `state`, `readyRead`, `errorOccurred`...). It sends each line to
`globalThis.smoothieLink.send(id, text)` and the page answers through the embind functions
`smoothieLinkOpened`, `smoothieLinkData` and `smoothieLinkClosed`. The page side is `page/demo-core.js`: a
script that plays the core (topics, verbs, patches) from the demo data, so no real core runs in
the tab. With `?vm` the page instead boots a Linux machine in the tab (`page/linux.js`,
`www/tools/web-smoothie/linux`) that runs the real smoothie-core, and the link goes to its socket. That
core asks Hyprland about windows; `page/hypr-web.js` answers for `WebDesktop` through the
`smoothieLayout` and `smoothieStrip` bindings and `smoothieWindows`. A call the shared code starts using must
exist in `JsLineSocket` too.

## Assets and left-out QML

The fonts, the Adwaita icons and the `QtMultimedia` stub QML stay in `www/tools/web-smoothie`
(`SMOOTHIE_UI_BROWSER_ASSETS`). The icons are compiled in under `:/icons`, so `IconFiles` keeps
`:` theme roots in the browser build (the desktop skips them). `www/tools/web-smoothie/reach.py` lists the QML files nothing in the demo
reaches; `SMOOTHIE_UI_BROWSER_LEFT_OUT` names that list and CMake leaves those files out. Browser-only
shaders go in `src/browser/shaders/`.

## What the browser cannot do

No real windows, so apps are frames inside the one canvas; no Wayland protocols (session lock,
background blur, key grabs, screen capture), so the overview shows no live cards; no camera,
video decoding, PDF, installer or system clipboard history; the terminal is a small emulated
machine in the page.

## Keeping it building

A shell change must keep both targets compiling. A new shared file that needs Wayland, DRM,
GStreamer, D-Bus or processes goes in `SMOOTHIE_UI_DESKTOP_SOURCES`; a class the browser must do
differently gets a `src/browser/<name>.cpp` and an entry in `SMOOTHIE_UI_PLATFORM_PARTS`. Build it with
`www/tools/web-smoothie/build.sh`.
