## MODIFIED Requirements

### Requirement: Key rotation procedure documented and supported

The signing key MAY be rotated. The procedure SHALL be: (1) generate a new keypair, (2) replace the GH secret `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, (3) update `tauri.conf.json` `plugins.updater.pubkey` with the new public key, (4) commit the pubkey change and cut a release. Users running an AppImage signed with the OLD key SHALL NOT be able to verify updates signed with the NEW key — they will need to manually download the AppImage from the new release.

#### Scenario: Rotation procedure cuts an unverifiable-from-old-keys release
- **GIVEN** the signing key has been rotated and the new pubkey committed
- **WHEN** a release is cut with the new key
- **AND** a user running an AppImage signed with the OLD key clicks About → Update
- **THEN** the updater plugin SHALL fail verification with a "pubkey mismatch" or equivalent error
- **AND** the user MAY manually download the new AppImage from the GH release page to recover

#### Scenario: Rotation is documented in CLAUDE.md
- **WHEN** a developer reads the "Release commands" section of the project instructions (`AGENTS.md`, which `CLAUDE.md` imports)
- **THEN** there SHALL be a "Key rotation" subsection describing the 4-step procedure above
- **AND** the trade-off (old AppImages cannot auto-update) SHALL be explicitly noted
