# Branches, versions and releases

## Branches

| Branch | What it is |
|---|---|
| `dev` | Daily work. Commits and pull requests go here. Nothing on it reaches users. |
| `main` | What users get: packages, the ISO and the website are made from it. |

`main` only ever moves forward to a commit of `dev`, when the maintainer decides to ship:

```sh
git push origin dev:main      # refused unless main can move straight forward to dev
git fetch origin main:main    # brings the local main along
```

Neither command changes the files of the checkout, so it stays on `dev`. Moving `main`
also deploys the website when `www/packages/` changed (`.github/workflows/website.yml`).

**An urgent fix** that can't wait for the rest of `dev` is made in a worktree of `main`, pushed to
`main`, and then `main` is merged into `dev`. Until that merge, `dev` can't be shipped.

Other branches are short-lived: merged into `dev` or deleted within days.

## Versions

- **The build** is the day it was made: `2026.12.16`, and `2026.12.16.1` for a second one that
  day. Every package built from this repository has that version, and the commit of `main` it
  was built from is tagged `v2026.12.16`. pacman compares this one, so it only goes up.
- **The name**, such as Smoothie 1.0 Beta, is in `root/etc/os-release`. The maintainer changes it by
  hand on `dev` when there is something to announce, and that version gets a GitHub release with
  notes. Builds don't change it.

## From main to users

The recipes and the release tools are in `packaging/` (its README has every command). The packages
are built once per release, signed, and published to the `paquetes` release of this repository, which
is what `[smoothie]` in every machine's pacman reads. The ISO is built from those same packages
(`src/smoothie-iso/CONTEXT.md`).

A release's packages, its ISO and its tag all name one commit. Shipping is one step by hand: move
`main`, then tag that commit and push the tag:

```sh
git tag -a v2026.12.16 -m 2026.12.16 main && git push origin v2026.12.16
```

A release people should hear of at once, such as a security fix, gets one more line in its tag:

```sh
git tag -a v2026.12.20 -m 2026.12.20 -m "Urgent: yes" main && git push origin v2026.12.20
```

Machines then say "An important Smoothie update is ready" at their next check, within 12 hours of it
being published, instead of waiting out the week between two notifications. It is built and tested
like any other. The mark travels as `smoothie-urgent=VERSION` in what `smoothie-system` provides, and
later releases keep the last one, so a machine that missed the urgent release still hears of it.
The line is `Urgent: yes` or `Urgent: no`; anything else stops the build. A release tagged without
it is made urgent by tagging a new one.

A pushed tag is never moved, and a commit on `main` without one is not released. Then, on an Arch
machine at the day in `packaging/arch-day` that holds the signing keys:

1. **Packages, built and signed**: `packaging/build v2026.12.16 2026.12.16`.
2. **The ISO, built and tried** in a virtual machine: `packaging/iso v2026.12.16 2026.12.16`.
3. **Published**: `packaging/publicar paquetes`, then `packaging/publicar iso 2026.12.16`. In that order, since a
   new install updates from `[smoothie]` on its first day.

Moving Arch forward is changing the day in `packaging/arch-day` in a release of its own: the packages
are built against that day and every machine takes its Arch packages from it.
