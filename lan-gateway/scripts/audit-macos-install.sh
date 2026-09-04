#!/usr/bin/env bash
set -euo pipefail

APP_DIR="$HOME/Applications/RustDesk LAN.app"
OBSOLETE_HELPER="$APP_DIR/Contents/MacOS/rustdesk-lan-menu"
LEGACY_PLIST="$HOME/Library/LaunchAgents/com.scpforks.rustdesk.lan.plist"
LEGACY_LABEL="com.scpforks.rustdesk.lan"
RAYCAST_DIRECTORY="${RUSTDESK_LAN_RAYCAST_DIR:-$HOME/raycast-scripts}"

/usr/bin/codesign --verify --strict --verbose=2 "$APP_DIR"
designated_requirement="$(/usr/bin/codesign --display --requirements - "$APP_DIR" 2>&1)"
if [[ "$designated_requirement" == *"cdhash"* ]]; then
  echo "FAIL: app still has an ad-hoc, build-specific designated requirement." >&2
  exit 1
fi
if [[ "$designated_requirement" != *'identifier "com.scpforks.rustdesk.lan"'* ]]; then
  echo "FAIL: app has an unexpected code-signing identifier." >&2
  exit 1
fi
if [[ -e "$OBSOLETE_HELPER" ]]; then
  echo "FAIL: obsolete split menu helper still exists: $OBSOLETE_HELPER" >&2
  exit 1
fi
if [[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$APP_DIR/Contents/Info.plist")" != "rustdesk-lan" ]]; then
  echo "FAIL: app is not configured to use the single RustDesk LAN executable." >&2
  exit 1
fi

if [[ -e "$LEGACY_PLIST" ]]; then
  echo "FAIL: automatic-start LaunchAgent still exists: $LEGACY_PLIST" >&2
  exit 1
fi
if launchctl print "gui/$(id -u)/$LEGACY_LABEL" >/dev/null 2>&1; then
  echo "FAIL: automatic-start LaunchAgent is loaded: $LEGACY_LABEL" >&2
  exit 1
fi

for command_name in start stop status; do
  command_path="$RAYCAST_DIRECTORY/${command_name}-rustdesk-lan.sh"
  if [[ -e "$command_path" ]]; then
    echo "FAIL: redundant Raycast command still exists: $command_path" >&2
    exit 1
  fi
done

if [[ ! -f "$APP_DIR/Contents/Resources/RustDeskLAN.icns" ]]; then
  echo "FAIL: installed application icon is missing." >&2
  exit 1
fi
if [[ ! -x "$APP_DIR/Contents/Resources/regenerate-token-macos.sh" ]]; then
  echo "FAIL: access-token regeneration control is missing." >&2
  exit 1
fi

echo "$designated_requirement"
echo "PASS: stable signature, single Raycast application, custom icon, and no automatic-start item."
"$APP_DIR/Contents/Resources/status-macos.sh"
