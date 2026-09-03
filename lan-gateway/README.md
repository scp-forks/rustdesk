# RustDesk LAN gateway

`rustdesk-lan` is a macOS-only, browser-based remote screen gateway kept separate from the normal RustDesk client. It enumerates active displays, streams the selected display as MJPEG, and accepts touch/mouse/keyboard input through a small embedded web UI.

The binary has no outbound socket code and does not link RustDesk rendezvous, relay, account, update, analytics, or crash-reporting modules. It accepts connections only on loopback, RFC1918, IPv6 ULA, or link-local addresses and rejects non-private peers.

## Install on this Mac

```sh
./lan-gateway/scripts/install-macos.sh
```

The default URL is `http://192.168.1.224:6080`. Override it when the Mac's address changes:

```sh
RUSTDESK_LAN_BIND=192.168.1.50:6080 ./lan-gateway/scripts/install-macos.sh
```

Grant the installed **RustDesk LAN** app both Screen Recording and Accessibility permission under **System Settings → Privacy & Security**, then restart it with:

```sh
launchctl kickstart -k gui/$(id -u)/com.scpforks.rustdesk.lan
```

The installer prints the generated access token. It remains in `~/Library/Application Support/RustDesk LAN/access-token` with mode `0600`.

## WireGuard later

Bind to the Mac's WireGuard address and reinstall, for example `RUSTDESK_LAN_BIND=10.8.0.2:6080 ./lan-gateway/scripts/install-macos.sh`. Keep the port closed on the public interface. HTTP traffic inside WireGuard is encrypted by the tunnel.

## Security and limitations

- The current LAN transport is HTTP. Use it only on a trusted LAN or inside WireGuard; the access token is not protected from packet capture on a hostile LAN.
- The UI supports display selection, direct pointer/touch control, drag, right click, wheel/trackpad scrolling, text entry, common navigation keys, and modifier-assisted shortcuts.
- MJPEG favors auditability and Safari compatibility over bandwidth efficiency. Defaults are 1600 pixels wide, 6 FPS, JPEG quality 68. Higher settings are available through the command line.
- Audio, clipboard, file transfer, and unattended access while no user is logged in are intentionally out of scope.

## Updating from upstream

Keep this work on `feature/internal-lan-appliance`. Merge upstream RustDesk into the branch, then run:

```sh
./lan-gateway/scripts/verify-private-build.sh
./lan-gateway/scripts/install-macos.sh
```

Because this directory is its own Cargo workspace and existing RustDesk source is untouched, upstream merges should normally require no gateway conflict resolution.
