#!/bin/sh
SB=${SB:?set SB to the demo sandbox folder}
CORE=${CORE:?set CORE to a release smoothie-core binary}
R=${XDG_RUNTIME_DIR:-/tmp}/smoothie-web-core
mkdir -p "$R"
exec env -i HOME=$SB/home USER=demo LOGNAME=demo XDG_RUNTIME_DIR=$R PATH=$SB/bin \
  DBUS_SYSTEM_BUS_ADDRESS=unix:path=$R/nosys DBUS_SESSION_BUS_ADDRESS=unix:path=$R/nosess SMOOTHIE_DOTFILES=$SB/dotfiles \
  LANG=C.UTF-8 TZ=UTC RUST_LOG=info \
  "$CORE" --profile dev --dir $R/smoothie "$@"
