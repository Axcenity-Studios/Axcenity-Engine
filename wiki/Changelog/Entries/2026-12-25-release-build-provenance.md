---
date: 2026-12-25
history: Release process notes the Sigstore build provenance attestations on every release file
pages: Development/Release-Process
by: Claude
---
- **Signed build provenance for release files** (`.github/workflows/release.yml` Sign and draft, `actions/attest@v4`): every file in `SHA256SUMS.txt` gets a SLSA build provenance attestation signed through Sigstore with the job's GitHub OIDC token (no key to keep; free on a public repository), verified with `gh attestation verify FILE --repo Axcenity-Studios/Axcenity-Engine`. **Decision:** Paul (2026-12-25) chose free provenance over paid OS signing; Sigstore's root isn't trusted by Windows or macOS, so SmartScreen and Gatekeeper warnings are unchanged (AX-0001). `docs/project/releases.md`, "Build provenance".
