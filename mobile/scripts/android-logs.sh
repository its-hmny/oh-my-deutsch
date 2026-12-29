#!/bin/sh
# The development build's log: logcat for its process only, from the moment it last started.
# Run it with `pnpm android:logs` (so mise puts adb on PATH) while the app is open; extra
# arguments go to logcat, e.g. `pnpm android:logs -v color` or `pnpm android:logs -d` to print
# what's there and stop.
set -eu
app=hmny.dev.oh_my_deutsch.dev
pid=$(adb shell pidof -s "$app" || true)
if [ -z "$pid" ]; then
  echo "$app isn't running: open it first (adb shell monkey -p $app 1)" >&2
  exit 1
fi
exec adb logcat --pid="$pid" "$@"
