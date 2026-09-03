#!/usr/bin/env bash
set -euo pipefail

APP_BINARY="$HOME/Applications/RustDesk LAN.app/Contents/MacOS/rustdesk-lan"
PID_FILE="$HOME/Library/Application Support/RustDesk LAN/rustdesk-lan.pid"

if [[ ! -f "$PID_FILE" ]]; then
  echo "RustDesk LAN is already stopped."
  exit 0
fi

gateway_pid="$(<"$PID_FILE")"
if [[ ! "$gateway_pid" =~ ^[0-9]+$ ]]; then
  echo "Invalid PID file; refusing to stop any process: $PID_FILE" >&2
  exit 1
fi
if ! /bin/kill -0 "$gateway_pid" 2>/dev/null; then
  rm -f "$PID_FILE"
  echo "RustDesk LAN is already stopped."
  exit 0
fi

command_path="$(ps -p "$gateway_pid" -o command=)"
if [[ "$command_path" != "$APP_BINARY --bind "* ]]; then
  echo "PID $gateway_pid is not the installed RustDesk LAN process; refusing to stop it." >&2
  exit 1
fi

/bin/kill "$gateway_pid"
for _attempt in 1 2 3 4 5; do
  if ! /bin/kill -0 "$gateway_pid" 2>/dev/null; then
    rm -f "$PID_FILE"
    echo "RustDesk LAN stopped."
    exit 0
  fi
  sleep 1
done

echo "RustDesk LAN did not stop within five seconds." >&2
exit 1

