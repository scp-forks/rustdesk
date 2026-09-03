#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
RAYCAST_DIRECTORY="${RUSTDESK_LAN_RAYCAST_DIR:-$HOME/raycast-scripts}"

mkdir -p "$RAYCAST_DIRECTORY"
install -m 0755 "$ROOT/lan-gateway/raycast/start-rustdesk-lan.sh" \
  "$RAYCAST_DIRECTORY/start-rustdesk-lan.sh"
install -m 0755 "$ROOT/lan-gateway/raycast/stop-rustdesk-lan.sh" \
  "$RAYCAST_DIRECTORY/stop-rustdesk-lan.sh"
install -m 0755 "$ROOT/lan-gateway/raycast/status-rustdesk-lan.sh" \
  "$RAYCAST_DIRECTORY/status-rustdesk-lan.sh"

echo "Installed Raycast commands in $RAYCAST_DIRECTORY"
