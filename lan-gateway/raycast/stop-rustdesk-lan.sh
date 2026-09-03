#!/bin/bash

# Required parameters:
# @raycast.schemaVersion 1
# @raycast.title Stop RustDesk LAN
# @raycast.mode compact

# Optional parameters:
# @raycast.icon 🛑
# @raycast.packageName RustDesk LAN
# @raycast.description Stop the private LAN screen gateway.

exec "$HOME/Applications/RustDesk LAN.app/Contents/Resources/stop-macos.sh"
