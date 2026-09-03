#!/usr/bin/env bash
set -euo pipefail

APP_DIR="$HOME/Applications/RustDesk LAN.app"
RAYCAST_DIRECTORY="${RUSTDESK_LAN_RAYCAST_DIR:-$HOME/raycast-scripts}"

for command_name in start stop status; do
  command_path="$RAYCAST_DIRECTORY/${command_name}-rustdesk-lan.sh"
  if [[ -e "$command_path" ]]; then
    rm -f "$command_path"
  fi
done

lsregister_path="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
"$lsregister_path" -f "$APP_DIR"
touch "$APP_DIR"

echo "Registered the RustDesk LAN application and removed redundant Raycast commands."
