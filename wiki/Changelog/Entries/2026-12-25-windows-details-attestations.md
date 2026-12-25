---
date: 2026-12-25
history: Release process notes build provenance attestations and the Windows program details
pages: Development/Release-Process
by: Claude
---
- **Windows program details and build provenance attestations** (`exe-stamp` crate, `.github/workflows/release.yml` `build` and `draft`): `axcenity-exe-stamp` writes the Windows programs' version resource (product `Axcenity Engine`, the release version, a description) with `editpe` in the build job, since Rust leaves none; the installer's ProductName matches. `draft` now attests every file in `SHA256SUMS.txt` with `actions/attest-build-provenance` (Sigstore, needs `id-token: write` and `attestations: write` on that job only), checked with `gh attestation verify FILE --repo Axcenity-Studios/Axcenity-Engine`. **Decision:** Paul (2026-12-25) wants free signing only and put SignPath Foundation on hold; attestations prove a download's origin but don't remove the SmartScreen or Gatekeeper warnings. `docs/project/releases.md`.
