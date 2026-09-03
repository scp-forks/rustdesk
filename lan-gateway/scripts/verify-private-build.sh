#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
MANIFEST="$ROOT/lan-gateway/Cargo.toml"
BINARY="$ROOT/lan-gateway/target/release/rustdesk-lan"

cargo fmt --manifest-path "$MANIFEST" -- --check
cargo clippy --locked --manifest-path "$MANIFEST" --all-targets -- -D warnings
cargo test --locked --manifest-path "$MANIFEST"
cargo build --locked --release --manifest-path "$MANIFEST"

if rg -n 'TcpStream::connect|UdpSocket|reqwest|hyper|curl|rustdesk\.com|api\.github\.com|telemetry|analytics|sentry|rendezvous' \
  "$ROOT/lan-gateway/src" "$ROOT/lan-gateway/web" "$ROOT/lan-gateway/macos" \
  "$ROOT/lan-gateway/tools" "$ROOT/lan-gateway/build.rs" "$MANIFEST"; then
  echo "Outbound-network or telemetry marker found in gateway source." >&2
  exit 1
fi

if nm -u "$BINARY" | rg '_connect($|\$)|CFNetwork|URLSession|curl'; then
  echo "Outbound-network symbol found in gateway binary." >&2
  exit 1
fi

if strings "$BINARY" | rg 'https://|rustdesk\.com|api\.github\.com|telemetry|analytics|sentry|rendezvous'; then
  echo "External service marker found in gateway binary." >&2
  exit 1
fi

echo "Private-build verification passed: no outbound client symbols or external service markers."
