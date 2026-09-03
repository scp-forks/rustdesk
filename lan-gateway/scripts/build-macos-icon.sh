#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SOURCE="$ROOT/lan-gateway/assets/AppIcon-1024.png"
OUTPUT="${1:?usage: build-macos-icon.sh OUTPUT.icns}"

temporary_directory="$(mktemp -d /tmp/rustdesk-lan-icon.XXXXXX)"
case "$temporary_directory" in
  /tmp/rustdesk-lan-icon.*|/private/tmp/rustdesk-lan-icon.*) ;;
  *) echo "Unexpected temporary directory: $temporary_directory" >&2; exit 1 ;;
esac
cleanup() {
  rm -rf "$temporary_directory"
}
trap cleanup EXIT

icon_directory="$temporary_directory/png"
mkdir -p "$icon_directory" "$(dirname "$OUTPUT")"
for pixels in 16 32 64 128 256 512 1024; do
  sips -z "$pixels" "$pixels" "$SOURCE" --out "$icon_directory/$pixels.png" >/dev/null
done

rustc --edition 2021 -D warnings "$ROOT/lan-gateway/tools/icns-pack.rs" \
  -o "$temporary_directory/icns-pack"
"$temporary_directory/icns-pack" "$icon_directory" "$OUTPUT"
