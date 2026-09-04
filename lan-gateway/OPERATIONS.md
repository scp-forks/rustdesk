# RustDesk LAN operations runbook

This runbook is the durable procedure for maintaining the private macOS LAN gateway. It is intentionally separate from upstream RustDesk networking and has no automatic-start service.

## Invariants

Keep all three of these stable so macOS recognizes rebuilt versions as the same app:

- App path: `~/Applications/RustDesk LAN.app`
- Bundle identifier: `com.scpforks.rustdesk.lan`
- Signing identity: `RustDesk LAN Local Code Signing`

macOS stores privacy approval against an app's designated requirement. An ad-hoc signature is tied to one build's code hash, so it cannot preserve approval after the executable changes. The private certificate produces a designated requirement containing the bundle identifier and certificate hash instead. The menu controller and screen server deliberately share that same requirement so one privacy approval applies to both code paths. See Apple's [Inside Code Signing: Requirements](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements) and [Code Signing Tasks](https://developer.apple.com/library/archive/documentation/Security/Conceptual/CodeSigningGuide/Procedures/Procedures.html).

The self-signed identity establishes continuity for this Mac. It is not a Developer ID certificate, notarization, or a claim of public publisher identity.

## First-time setup

Run this once per Mac user account:

```sh
./lan-gateway/scripts/setup-local-signing.sh
```

This creates a 20-year self-signed Code Signing certificate and its private key in `~/Library/Keychains/login.keychain-db`. Temporary certificate packaging files are mode-restricted and deleted after import. No private key or certificate is stored in the repository.

Then install:

```sh
./lan-gateway/scripts/install-macos.sh
```

The installer:

1. Refuses a non-private bind address.
2. Refuses to continue unless the stable signing identity is available.
3. Builds the isolated `lan-gateway` Cargo workspace.
4. Installs and signs `~/Applications/RustDesk LAN.app`.
5. Preserves the existing access token.
6. Registers the application with Launch Services and removes the three obsolete Raycast Script Commands.
7. Leaves the gateway stopped.

It does not create a LaunchAgent, Login Item, Background Item, daemon, or scheduled task.

## First permission approval

After the stable identity is in place, launch **RustDesk LAN** from Raycast. Startup does not request a permission or open System Settings. Open its menu-bar icon and deliberately choose **Request macOS Permissions…**, then approve **RustDesk LAN** in both locations:

- System Settings → Privacy & Security → Screen Recording
- System Settings → Privacy & Security → Accessibility

Then choose **Quit RustDesk LAN** and launch it again. The menu should report `Screen On · Control On`. These approvals should survive future rebuilds as long as the three invariants above remain unchanged.

Do not run `tccutil reset` as routine maintenance. It erases approval and forces another prompt.

## Everyday operation

Raycast provides one result:

- **RustDesk LAN** (Application) — launches the menu-bar controller and starts the gateway.

Launching the Application displays the custom three-display LAN icon in the menu bar. Its menu provides live status, Start Gateway, Stop Gateway, Copy URL, Copy Access Token, Regenerate Access Token, and Quit RustDesk LAN. **Stop Gateway** halts capture and network listening but keeps the controller open. **Quit RustDesk LAN** stops the gateway, exits the controller, and removes the icon. The controller exists only after an explicit launch and is never registered to start at login.

The equivalent direct commands are:

```sh
~/Applications/RustDesk\ LAN.app/Contents/Resources/start-macos.sh
~/Applications/RustDesk\ LAN.app/Contents/Resources/stop-macos.sh
~/Applications/RustDesk\ LAN.app/Contents/Resources/status-macos.sh
```

The default URL is `http://192.168.1.224:6080`. The access token is stored with mode `0600` at:

```text
~/Library/Application Support/RustDesk LAN/access-token
```

On iPad Safari, the full selected desktop is letterboxed inside the available dynamic viewport; it should not extend beneath Safari's controls. Tap the corner-expand icon at the upper right for immersive view. This hides the RustDesk LAN header and input tray, removes viewer padding, and requests native browser fullscreen where Safari supports it. A translucent corner-collapse icon remains available to restore the controls.

Every new or resumed browser session defaults to **Mode: View**. In that mode, the browser does not send host input and the server rejects input for that browser. Pinch with two fingers to zoom up to 4× and drag with one finger to pan while zoomed. Choose **Mode: Control** deliberately to enable the remaining input buttons and interaction with the Mac. Backgrounding Safari revokes Control mode, retires its suspended MJPEG connection, and returning performs an authenticated refresh with a new stream generation.

Each display selection carries a per-browser generation number. A newer selection invalidates its older MJPEG response on the server, so rapid switching cannot consume the two-stream safety limit. The client retries a transiently interrupted current stream without claiming that Screen Recording permission was lost.

The token remains unchanged across stop/start, Quit, and rebuilds. To replace it, choose **Regenerate Access Token…** from the menu-bar icon and confirm. The replacement is written with mode `0600`, the gateway restarts only if it was running, all old browser cookies become invalid, and the new token is copied to the clipboard.

To bind a changed private address for one launch:

```sh
RUSTDESK_LAN_BIND=192.168.1.50:6080 \
  ~/Applications/RustDesk\ LAN.app/Contents/Resources/start-macos.sh
```

## Rebuild after local or upstream changes

Keep the gateway work on `feature/internal-lan-appliance`. After merging an upstream RustDesk update or changing the gateway:

```sh
./lan-gateway/scripts/verify-private-build.sh
./lan-gateway/scripts/install-macos.sh
./lan-gateway/scripts/audit-macos-install.sh
```

The first command formats, lints, tests, builds, and scans for outbound client code or external-service markers. The installer signs with the existing identity. The audit verifies the installed signature, rejects a build-specific `cdhash` designated requirement, checks the Raycast controls, and fails if the old automatic-start LaunchAgent has reappeared.

Reinstallation preserves the existing token and leaves the gateway stopped. Stop it before replacing a running build.

## Verify manually

Inspect the app's identity:

```sh
codesign --verify --strict --verbose=2 ~/Applications/RustDesk\ LAN.app
codesign --display --requirements - ~/Applications/RustDesk\ LAN.app
```

The requirement must contain both:

```text
identifier "com.scpforks.rustdesk.lan"
certificate root = H"..."
```

It must not contain `cdhash`.

Confirm there is no automatic-start configuration:

```sh
test ! -e ~/Library/LaunchAgents/com.scpforks.rustdesk.lan.plist
launchctl print gui/$(id -u)/com.scpforks.rustdesk.lan
```

The first command should succeed. The second should report that the service cannot be found.

## Raycast maintenance

The installed `.app` is registered with Launch Services and appears in Raycast as a normal Application. The installer also removes the obsolete `start-rustdesk-lan.sh`, `stop-rustdesk-lan.sh`, and `status-rustdesk-lan.sh` commands from this Mac's existing `~/raycast-scripts` directory.

Re-run this command if only Raycast registration or cleanup needs refreshing:

```sh
./lan-gateway/scripts/sync-raycast.sh
```

Raycast documents its Application search and Script Commands in its [manual](https://manual.raycast.com).

The custom icon source is `lan-gateway/assets/AppIcon-1024.png`. `scripts/build-macos-icon.sh` scales it and packages the ICNS representations without an external dependency. The installer sets `CFBundleIconFile`, re-registers the app with Launch Services, and removes the three obsolete Script Commands so Raycast presents one Application result.

## Signing identity backup and recovery

The private key is the continuity anchor for macOS permissions. Back it up using Keychain Access:

1. Open Keychain Access and select the login keychain.
2. Find **RustDesk LAN Local Code Signing** under My Certificates.
3. Export the identity as an encrypted `.p12` file.
4. Store that encrypted backup outside the repository in a protected backup location.

Never commit the `.p12`, PEM certificate, private key, access token, or logs.

If the identity is permanently lost or intentionally rotated, run `setup-local-signing.sh` to create a new one after removing the unusable certificate in Keychain Access. The new certificate has a different designated requirement, so Screen Recording and Accessibility must be approved once again.

## WireGuard later

Bind the gateway to the Mac's WireGuard address, for example:

```sh
RUSTDESK_LAN_BIND=10.8.0.2:6080 \
  ~/Applications/RustDesk\ LAN.app/Contents/Resources/start-macos.sh
```

Keep TCP port 6080 closed on public interfaces. The gateway deliberately uses plain HTTP; WireGuard supplies transport encryption and peer authentication. Do not expose this HTTP listener directly to the internet.
