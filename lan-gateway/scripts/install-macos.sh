#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="$HOME/Applications/RustDesk LAN.app"
CONTENTS="$APP_DIR/Contents"
SUPPORT="$HOME/Library/Application Support/RustDesk LAN"
PLIST="$HOME/Library/LaunchAgents/com.scpforks.rustdesk.lan.plist"
BIND_ADDRESS="${RUSTDESK_LAN_BIND:-192.168.1.224:6080}"

case "$BIND_ADDRESS" in
  127.*|10.*|192.168.*|172.1[6-9].*|172.2[0-9].*|172.3[01].*) ;;
  *) echo "Refusing non-private RUSTDESK_LAN_BIND: $BIND_ADDRESS" >&2; exit 1 ;;
esac

cargo build --locked --release --manifest-path "$ROOT/lan-gateway/Cargo.toml"
mkdir -p "$CONTENTS/MacOS" "$SUPPORT" "$(dirname "$PLIST")"
install -m 0755 "$ROOT/lan-gateway/target/release/rustdesk-lan" "$CONTENTS/MacOS/rustdesk-lan"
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
/usr/libexec/PlistBuddy -c 'Add :LSUIElement bool true' "$CONTENTS/Info.plist"
/usr/bin/codesign --force --sign - --identifier com.scpforks.rustdesk.lan "$APP_DIR"

/usr/libexec/PlistBuddy -c 'Clear dict' "$PLIST" 2>/dev/null || true
/usr/libexec/PlistBuddy -c 'Add :Label string com.scpforks.rustdesk.lan' "$PLIST"
/usr/libexec/PlistBuddy -c 'Add :ProgramArguments array' "$PLIST"
/usr/libexec/PlistBuddy -c "Add :ProgramArguments:0 string $CONTENTS/MacOS/rustdesk-lan" "$PLIST"
/usr/libexec/PlistBuddy -c 'Add :ProgramArguments:1 string --bind' "$PLIST"
/usr/libexec/PlistBuddy -c "Add :ProgramArguments:2 string $BIND_ADDRESS" "$PLIST"
/usr/libexec/PlistBuddy -c 'Add :ProgramArguments:3 string --token-file' "$PLIST"
/usr/libexec/PlistBuddy -c "Add :ProgramArguments:4 string $SUPPORT/access-token" "$PLIST"
/usr/libexec/PlistBuddy -c 'Add :RunAtLoad bool true' "$PLIST"
/usr/libexec/PlistBuddy -c 'Add :KeepAlive bool true' "$PLIST"
/usr/libexec/PlistBuddy -c "Add :StandardOutPath string $SUPPORT/stdout.log" "$PLIST"
/usr/libexec/PlistBuddy -c "Add :StandardErrorPath string $SUPPORT/stderr.log" "$PLIST"

/bin/launchctl bootout "gui/$(id -u)/com.scpforks.rustdesk.lan" 2>/dev/null || true
loaded=false
for _attempt in 1 2 3; do
  if /bin/launchctl bootstrap "gui/$(id -u)" "$PLIST"; then
    loaded=true
    break
  fi
  sleep 1
done
if [[ "$loaded" != true ]]; then
  echo "Could not load $PLIST after three attempts." >&2
  exit 1
fi
/bin/launchctl kickstart -k "gui/$(id -u)/com.scpforks.rustdesk.lan"

echo "Installed RustDesk LAN at $APP_DIR"
echo "Open http://$BIND_ADDRESS"
echo "Access token: $(<"$SUPPORT/access-token")"
echo "Grant Screen Recording and Accessibility to RustDesk LAN in System Settings > Privacy & Security."
