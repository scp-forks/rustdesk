#!/bin/bash

# Required parameters:
# @raycast.schemaVersion 1
# @raycast.title RustDesk LAN Status
# @raycast.mode compact

# Optional parameters:
# @raycast.icon 🔎
# @raycast.packageName RustDesk LAN
# @raycast.description Show whether the private LAN screen gateway is running.

exec "$HOME/Applications/RustDesk LAN.app/Contents/Resources/status-macos.sh"
