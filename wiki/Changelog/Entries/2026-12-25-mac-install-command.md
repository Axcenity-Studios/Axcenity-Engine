---
date: 2026-12-25
---
- **Mac install command and the Apple note** (`packaging/macos/install.sh`, `editor` `app/files/export.rs` `APPLE_NOTE`): `curl -fsSL …/packaging/macos/install.sh | bash` installs or updates the editor from the newest release's disk image, checked against `SHA256SUMS.txt`. curl sets no quarantine mark, so Gatekeeper doesn't stop the ad hoc signed app. README, install and release docs, the disk image's guide and Build Game's macOS row now say the Mac app isn't signed by Apple and that publishing for Apple devices takes the developer's own Apple Developer membership. **Decision:** Paul (2026-12-25) won't pay for Apple signing; Mac stays ad hoc signed. `docs/project/install.md`.
