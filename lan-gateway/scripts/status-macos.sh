#!/usr/bin/env bash
set -euo pipefail

APP_BINARY="$HOME/Applications/RustDesk LAN.app/Contents/MacOS/rustdesk-lan"
PID_FILE="$HOME/Library/Application Support/RustDesk LAN/rustdesk-lan.pid"
BIND_ADDRESS="${RUSTDESK_LAN_BIND:-192.168.1.224:6080}"

if [[ ! -f "$PID_FILE" ]]; then
  echo "RustDesk LAN is stopped."
  exit 0
fi

gateway_pid="$(<"$PID_FILE")"
if [[ ! "$gateway_pid" =~ ^[0-9]+$ ]] || ! /bin/kill -0 "$gateway_pid" 2>/dev/null; then
  echo "RustDesk LAN is stopped (stale PID file)."
  exit 0
fi

command_path="$(ps -p "$gateway_pid" -o command=)"
if [[ "$command_path" != "$APP_BINARY --bind "* ]]; then
  echo "RustDesk LAN is stopped (PID belongs to another process)."
  exit 1
fi

echo "RustDesk LAN is running at http://$BIND_ADDRESS (PID $gateway_pid)."
