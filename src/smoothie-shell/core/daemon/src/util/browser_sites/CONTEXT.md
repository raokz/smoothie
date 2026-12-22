# browser_sites: which website in a browser uses the camera, microphone or screen

The privacy boards (camera `use_watch`, audio `in_use`, `capture`) see a process holding a
device. When that process is a browser of the Firefox family, this names the website instead of
the browser. The answer comes from the browser itself: Smoothie's startup hook
(`smoothie/.local/share/smoothie/browser/startup.sys.mjs`, loaded into each browser by
`root/etc/smoothie/browser-hook`) answers `sharing` on `$XDG_RUNTIME_DIR/smoothie-browser/<app>/<pid>.sock`
with one line now and one per change, from Gecko's own list of streams (`webrtcUI`). No PipeWire
or portal property carries the site: Firefox's streams say only "Zen" and the page's title.

- A pid is a browser's when it or an ancestor running the same program has a socket named by its
  pid (camera and audio are opened by the parent process, which owns the socket; the same-program
  rule keeps an app the browser started from being named by the browser's sites). The socket's
  peer must be that pid, so a socket another process made in its name names nothing.
- Each board owns one `BrowserSites` for its one device and holds a connection to a browser only
  while one of its rows is that browser: nothing is open while nothing is in use. Asking once per
  look would miss changes core can't see (a second tab joining a camera already open changes
  nothing in /proc or PipeWire), and Gecko's list arrives after the device opens, so a first
  answer is often empty.
- Two running copies of one browser (two profiles) share a row, and that row names no site: which
  copy's pages hold the device can't be told apart once their uses are one row (`add_use`).
- A connection that ends (a hook too old to answer, a hook that dropped a reader who fell behind)
  is opened again while the browser still holds the device: 5 s later, then twice as long after
  each hang-up in a row, up to 80 s, so a hook that can never answer isn't asked in a loop.
- The browser only names rows core already found; it can never hide one. A browser that doesn't
  answer, lists nothing for the device, or says garbage leaves the browser's own row. A private
  window's page has no site, so it shows as the browser's row too.
- Once named, a row keeps its sites while the board still sees the browser on the device: Gecko
  drops a stream before the device is released, and the row would otherwise turn back into the
  browser's for its last moments. A browser's row named late becomes the site's row in place
  (`UseBoard`, capture's `Board::rename`), so it doesn't end and land in "Recently".
- Sites are hosts with their port, as the browser's own prompts show them (`displayHostPort`, so an
  international name reads as written): the top page's, never an embedded frame's. A page whose
  microphone is muted or camera paused still has its stream; it isn't listed as using the device.
  One site in several tabs is one row with all its tabs.
- A screen capture can't be told apart per site: every site the browser lists as sharing a screen
  names each of its portal captures. A Stop on a site's row ends the captures named by that site
  alone, and for one other sites name too it asks the browser to stop that site's tabs
  (`stop-screen TAB`, the hook's `clearPermissionsAndStopSharing(["screen"])`, what the browser's
  own Stop Sharing calls: it forgets only the screen grant, never camera or microphone).
- One-shot asks (`ask`: tabs, focus, stop) get 500 ms and one line. They aren't checked against
  the socket's peer as `sharing` is: what they bring back is a tab to switch to or a count, not
  a name shown in the privacy panel.
- The browser's own floating sharing window needs no hiding: Gecko never shows it on Wayland
  (`webrtcIndicator.js`, `hideGlobalIndicator || isWayland`).
- A site's favicon comes from what the browser stored in Places (`getFaviconForPage`), never
  fetched from the network by core or the UI, so showing it tells no server the panel opened.
  The hook sends it as a `data:` URL (64 KiB at most), null at first and in a later line once
  read; a site with none stored yet is looked up again at its next change.
