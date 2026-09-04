#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$HOME/Applications/RustDesk LAN.app"
CONTENTS="$APP_DIR/Contents"
SUPPORT="$HOME/Library/Application Support/RustDesk LAN"
BIND_ADDRESS="${RUSTDESK_LAN_BIND:-192.168.1.224:6080}"
SIGNING_IDENTITY="${RUSTDESK_LAN_SIGNING_IDENTITY:-RustDesk LAN Local Code Signing}"
KEYCHAIN="${RUSTDESK_LAN_KEYCHAIN:-$HOME/Library/Keychains/login.keychain-db}"

case "$BIND_ADDRESS" in
  127.*|10.*|192.168.*|172.1[6-9].*|172.2[0-9].*|172.3[01].*) ;;
  *) echo "Refusing non-private RUSTDESK_LAN_BIND: $BIND_ADDRESS" >&2; exit 1 ;;
esac

if ! security find-identity -v -p codesigning "$KEYCHAIN" | grep -Fq "\"$SIGNING_IDENTITY\""; then
  echo "Missing stable code-signing identity: $SIGNING_IDENTITY" >&2
  echo "Run $ROOT/lan-gateway/scripts/setup-local-signing.sh once, then reinstall." >&2
  exit 1
fi

cargo build --locked --release --manifest-path "$ROOT/lan-gateway/Cargo.toml"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources" "$SUPPORT"
install -m 0755 "$ROOT/lan-gateway/target/release/rustdesk-lan" "$CONTENTS/MacOS/rustdesk-lan"
/bin/rm -f "$CONTENTS/MacOS/rustdesk-lan-menu"
install -m 0755 "$ROOT/lan-gateway/scripts/start-macos.sh" "$CONTENTS/Resources/start-macos.sh"
install -m 0755 "$ROOT/lan-gateway/scripts/stop-macos.sh" "$CONTENTS/Resources/stop-macos.sh"
install -m 0755 "$ROOT/lan-gateway/scripts/status-macos.sh" "$CONTENTS/Resources/status-macos.sh"
install -m 0755 "$ROOT/lan-gateway/scripts/regenerate-token-macos.sh" "$CONTENTS/Resources/regenerate-token-macos.sh"
"$ROOT/lan-gateway/scripts/build-macos-icon.sh" "$CONTENTS/Resources/RustDeskLAN.icns"
if [[ ! -f "$SUPPORT/access-token" ]]; then
  /usr/bin/openssl rand -hex 24 > "$SUPPORT/access-token"
  chmod 0600 "$SUPPORT/access-token"
fi

/usr/libexec/PlistBuddy -c 'Clear dict' "$CONTENTS/Info.plist" 2>/dev/null || true
/usr/libexec/PlistBuddy -c 'Add :CFBundleIdentifier string com.scpforks.rustdesk.lan' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundleName string RustDesk LAN' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundleDisplayName string RustDesk LAN' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundleExecutable string rustdesk-lan' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundlePackageType string APPL' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundleShortVersionString string 0.1.0' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :CFBundleIconFile string RustDeskLAN' "$CONTENTS/Info.plist"
/usr/libexec/PlistBuddy -c 'Add :LSUIElement bool true' "$CONTENTS/Info.plist"
/usr/bin/codesign --force --keychain "$KEYCHAIN" --sign "$SIGNING_IDENTITY" --timestamp=none \
  --identifier com.scpforks.rustdesk.lan "$APP_DIR"
/usr/bin/codesign --verify --strict --verbose=2 "$APP_DIR"

designated_requirement="$(/usr/bin/codesign --display --requirements - "$APP_DIR" 2>&1)"
if [[ "$designated_requirement" == *"cdhash"* ]]; then
  echo "Refusing an ad-hoc, build-specific code signature." >&2
  exit 1
fi
if [[ "$designated_requirement" != *'identifier "com.scpforks.rustdesk.lan"'* ]]; then
  echo "Installed app has an unexpected designated requirement." >&2
  exit 1
fi

"$ROOT/lan-gateway/scripts/sync-raycast.sh"

echo "Installed RustDesk LAN at $APP_DIR"
echo "Access token: $(<"$SUPPORT/access-token")"
echo "It is stopped and will not launch automatically."
echo "Start it from Raycast or with: $CONTENTS/Resources/start-macos.sh"
