## MODIFIED Requirements

### Requirement: Apple notarization and Windows signing are documented human-gated follow-ups

The spec, design, and the project instructions (`AGENTS.md`, which `CLAUDE.md` imports) SHALL document that **macOS bundles are unsigned at the OS level** (no `codesign`/`notarytool`) and **Windows bundles are unsigned with Authenticode** (no code-signing certificate). On macOS, users see a Gatekeeper warning (right-click → Open to bypass). On Windows, users see a SmartScreen "Windows protected your PC" warning on first install/update of the unsigned NSIS installer (More info → Run anyway to bypass); because `tauri-plugin-updater` runs the installer in place, auto-update still works through that one-time prompt.

The **Tauri signer (minisign)** provides artifact integrity for the updater on all platforms; this is orthogonal to OS-level signing (Apple notarization / Windows Authenticode).

The macOS follow-up gate SHALL be documented as: (a) Apple Developer Program ($99/yr), (b) Developer ID Application cert, (c) `APPLE_CERTIFICATE` + `APPLE_CERTIFICATE_PASSWORD` + `APPLE_SIGNING_IDENTITY` + `APPLE_ID` + `APPLE_TEAM_ID` + `APPLE_ID_PASSWORD` GH secrets, (d) codesign + notarize steps in `build-macos`, (e) cut a release.

The Windows follow-up gate SHALL be documented as: (a) obtain an Authenticode code-signing certificate (OV ~$200/yr, or EV for immediate SmartScreen reputation), (b) configure the cert + password as GH secrets (e.g. `WINDOWS_CERTIFICATE` (base64 `.pfx`) + `WINDOWS_CERTIFICATE_PASSWORD`), (c) add a `signtool` / Tauri `bundle.windows.certificateThumbprint`-or-`signCommand` step to `build-windows`, (d) cut a release — at which point SmartScreen warnings subside (immediately for EV, with reputation buildup for OV).

#### Scenario: Unsigned app opens with the OS bypass on each platform

- **WHEN** a user downloads the unsigned `.dmg` (macOS 13+) or runs the unsigned `.msi`/NSIS installer (Windows)
- **THEN** macOS SHALL show a Gatekeeper "unidentified developer" dialog (bypass: right-click → Open) and Windows SHALL show a SmartScreen "Windows protected your PC" dialog (bypass: More info → Run anyway), and after the one-time bypass the app SHALL launch normally

#### Scenario: Tauri updater integrity works without OS-level signing

- **WHEN** `tauri-plugin-updater` checks for an update and downloads a new `.app.tar.gz` (macOS), `.AppImage` (Linux), or `*-setup.nsis.zip` (Windows)
- **THEN** the minisign signature in `latest.json` SHALL be verified against the pubkey in `tauri.conf.json`, and a verified update SHALL be staged/installed regardless of Apple/Authenticode signing status (subject, on Windows, to the one-time SmartScreen prompt while unsigned)
