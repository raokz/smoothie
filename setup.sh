#!/usr/bin/env bash
# Run as yourself, not with sudo: everything here is per-user (~, systemctl --user,
# the Hyprland session). The system half (root/apply.sh) asks for a password itself.
if [ "$EUID" -eq 0 ]; then
  echo "setup.sh: run it as your user, without sudo (it asks for sudo itself when needed)" >&2
  exit 1
fi
# A machine run from this checkout runs Smoothie from a dev prefix (docs/INSTALL-LAYOUT.md): this
# checkout's files and scripts linked there, its programs what the builds below install there
export SMOOTHIE_PREFIX=$HOME/.local/share/smoothie/dev

# One run at a time: pressing SUPER+SHIFT+R again while it runs just says so. flock holds
# the lock and -o keeps it out of this script's children, so a daemon started below
# doesn't hold it for the rest of the session.
# A build outside setup can hold the lock too (one started by hand takes it so the two
# don't link the same binary at once). Then this run waits for it, and says so, instead of
# showing the last run's sheet as if it were this one.
lock=${XDG_RUNTIME_DIR:-/tmp}/smoothie-setup.lock
running=${XDG_RUNTIME_DIR:-/tmp}/smoothie-setup.running
if [ -z "$SMOOTHIE_SETUP_LOCKED" ]; then
  SMOOTHIE_SETUP_LOCKED=1 flock -n -E 75 -o "$lock" "$(readlink -f "$0")" "$@"
  status=$?
  [ $status = 75 ] || exit $status
  # already running: bring its sheet back (hidden with Esc?)
  if kill -0 "$(cat "$running" 2>/dev/null)" 2>/dev/null; then
    "$SMOOTHIE_PREFIX/bin/smoothie-shell-send" open setup 2>/dev/null
    exit 75
  fi
  if [ -t 0 ]; then
    echo "setup.sh: waiting for a build to finish"
  else
    "$SMOOTHIE_PREFIX/bin/smoothie-shell-send" send setup step "$(date +%s)" "Waiting for a build to finish" 2>/dev/null
  fi
  SMOOTHIE_SETUP_LOCKED=1 exec flock -o "$lock" "$(readlink -f "$0")" "$@"
fi
unset SMOOTHIE_SETUP_LOCKED # (or a daemon started below would hand it to a later run)
echo $$ >"$running"
cd "$(dirname "$(readlink -f "$0")")" || exit 1

# Keeping a second machine current is `git pull` + SUPER+SHIFT+R (this script), so
# everything a change needs has to happen here: packages, system files, builds,
# links, services, daemons. Per-machine files stay untracked (monitors.lua).

# ── Progress ──
# From the keybind, the shell's setup sheet (smoothie-core's setup module, in src/smoothie-shell)
# takes the screen: what's happening, then how it went. In a terminal (smoothie-update) it's
# lines instead: smoothie-update shows them.
started=$SECONDS epoch=$(date +%s)
trouble=0
tmp=$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/smoothie-setup.XXXXXX")
trap 'rm -rf "$tmp" "$running"' EXIT
# smoothie-shell owns the notification name. While it's restarting nobody does, and a
# notify-send then would D-Bus-activate another notification daemon (dunst) in its place.
notifier_up() {
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.NameHasOwner org.freedesktop.Notifications 2>/dev/null |
    grep -q true
}
# sheet VERB [TEXT]: tell the sheet (step, pause, done, problems). Straight to the shell's
# socket, never through `smoothie-shell`: with nothing listening (mid-restart) that would start
# the shell and wait for it. No shell, no sheet; the run doesn't wait for one.
send=$SMOOTHIE_PREFIX/bin/smoothie-shell-send
sheet() {
  [ -t 0 ] || [ ! -x "$send" ] || "$send" send setup "$1" "$epoch" "${@:2}" 2>/dev/null
  return 0
}
step() {
  [ -t 0 ] && echo "setup.sh: $1"
  sheet step "$1"
}
# problem SUMMARY [BODY]: something failed; the rest still runs, and the end says so
problem() {
  trouble=1
  echo "setup.sh: $1${2:+ ($2)}" >&2
  notifier_up && notify-send -a Setup -u critical "setup.sh: $1" "$2"
}
# stow ARGS: stow, but a failure (a conflict with a file that is not ours) is reported with
# stow's own words, the keybind having nowhere to show them
stow() {
  local out why
  out=$(command stow "$@" 2>&1) && return 0
  why=$(printf '%s' "$out" | grep -i 'existing target\|cannot\|error' | head -n2 | tr '\n' ' ')
  problem "stow ${*: -1} failed" "${why:-${out%%$'\n'*}}"
  return 1
}
notice() {
  echo "setup.sh: $1: $2" >&2
  notifier_up && notify-send -a Setup -u critical "$1" "$2"
  return 0
}
step "Checking what changed"

# projects/ is src/ now (2026-11-14). A pull moves the code, and leaves behind what git
# ignores (build outputs, caches) in a projects/ nothing reads any more: out of the repo,
# kept a while in ~/.cache in case something there mattered. The builds below make it all
# again under src/.
if [ -d projects ]; then
  mkdir -p ~/.cache/smoothie
  mv projects ~/.cache/smoothie/old-projects-"$(date +%Y%m%d-%H%M%S)"
fi

# ── The dev prefix ──
# tools/install dev-install (make dev-install): this checkout's files and scripts linked into
# SMOOTHIE_PREFIX, and what the session reads from home (units rendered from their templates, the
# D-Bus files, environment.d). First, before anything below writes ~/.local/state/smoothie.
# systemd ignores a drop-in dir that is itself a symlink (an older stow made some): real ones
# first, so what is rendered or linked into them lands in home, not in this checkout.
for src in smoothie/.config/systemd/user/*.d; do
  d=~/.config/systemd/user/${src##*/}
  [ -L "$d" ] && rm "$d"
  mkdir -p "$d"
done
# setup.sh used to copy FileManager1's activation file into home; smoothie-first-login links it now
fm1=~/.local/share/dbus-1/services/org.freedesktop.FileManager1.service
[ -f "$fm1" ] && [ ! -L "$fm1" ] && grep -qsx 'SystemdService=smoothie-core.service' "$fm1" && rm "$fm1"
# A machine set up before smoothie-first-login has a monitors.lua (or the older monitors.conf):
# looked at before it makes one (the pointer speed below)
set_up_before=0
[ -e ~/.config/hypr/monitors.lua ] || [ -e ~/.config/hypr/monitors.conf ] && set_up_before=1
# A machine set up before the prefix runs the copies setup.sh installed into home. The units, keys
# and scripts name the prefix from now on, before the builds below install there (and whether or
# not they succeed): each copy goes into the prefix where it has none yet, and a build overwrites
# it. A copy carried makes its project build again, whatever its stamp says.
carry() { # carry OLD NEW: true when it copied
  { [ -f "$1" ] || [ -d "$1" ]; } && [ ! -L "$1" ] && [ ! -e "$2" ] && [ ! -L "$2" ] || return 1
  mkdir -p "${2%/*}" && cp -a "$1" "$2"
}
smoothie_cache=${XDG_CACHE_HOME:-$HOME/.cache}/smoothie
for name in smoothie-core smoothie-core-ctl smoothie-recolour smoothie-depth smoothie-cleanup smoothie-store smoothie-ui; do
  carry ~/.local/bin/$name "$SMOOTHIE_PREFIX/bin/$name" && rm -f "$smoothie_cache/setup/smoothie-shell-src"
done
carry ~/.local/lib/smoothie/qml/Smoothie/Calculator "$SMOOTHIE_PREFIX/lib/smoothie/qml/Smoothie/Calculator" &&
  rm -f "$smoothie_cache/setup/smoothie-shell-src"
for name in smoothie-shell-send smoothie-nightlight smoothie-caret; do
  carry ~/.local/bin/$name "$SMOOTHIE_PREFIX/bin/$name"
done
carry ~/.local/bin/smoothie-inbox "$SMOOTHIE_PREFIX/bin/smoothie-inbox" && rm -f "$smoothie_cache/inbox.stamp"
carry ~/.local/bin/smoothie-link "$SMOOTHIE_PREFIX/lib/smoothie/libexec/smoothie-link" && rm -f "$smoothie_cache/link.stamp"
for name in smoothie-mount smoothie-gio-launch; do
  carry ~/.local/share/smoothie/libexec/$name "$SMOOTHIE_PREFIX/lib/smoothie/libexec/$name"
done
for so in ~/.local/share/smoothie/plugins/*.so; do
  [ -e "$so" ] && carry "$so" "$SMOOTHIE_PREFIX/lib/smoothie/plugins/${so##*/}"
done
if ! out=$(PREFIX=$SMOOTHIE_PREFIX tools/install dev-install 2>&1); then
  problem "the dev prefix wasn't laid out" "$(tail -n 3 <<<"$out")"
fi
[ -n "$out" ] && echo "$out" >&2
# Smoothie's defaults for zsh, the terminals, btop, VS Code, the flags files and makepkg were stow's
# links into this checkout, which apps and people wrote through: each becomes the account's own
# file, with what was written there (tools/move-defaults), before smoothie-first-login makes the ones
# that load the prefix's copies where a link was. stow no longer links them.
tools/move-defaults || problem "Smoothie's defaults for zsh and the apps weren't moved" "they stay links into the checkout until a run that can"
# What an account keeps of its own, made where missing (as at each login, by its unit): the
# Hyprland files, the Welcome and dictation-off for an account new to Smoothie, the D-Bus names
smoothie/.local/share/smoothie/libexec/smoothie-first-login

# The running session's services get the prefix now, before any of them is restarted below
# (environment.d/50-smoothie.conf sets the same from the next login): SMOOTHIE_PREFIX, the prefix's
# folders first on PATH and its share first in XDG_DATA_DIRS (uwsm's env file, desktop entries).
# The old layout's shims folder leaves PATH: its links go below, the prefix has the shims.
prefix_path=$SMOOTHIE_PREFIX/lib/smoothie/shims:$SMOOTHIE_PREFIX/lib/smoothie/bin:$SMOOTHIE_PREFIX/bin
old_shims=$HOME/.local/share/smoothie/shims
in_front() { # in_front LIST FRONT: FRONT, then LIST's folders (colon-separated) not in it, the old shims aside
  local out=$2 dir dirs
  IFS=: read -ra dirs <<<"$1"
  for dir in "${dirs[@]}"; do
    [[ -z $dir || $dir == "$old_shims" || ":$2:" == *":$dir:"* ]] || out+=:$dir
  done
  printf '%s' "$out"
}
manager_env=$(systemctl --user show-environment 2>/dev/null)
manager_path=$(sed -n 's/^PATH=//p' <<<"$manager_env")
manager_data=$(sed -n 's/^XDG_DATA_DIRS=//p' <<<"$manager_env")
systemctl --user set-environment "SMOOTHIE_PREFIX=$SMOOTHIE_PREFIX" \
  "PATH=$(in_front "${manager_path:-/usr/local/bin:/usr/bin}" "$prefix_path")" \
  "XDG_DATA_DIRS=$(in_front "${manager_data:-/usr/local/share:/usr/share}" "$SMOOTHIE_PREFIX/share")"

# ── AUR packages ──
# packages.txt "aur:" lines that aren't installed: pacman can't fetch them, so build them
# here as you (makepkg won't run as root), all at once. root/apply.sh installs the result
# below, in the same password prompt. -d skips makepkg's dependency check: pacman -U
# installs the dependencies from the repos. A build left from a run whose password prompt
# was cancelled is installed as it is, not built again.
# The AUR keeps one git repo per package base, which can build several packages
# (otf-geist is one of geist-font's eleven): the base is looked up, and only the package
# asked for is installed.
aur_cache=${XDG_CACHE_HOME:-$HOME/.cache}/smoothie/aur
aur_built=() aur_todo=() aur_pids=() aur_dirs=()
declare -A aur_ok  # builds that finished well
declare -A aur_base_pid  # a base's folder -> its build (two packages of one base: one build)
# the files of the package $1 among the ones the PKGBUILD here would make
aur_files() {
  local f name
  while read -r f; do
    name=${f##*/} name=${name%-*} name=${name%-*} name=${name%-*}  # -ver-rel-arch.pkg.tar.*
    [ "$name" = "$1" ] && echo "$f"
  done < <(makepkg --packagelist)
}
# (a packages.txt that can't be read gives no packages here, and the system half below
# reports it)
for pkg in $(root/packages aur 2>/dev/null); do
  pacman -T "$pkg" >/dev/null || aur_todo+=("$pkg")
done
if [ ${#aur_todo[@]} -gt 0 ]; then
  step "Building ${aur_todo[*]} from the AUR. Your password comes after."
  mkdir -p "$aur_cache"
  for pkg in "${aur_todo[@]}"; do
    # (sed, not jq: a first run gets here before any package is installed)
    base=$(curl -fsS --max-time 15 "https://aur.archlinux.org/rpc/v5/info?arg[]=$pkg" |
      sed -n 's/.*"PackageBase":"\([^"]*\)".*/\1/p')
    dir=$aur_cache/${base:-$pkg}
    aur_dirs+=("$dir")
    if [ -n "$base" ] && [ -n "${aur_base_pid[$dir]}" ]; then
      aur_pids+=("${aur_base_pid[$dir]}")
      continue
    fi
    (
      [ -n "$base" ] || { echo "$pkg: not found on the AUR"; exit 1; }
      # (a clone with no commits: one of the package's own name, before the base was looked up)
      git -C "$dir" rev-parse -q --verify HEAD >/dev/null 2>&1 || rm -rf "$dir"
      if [ -d "$dir/.git" ]; then
        git -C "$dir" pull -q --ff-only
      else
        git clone -q "https://aur.archlinux.org/$base.git" "$dir"
      fi || exit 1
      cd "$dir" || exit 1
      while read -r f; do [ -f "$f" ] && exit 0; done < <(aur_files "$pkg")
      makepkg -df --noconfirm
    ) >"$dir.log" 2>&1 &
    aur_pids+=($!)
    aur_base_pid[$dir]=$!
  done
  for i in "${!aur_todo[@]}"; do
    pkg=${aur_todo[i]}
    # (a second wait on a pid gets 127: the first one's result is kept)
    if ! { [ -n "${aur_ok[${aur_pids[i]}]}" ] || wait "${aur_pids[i]}"; }; then
      problem "$pkg (AUR) failed to build" "see ${aur_dirs[i]}.log"
      continue
    fi
    aur_ok[${aur_pids[i]}]=1
    while read -r f; do
      [ -f "$f" ] && aur_built+=("$f")
    done < <(cd "${aur_dirs[i]}" && aur_files "$pkg")
  done
fi

# The camera's drivers are a repo of their own (src/smoothie-camera/kernel), needed only with an IPU7
[ -d /sys/module/intel_ipu7 ] && ! git submodule update -q --init src/smoothie-camera/kernel &&
  problem "the camera's drivers didn't download" "git submodule update --init src/smoothie-camera/kernel"

# ── System half ──
# root/apply.sh: missing packages.txt packages, root/etc files. Asks for a password only
# when something is pending: a polkit dialog when run from the keybind, sudo in a terminal.
# Under smoothie-update (SMOOTHIE_PROMPTS_UNSEEN) the terminal can't show a prompt: sudo only while
# its password is still cached, else the dialog.
# system_changes NEXT [AUR_PACKAGE...]: applies what is pending (with the AUR packages built
# above), NEXT naming the step the run goes on with; false when nothing could be checked or applied
root_log=${XDG_CACHE_HOME:-$HOME/.cache}/smoothie-setup-root.log root_logged=
system_changes() {
  local next=$1 check_errors pending state applied root_output hypr_before
  shift
  check_errors=$(mktemp)
  pending=$(root/apply.sh check "$@" 2>"$check_errors")
  state=$?
  [ $state -gt 1 ] && problem "couldn't check the system changes" "$(head -c 400 "$check_errors")"
  rm -f "$check_errors"
  [ $state = 1 ] || return $state
  # the sheet steps aside: the password prompt needs the screen and the keyboard
  [ -t 0 ] && echo "setup.sh: needs your password for: $(echo "$pending" | paste -sd ' ')"
  sheet pause
  hypr_before=$(pacman -Q hyprland 2>/dev/null)
  if [ -t 0 ] && { [ -z "${SMOOTHIE_PROMPTS_UNSEEN:-}" ] || sudo -n true 2>/dev/null; }; then
    sudo root/apply.sh apply "$@"
    applied=$? root_output="its output is above"
  else
    [ -n "$root_logged" ] || : >"$root_log"
    root_logged=1
    pkexec "$PWD/root/apply.sh" apply "$@" >>"$root_log" 2>&1
    applied=$? root_output="see ${XDG_CACHE_HOME:-~/.cache}/smoothie-setup-root.log"
  fi
  case $applied in
    0) ;;
    126|127) problem "skipped system changes" "$pending" ;;
    *) problem "system changes failed" "$root_output" ;;
  esac
  [ -n "$hypr_before" ] && [ "$(pacman -Q hyprland 2>/dev/null)" != "$hypr_before" ] &&
    notice "Hyprland was updated" "Log out and back in: the plugins are built for the new version."
  step "$next"
  [ $applied = 0 ]
}
system_changes "Linking configs and restarting what changed" "${aur_built[@]}"
system_done=$?
! id -nG "$USER" | tr ' ' '\n' | grep -qx input && id -nG | tr ' ' '\n' | grep -qx input &&
  notice "Restart when you can" "Smoothie no longer uses the input group, which lets programs read what you type. Open programs keep it until a restart."
# Once every AUR package is installed, what makepkg downloaded and made goes (5 GB for
# Proton); the clones stay for the next update
if [ ${#aur_todo[@]} -eq 0 ] || pacman -T "${aur_todo[@]}" >/dev/null; then
  for clone in "$aur_cache"/*/.git; do
    git -C "${clone%/.git}" clean -qfdx 2>/dev/null
  done
fi

# smoothie-theme renders smoothie-shell's springs too (share/smoothie/feels.json, smoothie-shell's to install)
make -s -C src/smoothie-shell install-data PREFIX="$SMOOTHIE_PREFIX" ||
  problem "smoothie-shell's data didn't install" "make -C src/smoothie-shell install-data"
# Render the chosen theme scheme first: the configs stowed below import its output.
if ! err=$(./smoothie/.local/share/smoothie/bin/smoothie-theme render 2>&1 >/dev/null); then
  echo "$err" >&2
  notifier_up && notify-send -a Setup -u critical "setup.sh aborted" "$err"
  exit 1
fi
# GTK's interface fonts follow the chosen fonts (the fontconfig file is in the render above)
if ! err=$(./smoothie/.local/share/smoothie/bin/smoothie-theme gsettings 2>&1 >/dev/null); then
  problem "GTK fonts not set" "$err"
fi

# The session's variables (the uwsm env file, PATH aside) as NAME=VALUE lines, shell-quoted
uwsm_env() (
  . <(sed "s|@SMOOTHIE_PREFIX@|$SMOOTHIE_PREFIX|g" uwsm/.config/uwsm/env.in)
  for v in $(grep -oP '^export \K\w+' uwsm/.config/uwsm/env.in | grep -vx PATH); do
    printf '%s=%q\n' "$v" "${!v}"
  done
)
# Only a login has loaded them, and the builds' ones (sccache, mold, ccache) are among them:
# a first run from a terminal builds with the same, so the first SUPER+SHIFT+R finds the
# caches warm. After the packages: they decide what is installed.
eval "$(uwsm_env | sed 's/^/export /')"

# ── Builds, in the background ──
# They need the packages above (Hyprland's headers), and only the reload at the end needs
# them done, so everything up to there runs meanwhile. Each build's output is kept for
# the report if it fails.
# Each runs in background.slice like every build, so the desktop stays smooth, in a scope
# of its own weighted 4x the others there (agents' scratch builds): this run waits on them.
first=(systemd-run --user --scope --quiet --collect --slice=background.slice -p CPUWeight=400 --)
[ -S "${XDG_RUNTIME_DIR:-/run/user/$UID}/bus" ] || first=()
# Under 8 GB of RAM they take turns, the detached ones below too, each on one rustc per 3 GB:
# one takes up to 2.9 GB (smoothie-core, the inbox's WhatsApp crate), and on 4 GB two side by side
# filled RAM and swap until systemd-oomd killed the build. A C++ compiler takes ~0.5 GB, so
# C++ builds (smoothie-ui) run one per GB, the last GB left to the desktop. (flock -o: a build's
# sccache server outlives it, and must not keep the lock.)
# background.slice holds builds to half the RAM (background.slice.d/smoothie.conf), there less
# than the one rustc needs, which then swaps with RAM to spare until it is killed for
# stalling: such a machine's builds get what the apps get, 85%.
mem_gib=$((($(awk '/^MemTotal/{print $2}' /proc/meminfo) + 524288) / 1048576))
small=~/.config/systemd/user/background.slice.d/small-machine.conf
if [ "$mem_gib" -lt 8 ]; then
  rust_jobs=$((mem_gib / 3 > 0 ? mem_gib / 3 : 1))
  cpp_jobs=$((mem_gib > 2 ? mem_gib - 1 : 1))
  cpp_jobs=$((cpp_jobs < $(nproc) ? cpp_jobs : $(nproc)))
  export CARGO_BUILD_JOBS=$rust_jobs CMAKE_BUILD_PARALLEL_LEVEL=$cpp_jobs
  first+=(flock -o "${XDG_RUNTIME_DIR:-/tmp}/smoothie-setup-builds.lock")
  if [ ! -e "$small" ]; then
    mkdir -p "${small%/*}" && printf '[Slice]\nMemoryHigh=85%%\n' >"$small"
    systemctl --user daemon-reload 2>/dev/null
  fi
else
  rm -f "$small"
fi
build_pids=() build_msgs=() build_logs=()
build() { # build "FAILURE MESSAGE" CMD...
  local msg=$1
  shift
  build_logs+=("$tmp/build${#build_pids[@]}.log")
  "${first[@]}" "$@" >"${build_logs[-1]}" 2>&1 &
  build_pids+=($!)
  build_msgs+=("$msg")
}
# Every build installs into the dev prefix (PREFIX=$SMOOTHIE_PREFIX).
# The Hyprland plugins (smoothie-press, -drag, -glide, -swipe, -hyprskeleton, -resize, -shake, -caret; every Makefile
# that installs into lib/smoothie/plugins); must exist before the reload below.
# smoothie-hypr-plugins.path runs the same script after a Hyprland update that skipped this.
build "the Hyprland plugins failed to build" smoothie/.local/share/smoothie/bin/smoothie-hypr-plugins build
# smoothie-shell-send: how keys and scripts reach the shell in ~1 ms
build "smoothie-shell-send failed to build" make -s -C src/smoothie-shell-send install PREFIX="$SMOOTHIE_PREFIX"
# smoothie-gio-launch: apps GLib starts (GTK apps opening links and files, the desktop portal)
# get a scope of their own and a launch card; the uwsm env file points GIO_LAUNCH_DESKTOP at it
build "smoothie-gio-launch failed to build" make -s -C src/smoothie-gio-launch install PREFIX="$SMOOTHIE_PREFIX"
# smoothie-mount: connects a network share for the shell and answers its questions (login, a
# new host's key) through smoothie-core, so gvfs keeps a remembered password itself
build "smoothie-mount failed to build" make -s -C src/smoothie-mount install PREFIX="$SMOOTHIE_PREFIX"
# smoothie-windows-boot: starts the Windows of another disk from the start menu; the installer and
# its repair put it on the EFI partition
build "smoothie-windows-boot failed to build" make -s -C src/smoothie-windows-boot install PREFIX="$SMOOTHIE_PREFIX"
# smoothie-nightlight: the night light, fading the screen warmer on a schedule
build "smoothie-nightlight failed to build" make -s -C src/smoothie-nightlight install PREFIX="$SMOOTHIE_PREFIX"
# smoothie-qt-theme: Qt apps' colours and fonts, a plugin uwsm/env's QT_PLUGIN_PATH points Qt at
build "Qt apps' theme failed to build" make -s -C src/smoothie-qt-theme install PREFIX="$SMOOTHIE_PREFIX"
# smoothie-camera: every camera, run by a system service (smoothie-camera.service) as its own user.
# Built here into src/smoothie-camera/build; root/apply.sh installs that into /usr/lib/smoothie-camera
# once the builds finish, in a second password prompt. What the old user service left: its
# programs, and what Intel's 3A learned (now kept by the service)
build "smoothie-camera failed to build" make -s -C src/smoothie-camera
# Auto framing's face finder (pinned in src/smoothie-camera/face-model), into the same build folder
build "Auto framing's face finder didn't download" src/smoothie-camera/face-model.sh
rm -rf ~/.local/bin/smoothie-camera ~/.local/bin/smoothie-camera-stream \
  "${XDG_STATE_HOME:-$HOME/.local/state}/smoothie-camera"
# hyprlock's leftovers (its canvas build, its colours): smoothie-ui draws the lock
rm -rf ~/.local/share/smoothie/plugins/hyprlock "${XDG_CACHE_HOME:-$HOME/.cache}/smoothie-lockcanvas" \
    ~/.config/smoothie/theme/hypr.conf
# Now Playing covers left beside plays.json before they moved to smoothie-media/covers
find "${XDG_CACHE_HOME:-$HOME/.cache}/smoothie-media" -maxdepth 1 -type f -regextype posix-extended \
    -regex '.*/[0-9a-f]{40}(\.part)?' -delete 2>/dev/null
# The inbox daemons (src/smoothie-inbox, Rust): several minutes the first time, nothing
# when its source didn't change. Detached; it reports its own failures and moves running
# daemons onto the new binary. No unit is enabled here: adding an account in the Inbox
# window enables that service's (smoothie-inbox@.service), so one nobody uses never runs.
setsid -f "${first[@]}" src/smoothie-inbox/install.sh >/dev/null 2>&1 </dev/null
# The phones-and-tablets link (src/smoothie-link, Rust): a few minutes the first time, nothing
# when its source didn't change. Detached; it reports its own failures, then runs the daemon
# (smoothie-link.service) on what it built.
setsid -f "${first[@]}" src/smoothie-link/install.sh >/dev/null 2>&1 </dev/null
# Intel's camera stack, where there's an IPU7 (a few minutes the first time), into
# ~/.local/opt/smoothie-camera. Detached; it reports its own failures, and root/apply.sh installs it
# for the camera service at the next run. Until then, the camera runs on libcamera.
[ -d /sys/module/intel_ipu7 ] && setsid -f "${first[@]}" src/smoothie-camera/intel.sh >/dev/null 2>&1 </dev/null

# ── Changed since the last run? ──
# changed NAME PATH...: true when the contents of PATH (files, or dirs, through symlinks)
# differ from the last time NAME was asked, or there was no last time. A reload or a
# restart only happens when what it reads changed, so a run with nothing new is quiet.
stamps=${XDG_CACHE_HOME:-$HOME/.cache}/smoothie/setup
mkdir -p "$stamps"
changed() {
  local name=$1 now
  shift
  now=$(find -L "$@" -type f ! -path '*/__pycache__/*' -print0 2>/dev/null | LC_ALL=C sort -z |
    xargs -0 -r sha1sum | sha1sum)
  [ "$(cat "$stamps/$name" 2>/dev/null)" = "$now" ] && return 1
  echo "$now" >"$stamps/$name"
}
theme=~/.config/smoothie/theme

# What Smoothie installs here (root/packages store), for the Store: "NAME" or "NAME optional"
# per line. It offers Remove only for the optional ones and shows the rest as part of Smoothie.
# Written only when it differs; a list that can't be read leaves the last one in place.
part_of_smoothie=${XDG_STATE_HOME:-$HOME/.local/state}/smoothie/store/part-of-smoothie
if store_list=$(root/packages store 2>/dev/null) && [ "$store_list" != "$(cat "$part_of_smoothie" 2>/dev/null)" ]; then
  mkdir -p "${part_of_smoothie%/*}"
  echo "$store_list" >"$part_of_smoothie.new" && mv "$part_of_smoothie.new" "$part_of_smoothie"
fi

# feature_off ID: true when the machine's settings.toml lists the Smoothie feature ID under
# [features] off (the catalog is smoothie/.local/share/smoothie/features.toml). Nothing of an off
# feature is enabled or restarted below, or core's switch would be undone by every run.
feature_off() {
  awk '/^\[/ { in_features = ($0 == "[features]") } in_features' ~/.config/smoothie/settings.toml 2>/dev/null |
    grep -qF "\"$1\""
}
export -f feature_off

# smoothie-shell (src/smoothie-shell): smoothie-core (Rust) and smoothie-ui (Qt Quick), installed into the
# prefix's bin, only when their source changed (or they aren't there). Several minutes the
# first time, build trees in ~/.cache/smoothie; the shell starts at the end of the run, once
# it's built. A failed build is tried again next run.
shell_src=(src/smoothie-shell/Makefile src/smoothie-shell/core/Cargo.toml src/smoothie-shell/core/Cargo.lock
  src/smoothie-shell/core/proto src/smoothie-shell/core/daemon/src src/smoothie-shell/core/ctl
  src/smoothie-shell/core/kit src/smoothie-shell/core/modules
  src/smoothie-shell/core/picture src/smoothie-shell/core/recolour src/smoothie-shell/core/depth
  src/smoothie-shell/core/cleanup src/smoothie-shell/core/pinentry src/smoothie-shell/core/sharepick
  src/smoothie-shell/core/store
  src/smoothie-shell/core/storecat src/smoothie-shell/core/drivercat src/smoothie-shell/core/fetch src/smoothie-shell/core/textmatch
  src/smoothie-shell/core/collections
  src/smoothie-shell/ui/CMakeLists.txt src/smoothie-shell/ui/feels.json src/smoothie-shell/ui/src src/smoothie-shell/ui/calculator
  src/smoothie-shell/ui/qml src/smoothie-shell/ui/shaders)
shell_built=1
for name in smoothie-ui smoothie-core smoothie-recolour smoothie-depth smoothie-cleanup smoothie-pinentry smoothie-store; do
  [ -x "$SMOOTHIE_PREFIX/bin/$name" ] || shell_built=0
done
[ -x "$SMOOTHIE_PREFIX/lib/smoothie/libexec/smoothie-share-picker" ] || shell_built=0
if changed smoothie-shell-src "${shell_src[@]}" || [ $shell_built = 0 ]; then
  build "smoothie-shell failed to build" sh -c 'make -s -C src/smoothie-shell install PREFIX="$1" || { rm -f "$0"; exit 1; }' \
    "$stamps/smoothie-shell-src" "$SMOOTHIE_PREFIX"
fi

# Scratch build trees agents leave in ~/.cache/smoothie (one per task, 1-20 GB each, a few
# hundred GB in a busy day): any cargo or CMake tree, whatever its name, also one level into
# a task's folder of trees, is removed once nothing has built in it for a day and no running
# process works in it (its cwd or CARGO_TARGET_DIR). The trees the Makefiles and tools/check
# build in stay, and so does everything that isn't a build tree (data, agents' source copies).
(
  root=${XDG_CACHE_HOME:-$HOME/.cache}/smoothie
  cd "$root" 2>/dev/null || exit
  in_use=$(for p in /proc/[0-9]*; do
    readlink "$p/cwd"
    tr '\0' '\n' <"$p/environ" | sed -n 's/^CARGO_TARGET_DIR=//p'
  done 2>/dev/null | sed 's|/*$|/|')
  for tree in */ */*/; do
    tree=${tree%/}
    case ${tree%%/*} in
      core-target | link-target | inbox-target | shell-core-target | shell-ui-build | ui-build | qt-theme-build | link-android-target) continue ;;
    esac
    [ -e "$tree/CACHEDIR.TAG" ] || [ -e "$tree/build.ninja" ] || continue
    case $in_use in *"$root/$tree/"*) continue ;; esac
    recent=$(find "$tree" -maxdepth 3 -mmin -1440 -print -quit) || continue
    [ -n "$recent" ] && continue
    rm -rf "$tree"
    [ "$tree" = "${tree%/*}" ] || rmdir "${tree%/*}" 2>/dev/null
  done
) &

# stow links files, never whole folders (.stowrc: --no-folding), so an app that writes into
# ~/.config/Code or ~/.local/share/applications writes into the real folder, not this repo.
# Once per machine: a folder an older run linked whole is made real, and what apps and builds
# wrote into the repo through it (ignored files) moves there (mv: an app holding one open keeps
# it); stow below links the rest, new files not yet committed included.
if [ ! -e "$stamps/unfolded" ]; then
  repo=$(pwd -P)
  while IFS= read -r -d '' l; do
    t=$(readlink -f "$l") rel=${l#~/}
    [ -d "$t" ] && [[ $t == "$repo"/*/"$rel" ]] || continue
    rm "$l" && mkdir "$l" || continue
    git -C "$t" ls-files -z --others --ignored --exclude-standard . | while IFS= read -r -d '' f; do
      mkdir -p "$(dirname "$l/$f")" && mv "$t/$f" "$l/$f"
    done
  done < <(find ~/.config ~/.local -type l -xtype d -print0 2>/dev/null)
  touch "$stamps/unfolded"
fi

# The terminal's shell (the prefix's share/smoothie/zsh, which ~/.zshrc loads). Oh My Zsh and the
# plugins it loads aren't in the repos: cloned once, where Oh My Zsh looks for them. An older run
# that found no ~/.oh-my-zsh made that a link into this repo (taken away here if so). Terminals
# that are open keep the shell they have: a new one, or `exec zsh`, has the new settings.
[ -L ~/.oh-my-zsh ] && rm ~/.oh-my-zsh
zsh_clones=(ohmyzsh/ohmyzsh ~/.oh-my-zsh
  Aloxaf/fzf-tab ~/.oh-my-zsh/custom/plugins/fzf-tab
  zsh-users/zsh-autosuggestions ~/.oh-my-zsh/custom/plugins/zsh-autosuggestions
  zsh-users/zsh-completions ~/.oh-my-zsh/custom/plugins/zsh-completions
  zsh-users/zsh-syntax-highlighting ~/.oh-my-zsh/custom/plugins/zsh-syntax-highlighting)
for ((i = 0; i < ${#zsh_clones[@]}; i += 2)); do
  [ -e "${zsh_clones[i + 1]}" ] && continue
  git clone -q --depth 1 "https://github.com/${zsh_clones[i]}.git" "${zsh_clones[i + 1]}" ||
    problem "Couldn't fetch ${zsh_clones[i]}" "zsh starts without it until a run that can"
done

# anyrun is gone (smoothie-shell's launcher replaced it; root/apply.sh uninstalls the package):
# what it left behind, its config (a link into this repo, which no longer has it), its AUR
# build (~2 GB) and its logs
rm -rf ~/.config/anyrun "$aur_cache/anyrun" "$aur_cache/anyrun.log" ~/.cache/anyrun-clip*

# ghostty is gone too (kitty replaced it): the links stow made into its package, which the repo no
# longer has, and the file that loaded Smoothie's settings. A "user" file beside it stays.
ghostty_dropin=~/.config/systemd/user/app-com.mitchellh.ghostty.service.d
[ -L "$ghostty_dropin/override.conf" ] && rm "$ghostty_dropin/override.conf" && rmdir "$ghostty_dropin" 2>/dev/null
if [ -L ~/.config/ghostty/config ] || grep -qs '^config-file = .*/share/smoothie/ghostty/config$' ~/.config/ghostty/config; then
  rm ~/.config/ghostty/config
  rmdir ~/.config/ghostty 2>/dev/null
fi
rm -f ~/.config/smoothie/theme/ghostty ~/.config/smoothie/theme/ghostty-glass
# smoothie-core's key and click stream keeps the volume core gives it (smoothie-core.conf there), and
# other programs may add their own PipeWire client files, so the folder stays real.
mkdir -p ~/.config/pipewire/client.conf.d
# ~/.config/smoothie holds the theme smoothie-theme writes and the shell's settings beside the
# night light's schedule, so it stays a real folder too.
mkdir -p ~/.config/smoothie
# Not the templates (NAME.in: dev-install renders them into home), nor the D-Bus files for names
# other packages also serve (dev-install and smoothie-first-login link them from the prefix), nor the
# shims (the prefix's lib/smoothie/shims has them), nor makepkg.conf (the prefix's etc has it). stow
# -R leaves what it ignores: the shims' old links go here (a shell started before has their folder on PATH, and finds the real tools past it).
smoothie_stow=(--ignore='\.in$' --ignore='dbus-1/services/org\.(freedesktop\.Notifications|gnome\.keyring\.[A-Za-z]+)\.service'
  --ignore='share/smoothie/shims' --ignore='pacman/makepkg\.conf')
if [ -L "$old_shims" ]; then
  rm "$old_shims"
else
  for l in "$old_shims"/*; do
    [ -L "$l" ] && [[ $(readlink -m "$l") == "$PWD/smoothie/.local/share/smoothie/shims/"* ]] && rm "$l"
  done
  rmdir "$old_shims" 2>/dev/null
fi
stow -R "${smoothie_stow[@]}" smoothie

# hypr/input.lua once gave every machine a pointer speed of 0.3; it now reads it from
# settings.toml's [input]. A machine set up before that (set_up_before, above) keeps it, written
# once into [input] unless that already has one; a new one starts on libinput's speed. Under the
# lock on ~/.config/smoothie that smoothie-core takes for its writes; a settings.toml that doesn't parse
# is left alone and tried again next run.
input_moved=${XDG_STATE_HOME:-$HOME/.local/state}/smoothie/input-moved
if [ ! -e "$input_moved" ]; then
  if [ $set_up_before = 0 ] || python3 -I - ~/.config/smoothie <<'EOF'; then
import fcntl, os, re, sys, tomllib
folder = sys.argv[1]
lock = os.open(folder, os.O_RDONLY | os.O_DIRECTORY)
fcntl.flock(lock, fcntl.LOCK_EX)
path = os.path.join(folder, "settings.toml")
try:
    with open(path, encoding="utf-8") as file:
        text = file.read()
    settings = tomllib.loads(text)
except FileNotFoundError:
    text, settings = "", {}
except (OSError, ValueError):
    sys.exit(1)
table = settings.get("input")
if table is None:
    text += ("" if text.endswith("\n") or not text else "\n") + "\n[input]\nsensitivity = 0.3\n"
elif isinstance(table, dict) and "sensitivity" not in table:
    header = re.search(r"(?m)^[ \t]*\[[ \t]*input[ \t]*\][ \t]*(#.*)?$\n?", text)
    if not header:
        sys.exit(0)  # an inline or dotted table: leave it as written
    text = text[: header.end()] + ("" if header.group().endswith("\n") else "\n") + "sensitivity = 0.3\n" + text[header.end() :]
else:
    sys.exit(0)
# as smoothie-core writes it: a whole new file renamed over the old, so a reader never sees half
temporary = os.path.join(folder, f".settings.toml.{os.getpid()}.tmp")
try:
    with open(temporary, "w", encoding="utf-8") as file:
        file.write(text)
        file.flush()
        os.fsync(file.fileno())
    os.rename(temporary, path)
except OSError:
    try:
        os.remove(temporary)
    except OSError:
        pass
    sys.exit(1)
EOF
    mkdir -p "${input_moved%/*}" && touch "$input_moved"
  fi
fi

# hypridle's steps: one smoothie-first-login made before smoothie-core was built is a stand-in line, which
# becomes the default steps from smoothie-core itself once the build below is done (a file with no
# steps never locks)
idle_steps=~/.config/hypr/idle-steps.conf
idle_stand_in='# Per machine, not in git. setup.sh writes the default steps here once smoothie-core is built.'
default_idle_steps() { # true when it wrote them
  [ "$(cat "$idle_steps" 2>/dev/null)" = "$idle_stand_in" ] &&
    [ -x "$SMOOTHIE_PREFIX/bin/smoothie-core" ] &&
    "$SMOOTHIE_PREFIX/bin/smoothie-core" --print-idle-steps >"$tmp/idle-steps" &&
    mv -f "$tmp/idle-steps" "$idle_steps"
}

# Links stow made to files since deleted or renamed upstream (a unit now a NAME.in template,
# uwsm's env): stow -R only looks at the files a package still has. Only links into the package.
for pkg in zsh foot smoothie btop uwsm vscode electron; do
  while IFS= read -r -d '' dir; do
    target=$HOME${dir#"$pkg"}
    [ -d "$target" ] || continue
    while IFS= read -r -d '' l; do
      [[ $(readlink -m "$l") == "$PWD/$pkg/"* ]] && rm "$l"
    done < <(find "$target" -maxdepth 1 -xtype l -print0)
  done < <(find "$pkg" -type d -print0)
done
rmdir ~/.config/uwsm 2>/dev/null
# An enable link is absolute, into this checkout when the unit file was stow's, into
# ~/.config/systemd/user when dev-install rendered it from a template: dangling once that file
# went. A unit now rendered from a template is enabled again below on that file; a unit deleted
# upstream is stopped. Either way the link goes.
reenable=()
while IFS= read -r -d '' l; do
  unit=${l##*/}
  case $unit in
    *@*.*) unit_file=${unit%%@*}@.${unit##*.} ;;
    *) unit_file=$unit ;;
  esac
  if [ -e ~/.config/systemd/user/"$unit_file" ]; then
    [[ ${l%/*} == *.wants || ${l%/*} == *.requires ]] && reenable+=("$unit")
  else
    systemctl --user stop "$unit" 2>/dev/null
  fi
  rm "$l"
done < <(find ~/.config/systemd/user -xtype l \( -lname "$PWD/*" -o -lname "$HOME/.config/systemd/user/*" \) -print0)
# smoothie-portal (gone: smoothie-core's portal module serves its name now) was started by D-Bus, not
# enabled, so the loop above doesn't see it: stop one still holding the name
systemctl --user -q is-active smoothie-portal.service && systemctl --user stop smoothie-portal.service
systemctl --user daemon-reload
[ ${#reenable[@]} -gt 0 ] && systemctl --user enable "${reenable[@]}"
# Makes an account's own files where missing, at each login before the session (setup.sh ran it above)
systemctl --user enable smoothie-first-login.service
# Settings and the theme for the apps installed here that aren't part of Smoothie, now, at each login
# and when one is installed or removed
systemctl --user enable --now smoothie-app-defaults.service smoothie-app-defaults.path
# The shell is smoothie-core.service + smoothie-ui.service (src/smoothie-shell). They are enabled here
# and started at the end of the run, once the build has installed them. reset-failed: after a
# fix, start them again even if they gave up earlier.
systemctl --user reset-failed smoothie-core.service smoothie-ui.service 2>/dev/null
systemctl --user enable smoothie-core.service smoothie-ui.service
systemctl --user enable --now smoothie-cleanup.timer
systemctl --user enable --now smoothie-store-check.timer
systemctl --user enable --now xdg-user-dirs.service
systemctl --user enable --now gnome-keyring-daemon.socket
# A Hyprland update without setup.sh (smoothie-hyprland.hook): plugins rebuilt before the next login
systemctl --user enable --now smoothie-hypr-plugins.path
# A libqalculate or jkqtplotter update without setup.sh (smoothie-calculator.hook): the Calculator's
# engine plugin rebuilt for the new libraries
systemctl --user enable --now smoothie-calculator-rebuild.path
systemctl --user enable --now smoothie-kbd-backlight-hotkey.service smoothie-fn-keys.service
# The session's helpers are user units (they used to be lines in hypr/autostart.lua): started
# with graphical-session.target, in their feature's slice, restarted if they crash. A copy an
# older login started outside its unit would hold the lock, socket or screen colour against
# the unit: stop it first.
# try_restart UNIT...: systemctl try-restart, leaving out a unit whose program isn't there yet (a
# build that hasn't installed it, or failed): restarted, it would only fail
try_restart() {
  local unit program units=()
  for unit; do
    program=$(systemctl --user show -P ExecStart "$unit" 2>/dev/null | sed -n 's/^{ path=\([^ ;]*\).*/\1/p' | head -n1)
    [ -z "$program" ] || [ -x "$program" ] || continue
    units+=("$unit")
  done
  [ ${#units[@]} -eq 0 ] || systemctl --user try-restart "${units[@]}"
}
unit_takes_over() { # unit_takes_over UNIT PROCESS-NAME [ARGUMENT]: stop a copy an older login started outside the unit
  systemctl --user -q is-active "$1" && return
  local pid
  for pid in $(pgrep -x -u "$USER" "$2"); do
    if [[ "$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null)" == *"${3:-}"* ]]; then
      kill "$pid"
    fi
  done
}
unit_takes_over hypridle.service hypridle
unit_takes_over smoothie-caret.service smoothie-caret
feature_off nightlight || unit_takes_over smoothie-nightlight.service smoothie-nightlight '--daemon'
feature_off clipboard || unit_takes_over smoothie-clipboard.service wl-paste 'cliphist store'
# hypridle's unit is the package's (/usr/lib/systemd/user); the rest are in this repo
systemctl --user enable --now hypridle.service smoothie-caret.service
feature_off nightlight || systemctl --user enable --now smoothie-nightlight.service
feature_off clipboard || systemctl --user enable --now smoothie-clipboard.service
# hypridle reads its config at start
changed hypridle hypr/.config/hypr/hypridle.conf ~/.config/systemd/user/hypridle.service.d && try_restart hypridle.service
# xdg-desktop-portal-hyprland reads its config (the share picker it runs) at start
changed xdph src/smoothie-shell/core/sharepick/xdph.conf.in ~/.config/systemd/user/xdg-desktop-portal-hyprland.service.d &&
  try_restart xdg-desktop-portal-hyprland.service
# smoothie-dictate.service waits for its install (src/smoothie-dictate/install.sh, a unit so that
# switching dictation off stops it and each login resumes it): its venv and ~5 GB of models
# the first time (minutes), then one GPU compile; a second when nothing changed. Its progress
# shows in the Dictation window, and it starts smoothie-dictate.service once ready. --no-block:
# the run doesn't wait for a download; on one still running, the start changes nothing.
feature_off dictation || systemctl --user enable --now smoothie-dictate.service
feature_off dictation || systemctl --user enable --now --no-block smoothie-dictate-install.service
# it reads its key table at start
if changed smoothie-fn-keys smoothie/.local/share/smoothie/bin/smoothie-fn-keys; then
  try_restart smoothie-fn-keys.service
fi
# the Sound panel's effects run beside PipeWire, one chain for the output and one for the
# microphone; smoothie-core writes them, and without one its service doesn't start
feature_off sounds || systemctl --user enable --now smoothie-sound-chain@output.service \
    smoothie-sound-chain@output-a.service smoothie-sound-chain@output-b.service smoothie-sound-chain@input.service \
    smoothie-sound-chain@input-a.service smoothie-sound-chain@input-b.service smoothie-sound-chain@input-hear.service
# the one microphone ("Microphone"): a loopback in its own PipeWire process that smoothie-link aims at
# the laptop's mic or a linked device's (src/smoothie-link/audio/CONTEXT.md). A restart cuts a
# recording app's stream, so only when its file changed.
feature_off microphone || systemctl --user enable --now smoothie-microphone.service
changed smoothie-microphone smoothie/.config/pipewire/smoothie-microphone.conf &&
  ! feature_off microphone && try_restart smoothie-microphone.service
# the camera (src/smoothie-camera) replaces the Galaxy Book fixes project's camera-relay, whose
# unit outlived its program: started, it fails over and over
if [ -e ~/.config/systemd/user/camera-relay.service ]; then
  systemctl --user disable --now camera-relay.service 2>/dev/null
  rm -f ~/.config/systemd/user/camera-relay.service
  systemctl --user daemon-reload
fi
# WirePlumber reads its rules at start: which cameras apps are offered (50-smoothie-camera.conf)
changed wireplumber-conf ~/.config/wireplumber && systemctl --user restart wireplumber.service
# the dictation daemon holds its code from when it started
changed smoothie-dictate src/smoothie-dictate/smoothie_dictate && ! feature_off dictation &&
  try_restart smoothie-dictate.service
# Every feature's service lives in its own slice (app-smoothie\x2dFEATURE.slice beside its unit
# file). A running service moves into a new slice only when it restarts: do that once, when its
# unit file or its slice file changed (the daemon-reload above has read them).
units=~/.config/systemd/user
moved_to_slice() { # moved_to_slice FEATURE UNIT_FILE UNIT...
  local feature=$1 file=$2
  shift 2
  changed "slice-$feature-$file" "$units/$file" "$units/app-smoothie\\x2d$feature.slice" &&
    ! feature_off "$feature" && try_restart "$@"
}
moved_to_slice dictation smoothie-dictate.service smoothie-dictate.service
moved_to_slice devices smoothie-link.service smoothie-link.service
moved_to_slice microphone smoothie-microphone.service smoothie-microphone.service
moved_to_slice sounds smoothie-sound-chain@.service 'smoothie-sound-chain@*.service'
moved_to_slice laptop smoothie-fn-keys.service smoothie-fn-keys.service
moved_to_slice laptop smoothie-kbd-backlight-hotkey.service smoothie-kbd-backlight-hotkey.service
moved_to_slice laptop smoothie-caret.service smoothie-caret.service
moved_to_slice nightlight smoothie-nightlight.service smoothie-nightlight.service
moved_to_slice clipboard smoothie-clipboard.service smoothie-clipboard.service
# smoothie-core's portal module makes running GTK 4 apps take up new theme colours:
# xdg-desktop-portal asks it for settings (smoothie/.config/xdg-desktop-portal), but reads which
# backends to ask only when it starts. (A screen share running right then stops.)
if changed xdg-portal-config ~/.config/xdg-desktop-portal ~/.local/share/xdg-desktop-portal "$SMOOTHIE_PREFIX/share/xdg-desktop-portal"; then
  systemctl --user try-restart xdg-desktop-portal.service
fi
# "Show in folder" from other apps reaches the explorer through org.freedesktop.FileManager1:
# smoothie-first-login (run above) links its activation file while settings.toml leaves [files]
# file_manager on, and takes it away when off. The bus rereads activation files when told to.
if changed file-manager1-activation "$fm1"; then
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.ReloadConfig >/dev/null || rm -f "$stamps/file-manager1-activation"
fi
# gnome-keyring's password prompts are smoothie-core's (module keyring): its activation files
# (linked from share/smoothie/dbus) shadow gcr-prompter's once the bus rereads them
services=${XDG_DATA_HOME:-$HOME/.local/share}/dbus-1/services
if changed keyring-prompter-activation "$services"/org.gnome.keyring.*.service; then
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.ReloadConfig >/dev/null || rm -f "$stamps/keyring-prompter-activation"
fi
# The Calculator starts on the session bus (its activation file rendered into home): the bus
# reads a new or changed activation file only when told to
if changed calculator-activation "$services"/com.smoothielinux.calculator.service; then
  gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.ReloadConfig >/dev/null || rm -f "$stamps/calculator-activation"
fi
# defaults and launcher history kept under the apps' old names (smoothie-files.desktop, the
# dev.raokz ids) move to the new ones; Smoothie's own defaults (Files for folders, mpv, Neovim) are
# share/applications/hyprland-mimeapps.list (tools/mimeapps, laid out by tools/install), never
# written into the user's list
config=${XDG_CONFIG_HOME:-$HOME/.config}
for kept in "$config/mimeapps.list" "$config/hyprland-mimeapps.list" \
  "${XDG_DATA_HOME:-$HOME/.local/share}/applications/mimeapps.list" \
  "${XDG_STATE_HOME:-$HOME/.local/state}/smoothie/launcher.json"; do
  ! grep -qE 'smoothie-files\.desktop|dev\.raokz\.' "$kept" 2>/dev/null ||
    sed -i -E 's/\bsmoothie-files\.desktop/com.smoothielinux.files.desktop/g; s/\bdev\.raokz\./com.smoothielinux./g' "$kept"
done
rm -f "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps/dev.raokz.settings.svg"
# smoothie-shell's launcher replaced anyrun's daemon: stop one an older login started
systemctl --user -q is-active smoothie-core.service && pkill -x anyrun
# enable --now leaves a running service on its old code: restart the ones whose scripts
# change (they show pop-ups through smoothie-osd)
changed smoothie-kbd-backlight-hotkey smoothie/.local/share/smoothie/bin/smoothie-kbd-backlight-hotkey &&
  ! feature_off laptop && try_restart smoothie-kbd-backlight-hotkey.service

# GTK apps' event sounds come from the sound theme smoothie-core applies in
# ~/.local/share/sounds/smoothie (it inherits Smoothie · Belén, so a missing folder still sounds).
# GTK on Wayland reads these through the settings portal; settings.ini says the same.
[ "$(gsettings get org.gnome.desktop.sound theme-name)" = "'smoothie'" ] ||
  gsettings set org.gnome.desktop.sound theme-name smoothie
[ "$(gsettings get org.gnome.desktop.sound event-sounds)" = true ] ||
  gsettings set org.gnome.desktop.sound event-sounds true

# No window buttons in GTK apps: windows tile, and SUPER+W closes them. (libadwaita
# reads this setting; gtk/.config/gtk-*/settings.ini says the same for the rest.)
[ "$(gsettings get org.gnome.desktop.wm.preferences button-layout)" = "'appmenu:'" ] ||
  gsettings set org.gnome.desktop.wm.preferences button-layout 'appmenu:'

# blueberry was replaced by the Bluetooth panel (smoothie-bluetooth, in smoothie-shell) and is a
# packages.txt "gone:" package: stop one an old blueberry window left running
pkill -x blueberry-tray

# iwgtk was replaced by the Wi-Fi panel (smoothie-wifi, in smoothie-shell) and is a packages.txt
# "gone:" package: stop its tray indicator still running since login
pkill -x iwgtk

# swaync was replaced by smoothie-shell's notifications (it owns the bus name once swaync is
# gone): stop it, and drop the links its stow package left behind
pkill -x swaync
find ~/.config/swaync -xtype l -delete 2>/dev/null
rmdir ~/.config/swaync 2>/dev/null

# matugen was replaced by smoothie-theme: drop the links its stow package left behind
find ~/.config/matugen -xtype l -delete 2>/dev/null
rmdir ~/.config/matugen 2>/dev/null

# the emoji picker moved into smoothie-shell: stop the daemon it used to be
pkill -f 'bin/smoothie-emoji-daemon( |$)'

# swayosd was replaced by smoothie-osd (the OSD panel in smoothie-shell): stop it, and drop
# the links its stow package left behind
pkill -x swayosd-server
find ~/.config/swayosd -xtype l -delete 2>/dev/null
rmdir ~/.config/swayosd 2>/dev/null
# smoothie-osd was its own daemon until it moved into smoothie-shell: stop the one from login
pkill -f 'smoothie-osd --daemon'

# polkit-kde was replaced by smoothie-shell's polkit agent. A session has one agent, so
# smoothie-shell's waits (retrying every 30 s) while polkit-kde holds it; polkit-kde's own
# autostart is KDE-only, so only one autostart.lua started at an older login can still
# be running: stop it, and smoothie-shell's takes over
pkill -f '^/usr/lib/polkit-kde-authentication-agent-1'

# uwsm loads its env file at login (share/uwsm/env-hyprland.d/50-smoothie, found through
# XDG_DATA_DIRS, which environment.d/50-smoothie.conf points at the prefix); hand its exports to the
# running session now, so services (smoothie-shell) and the apps they start get them without logging
# out. smoothie-shell is restarted further down when this changes.
eval "vars=($(uwsm_env))"
systemctl --user set-environment "${vars[@]}"

# waybar was replaced by smoothie-shell's bar (panels/bar), and then stood in for it while
# smoothie-shell couldn't run (smoothie-bar-fallback.service, gone too): stop one still running,
# and drop the links its stow package left behind
pkill -x waybar
find ~/.config/waybar -xtype l -delete 2>/dev/null
rmdir ~/.config/waybar 2>/dev/null

# Zen: background tabs unload when memory runs low (share/smoothie/data/zen-user.js),
# linked into every profile; read when Zen starts. A user.js of your own is left alone.
for prefs in ~/.zen/*/prefs.js ~/.config/zen/*/prefs.js; do
  [ -e "$prefs" ] || continue
  js=${prefs%/prefs.js}/user.js
  if [ -e "$js" ] && [ ! -L "$js" ]; then
    echo "setup.sh: ${js/#$HOME/~} is your own, so Zen's memory settings aren't linked in" >&2
    continue
  fi
  ln -sfn "$SMOOTHIE_PREFIX/share/smoothie/data/zen-user.js" "$js"
done

# ── The builds, then the reload ──
if [ ${#build_pids[@]} -gt 0 ]; then
  step "Finishing the builds"
  for i in "${!build_pids[@]}"; do
    wait "${build_pids[i]}" && continue
    cat "${build_logs[i]}" >&2
    problem "${build_msgs[i]}" "$(tail -n 3 "${build_logs[i]}")"
  done
fi
# The camera's programs are built after the system half, which installs what they need: a new
# build goes into /usr/lib/smoothie-camera in this run, not the next one (asking for the password
# again), when the first went through. The AUR packages are installed by then, and their files gone.
[ $system_done = 0 ] && changed camera-built src/smoothie-camera/build/smoothie-camerad \
  src/smoothie-camera/build/smoothie-camera-stream src/smoothie-camera/build/face-finder.onnx &&
  system_changes "Restarting what changed"
# The first build installed smoothie-core: the stand-in steps file becomes the default steps
default_idle_steps && try_restart hypridle.service
# A rebuilt smoothie-caret or smoothie-nightlight replaces the file the running one was started from:
# restart its unit on the new one.
changed smoothie-caret "$SMOOTHIE_PREFIX/bin/smoothie-caret" && try_restart smoothie-caret.service
changed smoothie-nightlight "$SMOOTHIE_PREFIX/bin/smoothie-nightlight" && ! feature_off nightlight &&
  try_restart smoothie-nightlight.service
# One started on a unit that names the prefix before its build there was done (the move to the
# prefix restarts every feature's unit above) failed: start it now that its program is there
systemctl --user reset-failed smoothie-caret.service smoothie-nightlight.service 2>/dev/null
systemctl --user start smoothie-caret.service
feature_off nightlight || systemctl --user start smoothie-nightlight.service

# Right after an update the session still runs the old Hyprland (the notification above
# says to log out): don't hand it a config written for the new one.
# A rebuild keeps the version number, so ask whether the running binary is still the installed
# file: plugins built for the new one refuse to load into the old one.
# This session's Hyprland, not another one running beside it (a plugin test rig)
hypr_pid=$(head -1 "${XDG_RUNTIME_DIR:-/run/user/$UID}/hypr/${HYPRLAND_INSTANCE_SIGNATURE:-none}/hyprland.lock" 2>/dev/null)
hypr_current=0
[ -n "$hypr_pid" ] && [ "$(readlink "/proc/$hypr_pid/exe")" = /usr/bin/Hyprland ] && hypr_current=1

# ── A machine set up before the dev prefix ──
# Its hyprland.lua requires Smoothie's settings through ~/.local/share/smoothie/config/hypr (a link into
# this checkout), and its programs are the copies setup.sh installed into home, ~/.local/bin first
# on PATH. A Hyprland started before the prefix (environment.d names it from the next login) gets
# SMOOTHIE_PREFIX and the prefix's folders now, so its keys and what they start find the prefix. Only
# its environment: also while an older Hyprland than the installed one runs.
if [ -n "$hypr_pid" ] && ! tr '\0' '\n' <"/proc/$hypr_pid/environ" | grep -qx "SMOOTHIE_PREFIX=$SMOOTHIE_PREFIX"; then
  hypr_env=$(tr '\0' '\n' <"/proc/$hypr_pid/environ")
  hypr_path=$(sed -n 's/^PATH=//p' <<<"$hypr_env")
  hypr_data=$(sed -n 's/^XDG_DATA_DIRS=//p' <<<"$hypr_env")
  hyprctl eval "hl.env([[SMOOTHIE_PREFIX]], [[$SMOOTHIE_PREFIX]])" >/dev/null
  hyprctl eval "hl.env([[PATH]], [[$(in_front "${hypr_path:-/usr/local/bin:/usr/bin}" "$prefix_path")]])" >/dev/null
  hyprctl eval "hl.env([[XDG_DATA_DIRS]], [[$(in_front "${hypr_data:-/usr/local/share:/usr/share}" "$SMOOTHIE_PREFIX/share")]])" >/dev/null
fi
# hyprland.lua's old require line becomes the prefix's at the next login (smoothie-first-login, before
# Hyprland starts): rewritten now, the running Hyprland would reload and load every plugin again
# from the new path. Until then it keeps loading the old layout's plugins and helpers.
hyprland_entry=~/.config/hypr/hyprland.lua
# The old copies stay while a Hyprland started before the prefix runs: its keys, and what they
# start, may still name them
session_on_prefix() {
  local pid
  for pid in $(pgrep -x -u "$USER" Hyprland); do
    tr '\0' '\n' <"/proc/$pid/environ" 2>/dev/null | grep -qx "SMOOTHIE_PREFIX=$SMOOTHIE_PREFIX" || return 1
  done
  return 0
}
# retire OLD NEW: Smoothie's own old copy OLD goes once NEW, what replaces it in the prefix, is there
retire() {
  [ -e "$2" ] && [ -f "$1" ] && rm -f "$1"
  return 0
}
if session_on_prefix; then
  for name in smoothie-core smoothie-core-ctl smoothie-recolour smoothie-depth smoothie-cleanup smoothie-pinentry smoothie-store smoothie-ui \
    smoothie-shell-send smoothie-nightlight smoothie-caret smoothie-inbox; do
    retire ~/.local/bin/$name "$SMOOTHIE_PREFIX/bin/$name"
  done
  retire ~/.local/bin/smoothie-link "$SMOOTHIE_PREFIX/lib/smoothie/libexec/smoothie-link"
  retire ~/.local/share/smoothie/libexec/smoothie-mount "$SMOOTHIE_PREFIX/lib/smoothie/libexec/smoothie-mount"
  for name in smoothie-link.apk smoothie-link.apk.version; do
    retire ~/.local/share/smoothie/link/$name "$SMOOTHIE_PREFIX/share/smoothie/link/$name"
  done
  rmdir ~/.local/share/smoothie/link 2>/dev/null
  if [ -e "$SMOOTHIE_PREFIX/lib/smoothie/qml/Smoothie/Calculator" ] && [ -d ~/.local/lib/smoothie/qml/Smoothie/Calculator ]; then
    rm -rf ~/.local/lib/smoothie/qml/Smoothie/Calculator
    rmdir ~/.local/lib/smoothie/qml/Smoothie ~/.local/lib/smoothie/qml ~/.local/lib/smoothie 2>/dev/null
  fi
fi
# GLib starts every app through the GIO_LAUNCH_DESKTOP a session started with, and fails each
# launch when it is gone: the old one stays a link to the prefix's until no session names it
old_gio=~/.local/share/smoothie/libexec/smoothie-gio-launch
if [ -e "$SMOOTHIE_PREFIX/lib/smoothie/libexec/smoothie-gio-launch" ] && [ -e "$old_gio" ]; then
  if systemctl --user show-environment | grep -qxF "GIO_LAUNCH_DESKTOP=$old_gio"; then
    [ -L "$old_gio" ] || ln -sfT "$SMOOTHIE_PREFIX/lib/smoothie/libexec/smoothie-gio-launch" "$old_gio"
  else
    rm -f "$old_gio"
  fi
fi
# The old plugins and the settings link, once hyprland.lua no longer loads through them and no
# Hyprland that did still runs
if ! grep -qF '/.local/share/smoothie/config/hypr/' "$hyprland_entry" 2>/dev/null && session_on_prefix; then
  for so in ~/.local/share/smoothie/plugins/*.so; do
    retire "$so" "$SMOOTHIE_PREFIX/lib/smoothie/plugins/${so##*/}"
  done
  retire ~/.local/share/smoothie/plugins/.hyprland-version.h "$SMOOTHIE_PREFIX/lib/smoothie/plugins/.hyprland-version.h"
  rmdir ~/.local/share/smoothie/plugins 2>/dev/null
  old_hypr=~/.local/share/smoothie/config/hypr
  [ -L "$old_hypr" ] && [[ $(readlink -m "$old_hypr") == */hypr/.config/hypr ]] && rm "$old_hypr"
  rmdir ~/.local/share/smoothie/config 2>/dev/null
fi

# What Hyprland reads from Smoothie (monitors.lua and user.lua are the machine's and the user's, and
# Hyprland reloads them by itself when they change)
hyprland_files=("$SMOOTHIE_PREFIX"/lib/smoothie/plugins/*.so hypr/.config/hypr/*.lua hypr/.config/hypr/bindings)
browser_files=("$theme/browser.css" "$theme/zen.css" "$theme/firefox-theme/manifest.json" "$theme/browser-sites.css")
shell_files=("$SMOOTHIE_PREFIX/bin/smoothie-core" "$SMOOTHIE_PREFIX/bin/smoothie-ui" uwsm/.config/uwsm/env.in smoothie/.local/share/icons
  "$units/smoothie-core.service" "$units/smoothie-ui.service" "$units/smoothie-core.service.d" "$units/smoothie-ui.service.d")
if [ $hypr_current = 1 ]; then
  # Only when its config or a plugin changed: a reload re-applies the monitors, and the
  # screens can blink. New theme colours alone just run looknfeel.lua again (as smoothie-theme does).
  if changed hyprland "${hyprland_files[@]}"; then
    step "Reloading Hyprland"
    # A reload neither swaps a rebuilt plugin nor loads one it already listed: swap them here, before it
    for so in "$SMOOTHIE_PREFIX"/lib/smoothie/plugins/*.so; do
      if grep -qF "$(readlink -f "$so") (deleted)" "/proc/$hypr_pid/maps" 2>/dev/null; then
        hyprctl plugin unload "$so" >/dev/null
        hyprctl plugin load "$so" >/dev/null
      fi
    done
    hyprctl reload >/dev/null
    changed hyprland-colors "$theme/hypr.lua" # (the reload applied them: note it)
  elif changed hyprland-colors "$theme/hypr.lua"; then
    hyprctl eval 'smoothie_run_again([[looknfeel.lua]])' >/dev/null
  fi
  # hyprsunset was the night light before smoothie-nightlight, and the first one to hold the
  # screen's colour keeps it
  pkill -x hyprsunset
elif ! systemctl --user -q is-active graphical-session.target; then
  # No session at all (the first run, from a terminal): nothing to reload or restart, and
  # what is installed counts as applied, so the first SUPER+SHIFT+R in the session leaves it be
  changed hyprland "${hyprland_files[@]}"
  changed hyprland-colors "$theme/hypr.lua"
  changed browser-colors "${browser_files[@]}"
  changed smoothie-shell "${shell_files[@]}"
fi
# Nothing here asks Hyprland, so it also runs when pacman has replaced the running Hyprland's file
if [ $hypr_current = 1 ] || systemctl --user -q is-active graphical-session.target; then
  # Running Firefox-family browsers load their look again when asked (smoothie/.local/share/smoothie/browser)
  if changed browser-colors "${browser_files[@]}"; then
    ./smoothie/.local/share/smoothie/bin/smoothie-theme restyle-browsers
  fi
  # The shell holds its code, and the icons it has drawn, from when it started: when the build above
  # installed new binaries (or an icon, the session's environment, its units or their drop-ins changed: a new Slice= only
  # moves a running service on restart), restart it on them (a panel open right now just
  # closes).
  if changed smoothie-shell "${shell_files[@]}"; then
    try_restart smoothie-core.service smoothie-ui.service
  fi
fi

# The shell, once its build is done: the first run on a machine starts it here
systemctl --user start smoothie-core.service smoothie-ui.service

# Settings > About shows the commit this run deployed, +changes when the tree had uncommitted
# ones, and when (git's HEAD and its commit date only without it)
deployed=${XDG_STATE_HOME:-$HOME/.local/state}/smoothie/deployed
if commit=$(git rev-parse --short HEAD 2>/dev/null) && mkdir -p "${deployed%/*}"; then
  git diff --quiet HEAD -- 2>/dev/null || commit=$commit+changes
  printf '%s %s\n' "$commit" "$(date +%s)" >"$deployed.tmp" && mv -f "$deployed.tmp" "$deployed"
fi

# ── Done ──
took=$((SECONDS - started))s
if [ -t 0 ]; then
  echo "setup.sh: done in $took$([ $trouble = 1 ] && echo ", with problems (above)")"
elif [ -x "$send" ]; then
  # a restarted smoothie-shell takes a moment to listen again (a new host shows the ending too)
  for _ in $(seq 30); do "$send" ping 2>/dev/null && break; sleep 0.1; done
  if [ $trouble = 1 ]; then sheet problems; else sheet done; fi
fi
exit $trouble
