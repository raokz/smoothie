# Extensions: from ours to anyone's

Today every extension is built by Smoothie and shipped from Smoothie's own repo (ADR 0004). The
limits below keep an honest extension in its lane. They don't stop a hostile one. Each item
here has to be done before an extension written by someone else may be installed.

## What is open today

- **Its process.** `smoothie-ext@ID.service` hides core's sockets, and core refuses an extension's
  unit at the front door. But the unit can still:
  - reach the user's D-Bus (and through it `systemd-run`, so any unit it likes);
  - write to its own cgroup;
  - write anywhere in the home folder;
  - reach other daemons' sockets in `%t`.
- **Its socket.** Any process of the user may connect to `%t/smoothie-ext/ID.sock` and speak as
  that extension.
- **Its UI.** Its bar item and panel are QML loaded into `smoothie-ui` itself. "Smoothie.Kit only" is a
  check on its files (`tools/extensioncheck.py`), not a wall: QML can reach anything the shell
  process can.
- **Its package.** Nobody but Smoothie signs or reviews what goes into the repo.

## What closes each one

1. **smoothie-box for the unit.** A D-Bus proxy that lets through only the names its manifest
   asks for, no `org.freedesktop.systemd1`, `ProtectControlGroups=`, `NoNewPrivileges=`, a
   read-only home except the folders it names, and `%t` limited to its own socket.
2. **Peer check on the socket.** Core accepts a connection on an extension's socket only from a
   process in that extension's own unit (from its cgroup, the same way `role_check.rs` works).
3. **Declarative UI.** An outside extension sends what its bar item and panel hold (rows,
   toggles, labels) and smoothie-ui draws them (ADR 0006). None of its code runs in `smoothie-ui`.
4. **Asking before install.** The Store shows what the manifest's `uses`, triggers and folders
   ask for, and the person agrees to that before anything is installed. A new ask in an update
   asks again.
5. **A second repo.** Third-party extensions come from a repo of their own, with its own
   signing key, so Smoothie's key never signs code Smoothie didn't review.

Steps 1, 2, 4 and 5 let an outside extension run in the background. Step 3 is what lets it draw.
