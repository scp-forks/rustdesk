# RustDesk LAN gateway

`rustdesk-lan` is a macOS-only, browser-based remote screen gateway kept separate from the normal RustDesk client. It enumerates active displays, streams the selected display as MJPEG, and accepts touch/mouse/keyboard input through a small embedded web UI.

The binary has no outbound socket code and does not link RustDesk rendezvous, relay, account, update, analytics, or crash-reporting modules. It accepts connections only on loopback, RFC1918, IPv6 ULA, or link-local addresses and rejects non-private peers.

## Install on this Mac

Create the private local signing identity once, then build and install:

```sh
./lan-gateway/scripts/setup-local-signing.sh
./lan-gateway/scripts/install-macos.sh
```

The signing identity remains in the login keychain and gives every rebuild the same macOS code identity. Keep the app at `~/Applications/RustDesk LAN.app`, keep the bundle identifier `com.scpforks.rustdesk.lan`, and keep signing with `RustDesk LAN Local Code Signing`. Screen Recording and Accessibility approvals then carry forward across rebuilds. The installer refuses to use an ad-hoc signature or to build without the stable identity.

Installation does not start the gateway and does not create a LaunchAgent, Login Item, Background Item, or other automatic-start configuration. Raycast shows one **RustDesk LAN** Application result with the custom three-display LAN icon. Earlier Start, Stop, and Status Script Commands are removed during installation because their controls are available from the menu-bar app.

The **RustDesk LAN** Application launches the menu-bar controller and starts the gateway. The menu-bar icon provides live status, Start Gateway, Stop Gateway, Copy URL, Copy Access Token, Regenerate Access Token, and Quit RustDesk LAN. Stop halts screen access but keeps the explicitly launched controller available; Quit stops the gateway and removes the menu icon.

Use those controls or run the sealed scripts directly:

```sh
~/Applications/RustDesk\ LAN.app/Contents/Resources/start-macos.sh
~/Applications/RustDesk\ LAN.app/Contents/Resources/stop-macos.sh
```

While running, the default URL is `http://192.168.1.224:6080`. Override it when the Mac's address changes:

```sh
RUSTDESK_LAN_BIND=192.168.1.50:6080 ./lan-gateway/scripts/start-macos.sh
```

On the first manual start, open the RustDesk LAN menu-bar icon and deliberately choose **Request macOS Permissions…**. Startup never opens System Settings or requests a permission by itself. Grant the installed **RustDesk LAN** app both Screen Recording and Accessibility permission, then choose **Quit RustDesk LAN** and launch it once more.

```sh
./lan-gateway/scripts/stop-macos.sh
./lan-gateway/scripts/start-macos.sh
```

Grant permissions only after the stable identity is installed. The menu reports Screen and Control permission independently. Rebuilding and reinstalling should not prompt again. Rotating or deleting the signing identity, changing the bundle identifier, or moving to a different app path may require approval again.

The installer prints the generated access token. It remains in `~/Library/Application Support/RustDesk LAN/access-token` with mode `0600` across stop/start, application exits, and reinstalls. **Regenerate Access Token…** asks for confirmation, replaces it permanently, restarts the gateway if it was running, invalidates existing browser sessions, and copies the new token to the clipboard.

## WireGuard later

Bind to the Mac's WireGuard address when starting, for example `RUSTDESK_LAN_BIND=10.8.0.2:6080 ./lan-gateway/scripts/start-macos.sh`. Keep the port closed on the public interface. HTTP traffic inside WireGuard is encrypted by the tunnel.

## Security and limitations

- The current LAN transport is HTTP. Use it only on a trusted LAN or inside WireGuard; the access token is not protected from packet capture on a hostile LAN.
- Each browser opens in **Mode: View**, which blocks input at both the browser and server. View mode supports two-finger pinch zoom and one-finger panning while zoomed. Deliberately choose **Mode: Control** to enable pointer/touch control, drag, right click, scrolling, text entry, navigation keys, and modifier-assisted shortcuts. Backgrounding Safari returns the session to View mode.
- In Control mode, tap the microphone next to **Keyboard** to open a draft. Browsers that allow speech recognition at the viewer’s address show the transcript as you speak. If the browser requires a secure connection or denies microphone access, use the microphone on the device keyboard. You can edit the draft before tapping **Send**. The browser uses its configured speech service, which may process audio off-device. The Mac receives the submitted text.
- The Safari viewer uses the dynamic viewport and contains the entire selected display without cropping. Its upper-right immersive-view button hides both control bars, removes viewer padding, and remains translucently available to restore the controls. Display switches supersede that browser's previous MJPEG response, preventing abandoned Safari connections from exhausting the stream limit. Backgrounding retires the suspended connection; returning to Safari reauthenticates and creates a fresh stream automatically.
- MJPEG favors auditability and Safari compatibility over bandwidth efficiency. Defaults are 1600 pixels wide, 6 FPS, JPEG quality 68. Higher settings are available through the command line.
- Audio, clipboard, file transfer, and unattended access while no user is logged in are intentionally out of scope.

## Updating from upstream

Keep this work on `feature/internal-lan-appliance`. Merge upstream RustDesk into the branch, then run:

```sh
./lan-gateway/scripts/verify-private-build.sh
./lan-gateway/scripts/install-macos.sh
./lan-gateway/scripts/audit-macos-install.sh
```

Because this directory is its own Cargo workspace and existing RustDesk source is untouched, upstream merges should normally require no gateway conflict resolution.

See [OPERATIONS.md](OPERATIONS.md) for the complete update, signing, Raycast, audit, backup, and recovery runbook.

The application icon source is `assets/AppIcon-1024.png`. `scripts/build-macos-icon.sh` deterministically produces the signed multi-resolution ICNS during installation.
