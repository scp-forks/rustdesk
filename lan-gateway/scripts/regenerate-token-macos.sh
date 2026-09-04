#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP_BINARY="$HOME/Applications/RustDesk LAN.app/Contents/MacOS/rustdesk-lan"
SUPPORT="$HOME/Library/Application Support/RustDesk LAN"
TOKEN_FILE="$SUPPORT/access-token"
PID_FILE="$SUPPORT/rustdesk-lan.pid"

mkdir -p "$SUPPORT"
temporary_token="$(mktemp "$SUPPORT/access-token.XXXXXX")"
trap '/bin/rm -f "$temporary_token"' EXIT
chmod 0600 "$temporary_token"
/usr/bin/openssl rand -hex 24 > "$temporary_token"

was_running=0
if [[ -f "$PID_FILE" ]]; then
  gateway_pid="$(<"$PID_FILE")"
  if [[ ! "$gateway_pid" =~ ^[0-9]+$ ]]; then
    echo "Invalid PID file; refusing to rotate the token: $PID_FILE" >&2
    exit 1
  fi
  if /bin/kill -0 "$gateway_pid" 2>/dev/null; then
    command_path="$(ps -p "$gateway_pid" -o command=)"
    if [[ "$command_path" != "$APP_BINARY --bind "* ]]; then
      echo "PID $gateway_pid is not the installed RustDesk LAN process; refusing to stop it." >&2
      exit 1
    fi
    was_running=1
    "$SCRIPT_DIR/stop-macos.sh"
  fi
fi

/bin/mv -f "$temporary_token" "$TOKEN_FILE"
trap - EXIT

if [[ "$was_running" == "1" ]]; then
  "$SCRIPT_DIR/start-macos.sh"
fi

echo "RustDesk LAN access token regenerated and stored at $TOKEN_FILE"
