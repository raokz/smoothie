(() => {
  const QUERY_PORT = 5101;
  const EVENT_PORT = 5102;
  const WORKSPACES = 5;
  const MORE_OF_A_REQUEST_MS = 2;
  const IDLE_AT_MOST_MS = 1000;
  const SETTINGS = '/home/user/.config/smoothie/settings.toml';
  const CHOICES = 'window-choices.lua';
  const SPACINGS = { none: [0, 0], compact: [3, 8], roomy: [6, 16] };
  const PLUGINS = 'plugin smoothie-float';
  const BATCH = '[[BATCH]]';
  const NO_OPTION = 'no such option';
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();

  function start(vm, desk) {
    const listeners = new Set();
    let seen = read();
    let gaps = SPACINGS.compact;
    let numbering = 'from_zero';
    let session = 0;
    const unknown = new Set();

    function read() {
      try {
        const state = JSON.parse(desk.windows() ?? '{}');
        state.windows ??= [];
        return state;
      } catch {
        return { windows: [] };
      }
    }

    function screen(state) {
      return state.screen || 'WEB-1';
    }

    function tiledLayout(state) {
      return state.layout === 'scrolling' ? 'scrolling' : 'dwindle';
    }

    function clients(state) {
      return state.windows.map((w, recency) => ({
        address: w.address, mapped: true, hidden: false,
        at: [Math.round(w.x), Math.round(w.y)], size: [Math.round(w.w), Math.round(w.h)],
        workspace: { id: w.ws, name: String(w.ws) }, floating: !!w.floating, pseudo: false, monitor: 0,
        class: w.class, title: w.title, initialClass: w.class, initialTitle: w.title, pid: 0,
        xwayland: false, pinned: false, fullscreen: 0, fullscreenClient: 0, grouped: [], tags: [],
        swallowing: '0x0', focusHistoryID: recency, inhibitingIdle: false, xdgTag: '', xdgDescription: '',
        contentType: 'none', stableId: w.stable_id,
      }));
    }

    function workspace(state, id) {
      const here = state.windows.filter((w) => w.ws === id);
      return {
        id, name: String(id), monitor: screen(state), monitorID: 0, windows: here.length,
        hasfullscreen: false, lastwindow: here[0]?.address ?? '0x0', lastwindowtitle: here[0]?.title ?? '',
        ispersistent: false, tiledLayout: tiledLayout(state),
      };
    }

    function workspaces(state) {
      const ids = new Set([state.space ?? 1, ...state.windows.map((w) => w.ws)]);
      return [...ids].filter((id) => id >= 1).sort((a, b) => a - b).map((id) => workspace(state, id));
    }

    function monitors(state) {
      const width = state.width ?? Math.round(innerWidth);
      const height = state.height ?? Math.round(innerHeight);
      const active = state.space ?? 1;
      return [{
        id: 0, name: screen(state), description: 'This browser tab', make: '', model: '', serial: '',
        width, height, refreshRate: 60, x: 0, y: 0,
        activeWorkspace: { id: active, name: String(active) }, specialWorkspace: { id: 0, name: '' },
        reserved: state.reserved ?? [0, 0, 0, 0], scale: 1, transform: 0, focused: true,
        dpmsStatus: true, vrr: false, solitary: '0', activelyTearing: false, disabled: false,
        currentFormat: 'XRGB8888', mirrorOf: 'none', availableModes: [`${width}x${height}@60.00Hz`],
      }];
    }

    function option(name) {
      const [inner, outer] = gaps;
      const css = (n) => ({ option: name, css: `${n} ${n} ${n} ${n}`, set: true });
      switch (name) {
        case 'general:gaps_in': return css(inner);
        case 'general:gaps_out': return css(outer);
        case 'general:border_size': return { option: name, int: 2, set: true };
        case 'decoration:rounding': return { option: name, int: 14, set: true };
        case 'decoration:active_opacity':
        case 'decoration:inactive_opacity':
        case 'decoration:fullscreen_opacity': return { option: name, float: 1, set: true };
        default: return null;
      }
    }

    function json(what, state) {
      const [name, ...rest] = what.split(' ');
      switch (name) {
        case 'monitors': return monitors(state);
        case 'workspaces': return workspaces(state);
        case 'activeworkspace': return workspace(state, state.space ?? 1);
        case 'clients': return clients(state);
        case 'activewindow': return clients(state).find((c, i) => state.windows[i].focused) ?? {};
        case 'binds': return [];
        case 'layers': return {};
        case 'devices': return { mice: [], keyboards: [], tablets: [], touch: [], switches: [] };
        case 'getoption': return option(rest.join(' '));
        default: return null;
      }
    }

    function answerJson(what, state) {
      const value = json(what, state);
      if (value !== null) return JSON.stringify(value);
      if (what.startsWith('getoption')) return NO_OPTION;
      return 'unknown request';
    }

    async function applyChoices() {
      let text = '';
      try {
        const out = await vm.exec('cat', [SETTINGS], { user: 'user' });
        text = out.exitCode === 0 ? String(out.stdout) : '';
      } catch {}
      const tables = {};
      let current = '';
      for (const line of text.split('\n')) {
        const table = /^\s*\[([^\]]+)\]\s*$/.exec(line);
        if (table) { current = table[1]; continue; }
        const pair = /^\s*([\w-]+)\s*=\s*"?(.*?)"?\s*$/.exec(line);
        if (pair) (tables[current] ??= {})[pair[1]] = pair[2];
      }
      const windows = tables.windows ?? {};
      gaps = SPACINGS[windows.spacing] ?? SPACINGS.compact;
      numbering = tables.bar?.numbering ?? numbering;
      desk.gaps(gaps[0], gaps[1]);
      desk.layout(windows.layout ?? 'tiling');
    }

    function lua(verb, code) {
      let m = /hl\.dsp\.focus\(\{\s*workspace\s*=\s*'(\d+)'/.exec(code);
      if (m) { focusWorkspace(Number(m[1])); return 'ok'; }
      m = /hl\.dsp\.focus\(\{\s*window\s*=\s*'address:(0x[0-9a-f]+)'/.exec(code);
      if (m) { desk.focusWindow(m[1]); return 'ok'; }
      m = /hl\.dsp\.window\.move\(\{\s*window\s*=\s*'address:(0x[0-9a-f]+)',\s*workspace\s*=\s*'(\d+)'/.exec(code);
      if (m) { desk.moveWindow(m[1], Number(m[2])); return 'ok'; }
      m = /hl\.dsp\.layout\('move ([+-]?[\d.]+)'\)/.exec(code);
      if (m) { desk.strip(Number(m[1])); return 'ok'; }
      m = /smoothie_run_again\(\[\[(.+?)\]\]\)/.exec(code);
      if (m) {
        if (m[1] === CHOICES) applyChoices();
        return 'ok';
      }
      if (code.includes('smoothie_bind_workspace_keys')) {
        applyChoices();
        return 'ok';
      }
      if (code.includes('get_loaded_plugins')) return PLUGINS;
      if (!unknown.has(code)) {
        unknown.add(code);
        console.debug('[hypr-web]', verb, code.slice(0, 160));
      }
      return verb === 'repl' ? '' : 'ok';
    }

    function answer(request) {
      const state = read();
      if (request.startsWith(BATCH)) {
        return request.slice(BATCH.length).split(';').map((one) => answerJson(one.replace(/^j\//, ''), state)).join('\n\n\n');
      }
      if (request.startsWith('j/')) return answerJson(request.slice(2), state);
      const verb = /^(dispatch|eval|repl) /.exec(request);
      if (verb) return lua(verb[1], request.slice(verb[0].length));
      if (request.startsWith('setcursor') || request === 'reload') return 'ok';
      return answerJson(request.replace(/^\//, ''), state);
    }

    async function serveQuery(conn) {
      const reader = conn.readable.getReader();
      let text = '';
      try {
        let chunk = await reader.read();
        while (!chunk.done) {
          text += decoder.decode(chunk.value, { stream: true });
          chunk = await Promise.race([
            reader.read(),
            new Promise((resolve) => setTimeout(() => resolve(null), MORE_OF_A_REQUEST_MS)),
          ]);
          if (chunk === null) break;
        }
        const writer = conn.writable.getWriter();
        await writer.write(encoder.encode(answer(text.trim())));
        await writer.close();
      } catch {}
      conn.close();
    }

    function emit(...lines) {
      if (!lines.length) return;
      const bytes = encoder.encode(lines.map((l) => l + '\n').join(''));
      for (const writer of listeners) writer.write(bytes).catch(() => listeners.delete(writer));
    }

    async function accept(port, serve) {
      const listener = vm.vsock.listen(port);
      for (;;) {
        const conn = await listener.accept();
        if (!conn) return;
        serve(conn);
      }
    }

    function whenIdle(then) {
      if (globalThis.requestIdleCallback) requestIdleCallback(then, { timeout: IDLE_AT_MOST_MS });
      else setTimeout(then, 0);
    }

    function follow(conn) {
      const writer = conn.writable.getWriter();
      listeners.add(writer);
      conn.closed?.then(() => listeners.delete(writer));
      whenIdle(() => {
        const space = read().space ?? 1;
        writer.write(encoder.encode(`workspacev2>>${space},${space}\n`)).catch(() => listeners.delete(writer));
      });
    }

    let announcing = false;
    function changed() {
      if (announcing) return;
      announcing = true;
      whenIdle(() => {
        announcing = false;
        announce();
      });
    }

    function announce() {
      const now = read();
      const lines = [];
      if (now.space !== seen.space) lines.push(`workspace>>${now.space}`, `workspacev2>>${now.space},${now.space}`);
      const before = new Map(seen.windows.map((w) => [w.address, w]));
      const after = new Map(now.windows.map((w) => [w.address, w]));
      for (const [address, w] of after) {
        const was = before.get(address);
        const hex = address.slice(2);
        if (!was) lines.push(`openwindow>>${hex},${w.ws},${w.class},${w.title}`);
        else if (was.ws !== w.ws) lines.push(`movewindow>>${hex},${w.ws}`, `movewindowv2>>${hex},${w.ws},${w.ws}`);
      }
      for (const address of before.keys()) if (!after.has(address)) lines.push(`closewindow>>${address.slice(2)}`);
      const focused = now.windows.find((w) => w.focused);
      const wasFocused = seen.windows.find((w) => w.focused);
      if (focused?.address !== wasFocused?.address) {
        lines.push(`activewindow>>${focused?.class ?? ''},${focused?.title ?? ''}`, `activewindowv2>>${focused?.address.slice(2) ?? ''}`);
      }
      seen = now;
      emit(...lines);
    }

    function focusWorkspace(num) {
      desk.workspace(Math.max(1, Math.min(WORKSPACES, num)));
    }

    function swipe(shift) {
      const from = read().space ?? 1;
      const to = from + (shift > 0 ? 1 : -1);
      desk.swipe(shift);
      emit(`smoothieswipe>>move,${session},${screen(seen)},${from},${to >= 1 && to <= WORKSPACES ? to : from},${shift}`);
    }

    function swipeEnd(shift, speed) {
      const from = read().space ?? 1;
      const projected = shift + speed * 0.15;
      const target = Math.abs(projected) >= 0.5 ? from + (projected > 0 ? 1 : -1) : from;
      focusWorkspace(target >= 1 && target <= WORKSPACES ? target : from);
      emit(`smoothieswipe>>end,${screen(seen)}`);
      session++;
    }

    globalThis.smoothieDesktopChanged = changed;
    accept(QUERY_PORT, serveQuery);
    accept(EVENT_PORT, follow);
    applyChoices();
    return {
      workspaces: WORKSPACES,
      numbering: () => numbering,
      focusWorkspace,
      swipe,
      swipeEnd,
      rise() {},
    };
  }

  globalThis.smoothieHyprWeb = { start };
})();
