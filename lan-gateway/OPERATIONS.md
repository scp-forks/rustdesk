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
6. Installs Raycast controls into `~/raycast-scripts`.
7. Leaves the gateway stopped.

It does not create a LaunchAgent, Login Item, Background Item, daemon, or scheduled task.

## First permission approval

After the stable identity is in place, launch **RustDesk LAN** from Raycast. Startup does not request a permission or open System Settings. Open its menu-bar icon and deliberately choose **Request macOS Permissions…**, then approve **RustDesk LAN** in both locations:

- System Settings → Privacy & Security → Screen Recording
- System Settings → Privacy & Security → Accessibility

Then choose **Quit RustDesk LAN** and launch it again. The menu should report `Screen On · Control On`. These approvals should survive future rebuilds as long as the three invariants above remain unchanged.

Do not run `tccutil reset` as routine maintenance. It erases approval and forces another prompt.

## Everyday operation

Raycast provides four results:

- **RustDesk LAN** (Application) — launches the menu-bar controller and starts the gateway.
- **Start RustDesk LAN** — starts the gateway on demand.
- **Stop RustDesk LAN** — stops only the installed gateway process recorded in its PID file.
- **RustDesk LAN Status** — reports whether it is running and its URL.

Launching either the Application or Start command ensures the menu-bar icon is present. Its menu provides live status, Start Gateway, Stop Gateway, Copy URL, Copy Access Token, and Quit RustDesk LAN. **Stop Gateway** halts capture and network listening but keeps the controller open. **Quit RustDesk LAN** stops the gateway, exits the controller, and removes the icon. The controller exists only after an explicit launch and is never registered to start at login.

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

The tracked Raycast scripts live in `lan-gateway/raycast/`. The installer copies them into `~/raycast-scripts`, which is this Mac's existing Script Commands directory. Raycast documents Script Commands and directory registration in its [manual](https://manual.raycast.com/script-commands).

Re-run this command if only the Raycast wrappers need refreshing:

```sh
./lan-gateway/scripts/install-raycast.sh
```

If Raycast stops indexing that directory, open Raycast Settings → Script Commands → Add Script Directory and select `~/raycast-scripts`.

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
