# Shared by build-root, build-image and build-iso (sourced, not run).
#
# One argument convention for the three: what a step is made from is positional (the bundle,
# the release key, the MOK pair), and where the build lives comes from the environment:
#   SMOOTHIE_ISO_WORK   the build's folder (/var/lib/smoothie-iso/work)
#   SMOOTHIE_ISO_OUT    where build-iso writes the ISO (/var/lib/smoothie-iso/out)
#   SMOOTHIE_ISO_CACHE  downloads kept between builds, each checked against its pin at every build
#                   (/var/lib/smoothie-iso/cache)
#   SMOOTHIE_ISO_TEST   1 for build-root: a test build, of any commit and any Smoothie packages. Its ISO
#                   is named smoothie-test-... and is never published
# Inside WORK:
#   src/            the bundle's commit, checked out once by build-root: live/, release.pub,
#                   image-packages, the installer's programs and the seal tool all come from
#                   here, never from the checkout these scripts run from, so one ISO is one commit
#   release         the release this build is (2026.12.16), or "test", written by build-root
#   x86_64/airootfs the build root (mkarchiso's name for it)

work=${SMOOTHIE_ISO_WORK:-/var/lib/smoothie-iso/work}
out=${SMOOTHIE_ISO_OUT:-/var/lib/smoothie-iso/out}
cache=${SMOOTHIE_ISO_CACHE:-/var/lib/smoothie-iso/cache}
src=$work/src
root=$work/x86_64/airootfs
user=smoothie
script=${0##*/}
# Smoothie's package repository as the builder knows it: its URL is the builder's smoothie-mirrorlist
# file, and its packages and database are signed with this key, which smoothie-keyring gives the
# builder's pacman keyring with its trust
smoothie_mirrorlist=/etc/pacman.d/smoothie-mirrorlist
smoothie_key=F2EBE76BC4A2786263E22087E3346CE20DC3A157

# Every date the build writes is the commit's time (mkarchiso, xorriso, mksquashfs and the file
# times in the image read SOURCE_DATE_EPOCH), and every id it would make up comes from the build's
# hash (derived_id): the commit and the root's package versions, so two builds of one commit on
# days [smoothie] or its Arch snapshot served other packages get other ids and another ISO name
if [ -d "$src/.git" ]; then
  commit=$(git -C "$src" rev-parse --verify HEAD)
  SOURCE_DATE_EPOCH=$(git -C "$src" log -1 --format=%ct HEAD)
  export SOURCE_DATE_EPOCH
fi

# build_hash: 64 hex digits from the commit and `pacman -Q` of the root
build_hash() {
  [ -n "${commit:-}" ] || die "no checked-out commit in $src"
  local packages
  packages=$(pacman -Q --root "$root") || die "no package database in $root"
  printf '%s\n%s\n' "$commit" "$packages" | sha256sum | cut -c1-64
}

# tagged_release DIR: the release DIR's commit is tagged as (docs/RELEASES.md): 2026.12.16 for
# the tag v2026.12.16. Fails when it has no such tag, or several
tagged_release() {
  local releases
  releases=$(git -C "$1" tag --points-at HEAD | sed -nE 's/^v([0-9]{4}\.[0-9]{2}\.[0-9]{2}(\.[0-9]+)?)$/\1/p')
  [ -n "$releases" ] && [ "$(wc -l <<<"$releases")" = 1 ] || return 1
  echo "$releases"
}

# other_releases RELEASE: of the "NAME VERSION" lines on stdin, the packages built from the Smoothie
# source whose version is not RELEASE's. The keyring, the mirrorlist and the snapshot have
# versions of their own
other_releases() {
  awk -v release="$1" '$1 ~ /^smoothie(-|$)/ && $1 !~ /^smoothie-(keyring|mirrorlist|snapshot)$/ {
    version = $2; sub(/-[^-]*$/, "", version); if (version != release) print }'
}

# build_record: what this build is made of, as text: the release, the commit, the build's hash,
# the Arch Archive day, and every package of the image with its version
build_record() {
  local hash day packages
  hash=$(build_hash)
  day=$(sed -nE 's|^Server = .*/repos/([0-9]{4}/[0-9]{2}/[0-9]{2})/.*|\1|p' "$root/etc/pacman.d/smoothie-snapshot")
  [ -n "$day" ] || die "the root's smoothie-snapshot names no day"
  packages=$(pacman -Q --root "$root") || die "no package database in $root"
  printf '%s\n' 'smoothie-build 1' "release $(cat "$work/release")" "commit $commit" "build $hash" "arch $day"
  sed 's/^/package /' <<<"$packages"
}

# derived_id WHAT: 64 hex digits, the same for the same build and WHAT
derived_id() {
  local hash
  hash=$(build_hash)
  printf '%s %s' "$hash" "$1" | sha256sum | cut -c1-64
}

# derived_uuid WHAT: a version 4 UUID made from derived_id WHAT
derived_uuid() {
  local id
  id=$(derived_id "$1")
  echo "${id:0:8}-${id:8:4}-4${id:13:3}-8${id:17:3}-${id:20:12}"
}

# no_extract: the root's pacman.conf NoExtract patterns, one a line: what the image and the live
# layer leave out, and what pacman keeps out on every later update
no_extract() {
  local patterns pattern
  patterns=$(in_root --read-only --pipe /usr/bin/pacman-conf NoExtract) || die "pacman-conf failed in the root"
  [ -n "$patterns" ] || die "the root's pacman.conf has no NoExtract: it is not Smoothie's"
  while read -r pattern; do
    [[ $pattern =~ ^[A-Za-z0-9._*+@-][A-Za-z0-9._/*+@-]*$ ]] || die "a NoExtract pattern this build can't apply: $pattern"
  done <<<"$patterns"
  echo "$patterns"
}

# with_retries CMD...: CMD, run again a minute later while it fails, five tries in all. For the
# downloads from the Arch Archive, which stalls now and then: pacman gives a server up after 10
# seconds without data, and a retry keeps what was already fetched
with_retries() {
  local try
  for try in 1 2 3 4; do
    "$@" && return 0
    echo "$script: $1 failed (try $try of 5), again in 60 s" >&2
    sleep 60
  done
  "$@"
}

die() {
  echo "$script: $*" >&2
  exit 1
}

need_root() {
  [ "$EUID" = 0 ] || die "run as root"
}

need_tools() {
  local tool
  for tool in "$@"; do
    command -v "$tool" >/dev/null || die "$tool missing"
  done
}

# need_packages PKG...: each installed on the builder
need_packages() {
  local pkg
  for pkg in "$@"; do
    pacman -Q -- "$pkg" >/dev/null 2>&1 || die "$pkg missing on the builder (pacman -S $pkg)"
  done
}

# need_key FINGERPRINT: a primary key in the builder's pacman keyring, valid there (signed by
# the keyring's own key, as pacman-key --populate does for a keyring's trusted keys)
need_key() {
  local listed validity
  listed=$(gpg --homedir /etc/pacman.d/gnupg --batch --no-auto-check-trustdb --with-colons \
    --list-keys -- "$1" 2>/dev/null) || die "key $1 is not in the builder's pacman keyring (pacman -S smoothie-keyring)"
  validity=$(awk -F: -v want="$1" '$1 == "pub" { valid = $2; primary = 1; next }
    primary && $1 == "fpr" { if ($10 == want) print valid; primary = 0 }' <<<"$listed")
  [ -n "$validity" ] || die "$1 is not a primary key in the builder's pacman keyring"
  [[ $validity == [fu] ]] || die "the builder's pacman keyring doesn't trust $1 (validity '$validity'): pacman-key --populate smoothie"
}

# Commands run in the root run in a container, where an absolute link in it leads there and not
# to the builder (a guard against mistakes: the packages' install scripts already ran as root in
# pacstrap's chroot; a release starts from a fresh builder)
in_root() {
  local unit=()
  # a builder that is a container itself has no systemd to ask for a unit of its own
  [ -d /run/systemd/system ] || unit=(--keep-unit)
  systemd-nspawn "${unit[@]}" --quiet --register=no --timezone=off --resolv-conf=off --link-journal=no -D "$root" "$@"
}

# The bundle's own scripts that run on the builder (the package list) run
# as nobody: whatever they would write outside their output folder, they can't
unprivileged() {
  setpriv --reuid=nobody --regid=nobody --clear-groups -- "$@"
}

# The kernel version the root has, from its one modules folder
kernel_version() {
  local kernels=("$root"/usr/lib/modules/*/vmlinuz)
  [ "${#kernels[@]}" = 1 ] && [ -f "${kernels[0]}" ] || die "the root has no single kernel: ${kernels[*]}"
  local dir=${kernels[0]%/vmlinuz}
  echo "${dir##*/}"
}

# wait_for SECONDS WHAT COMMAND...: runs COMMAND every second until it succeeds; dies after
# SECONDS naming WHAT
wait_for() {
  local seconds=$1 what=$2
  shift 2
  local i
  for ((i = 0; i < seconds; i++)); do
    "$@" && return 0
    sleep 1
  done
  die "$what (gave up after ${seconds}s)"
}

# on_exit COMMAND: run at exit, the last added first, whether the script ends well or not
exit_commands=()
on_exit() {
  exit_commands+=("$1")
}
run_exit_commands() {
  local i
  for ((i = ${#exit_commands[@]} - 1; i >= 0; i--)); do
    eval "${exit_commands[i]}" || true
  done
}
trap run_exit_commands EXIT
