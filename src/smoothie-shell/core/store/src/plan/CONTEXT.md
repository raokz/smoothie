# plan

`store.plan` and `store.news_read`: what an install, remove, Update all or repair would do,
worked out before the password prompt (STORE-BUILD.plan.md contract §4).

- Pacman does the planning, as the user, with `-p --print-format '%n %v %r %s'`
  (`-Sp --needed`, `-Sup --needed`, `-Rsp`) and `--noconfirm` so a provider or replace
  question takes its default instead of waiting on stdin. Printing takes no lock and needs no
  root. Lines starting `::` are pacman's notices on stdout, never packages. `%s` is the
  download pacman would still do (0 for a file already in its cache), so it is the plan's
  download; the installed delta comes from the sync DB's `%ISIZE%` minus the local size.
- Planning never touches pacman's real sync DBs: `--dbpath $XDG_CACHE_HOME/smoothie/store` holds
  `sync/*.db` downloaded by smoothie-store and `local` → `/var/lib/pacman/local`. Each `.db` comes
  from its repo's own servers, the first of three that answers (`pacman-conf --repo REPO Server`: on an installed machine
  `[smoothie]` and Arch's pinned day each have their own, not the mirrorlist's) with curl's
  `--remote-time` + `--time-cond`, so an unchanged DB is a 304 and the copy keeps the
  mirror's Last-Modified. A download is moved in only once it reads as a list: a Wi-Fi sign-in
  page answers any http address with 200, and its date of now would keep every later request a
  304. One refresh serves every plan for 5 minutes, and a lock on `sync/`
  keeps `smoothie-store check` and an open Store from downloading into it at once. A remove reads only
  `local`, so it never downloads.
- Behind: an install whose `-Sp` list holds a package that is already installed is a partial
  upgrade (the new app needs newer versions of installed packages). The plan becomes
  `-Sup --needed -- APP` and `system_first` counts the updates in it.
- `kind: packages` (Settings > Drivers, through core) names the packages itself (`install` or
  `remove`, never both) under its own `title`; its plan says `install` or `remove` like an
  app's, so the job and the sheet need nothing new. Its install is always behind the mirrors
  (`-Sup --needed -- NAMES`, helper `update NAMES`, `system_first` even with 0 updates): a
  driver package can depend on a bare `linux`, which `-Sp` never shows as an update.
- Replaces (`kind: packages` installs only): pacman's print mode skips the conflict check
  (`-p` sets `NOCONFLICTS`), so `-Sup` neither fails on a conflict nor lists what it would take
  out. The planner works that out itself (`planner/replaced.rs`, alpm's outer conflicts): an
  installed package outside the printed list is replaced when the sync `%CONFLICTS%` of a
  requested package or a new dependency (a printed row that is a target or not installed; the
  system-first upgrades run without `--ask`, so they never count) matches it, or its own local
  `%CONFLICTS%` matches one of those, by name or `%PROVIDES%`, with versions compared as pacman
  does (a versioned conflict matches a provide only through `=VERSION`; one parser for
  `NAME[OP VERSION]`, `smoothie_pacman::Relation`). They go in the plan's `replaces` (sorted names, `[]` when none; the caller
  names none itself), their installed size comes off `installed_delta`, and the sheet says
  "Replaces NAME". The way back from a driver is the same: drivers asks for an install of the
  stock package, which the driver's own `%CONFLICTS%` makes replace it. A plan with `replaces`
  runs as `store-helper replace` (job/CONTEXT.md); root works out again which of these it may
  take out, and its hook, not this list, is what pacman is held to. A plan with `replaces` and
  AUR builds or `ends_holds` is refused (`cant_replace`): `install-built` and `update --anyway`
  answer no conflict.
- `kind: install_anyway` (Install Anyway on a skipped app) plans like a packages install: always
  behind (`-Sup --needed -- PKG HELD...`), its plan's `kind` is `install`, and only it says
  `ends_holds: true`, which the job turns into `update --anyway`. HELD are the held packages
  `-Sp` finds PKG needs when run with the holds lifted (`pacman_print::printed_past_holds`,
  store/CONTEXT.md "Held packages"); they become targets, so the helper names them.
- Restart: `crate::restart_rule` over every package of an install or update plan, never a
  remove.
- Arch news: shown for Update all, repair and a behind install. An item counts when it is
  newer than the last full upgrade pacman's log says completed (none found: every item in the
  feed) and names an installed package: a word of its title, a whole `<code>` element, or an
  archlinux.org/packages link in its text. Title words can match short package names by chance
  (`code`, `linux`); that only adds a note unless the item also asks for manual intervention.
  "Manual intervention" anywhere in the item makes it `manual`; manual and not in
  `$XDG_STATE_HOME/smoothie/store/news-read` (one link per line, written by `store.news_read`)
  is `blocking`. The feed is kept 10 minutes; an unreachable feed is `news_checked: false` and
  never blocks.
- A plan's `id` is kept with the plan (the last 8, `KeptPlans` in serve) so `store.run {plan}`
  names a plan by id.
- AUR install: the target's dependencies come from `.SRCINFO` at the pinned commit (the same
  clone `store.script` shows and the helper builds), never from the RPC. `pacman -T` drops
  what is already satisfied; the rest is repo (by name or a repo package's `%PROVIDES%`) or
  another AUR package, resolved the same way (deps first in `aur`, at most 12). Repo rows are
  printed twice (runtime deps alone, then with build tools): a row only the second run has is
  `build_tool`, so tools pulled in by tools count too. AUR rows carry `source: aur`, no sizes.
- An app may come with packages (`[[with]]` in any of `smoothie/.local/share/smoothie/store/curated/*.toml`,
  read at each plan): an install of a repo app also installs its repo companions as targets,
  and when it has an AUR companion that isn't installed yet (Steam's GE-Proton) it plans as that
  companion's AUR install with the app and its repo companions as repo targets, so one
  `install-built` call installs all of them as explicit. A companion counts as there when a
  package of its name or of a name it provides is installed (`proton-ge-custom` built from
  source); when its AUR side can't be planned (offline, gone) the app plans alone. Companions of an AUR app are ignored;
  a remove never takes them.
- A package may need its service started (`[[service]]` with `package`, `start` units and `join`
  groups, in the same curated files, read at each plan). The plan's `services` is `{start, join}`:
  the de-duplicated union over the rows of reason `target`, empty lists when none; a remove
  plans none. The sheet says "Starts a background service" for it, and the job passes both to
  the helper (job/CONTEXT.md).
- `pacnew` is always 0 until a later slice counts the `.pacnew` files a plan would leave.
