#!/usr/bin/env bash
set -euo pipefail

APP_BINARY="$HOME/Applications/RustDesk LAN.app/Contents/MacOS/rustdesk-lan"
APP_DIR="$HOME/Applications/RustDesk LAN.app"
SUPPORT="$HOME/Library/Application Support/RustDesk LAN"
TOKEN_FILE="$SUPPORT/access-token"
PID_FILE="$SUPPORT/rustdesk-lan.pid"
BIND_ADDRESS="${RUSTDESK_LAN_BIND:-192.168.1.224:6080}"

show_menu_controller() {
  if [[ "${RUSTDESK_LAN_MENU_CONTROLLER:-0}" != "1" ]]; then
    if ! /usr/bin/open -g "$APP_DIR"; then
      echo "RustDesk LAN started, but the menu-bar controller could not be opened." >&2
    fi
  fi
}

if [[ ! -x "$APP_BINARY" || ! -f "$TOKEN_FILE" ]]; then
  echo "RustDesk LAN is not installed. Run lan-gateway/scripts/install-macos.sh first." >&2
  exit 1
fi

case "$BIND_ADDRESS" in
  127.*|10.*|192.168.*|172.1[6-9].*|172.2[0-9].*|172.3[01].*) ;;
  *) echo "Refusing non-private RUSTDESK_LAN_BIND: $BIND_ADDRESS" >&2; exit 1 ;;
esac

if [[ -f "$PID_FILE" ]]; then
  existing_pid="$(<"$PID_FILE")"
  if [[ "$existing_pid" =~ ^[0-9]+$ ]] && /bin/kill -0 "$existing_pid" 2>/dev/null; then
    echo "RustDesk LAN is already running as PID $existing_pid."
    show_menu_controller
    echo "Open http://$BIND_ADDRESS"
    exit 0
  fi
fi

mkdir -p "$SUPPORT"
nohup "$APP_BINARY" --bind "$BIND_ADDRESS" --token-file "$TOKEN_FILE" \
  >> "$SUPPORT/stdout.log" 2>> "$SUPPORT/stderr.log" &
gateway_pid=$!
echo "$gateway_pid" > "$PID_FILE"
sleep 1

if ! /bin/kill -0 "$gateway_pid" 2>/dev/null; then
  echo "RustDesk LAN failed to start. See $SUPPORT/stderr.log" >&2
  exit 1
fi

echo "RustDesk LAN started as PID $gateway_pid."
echo "Access token: $(<"$TOKEN_FILE")"
show_menu_controller
echo "Open http://$BIND_ADDRESS"
