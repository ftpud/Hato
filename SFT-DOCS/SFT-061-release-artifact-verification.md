# SFT-061 — Release assets, signatures and checksums

| | |
| --- | --- |
| Covers | INC-006, INC-007, INC-018 · `.github/workflows/release.yml`, `tools/release/*` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a release contains the right assets for each platform and they are verifiable before sign-off.

## Preconditions
- A completed release created by the "Build signed release" workflow.

## Test sequence
1. **Do:** List the release assets.
   **Expect:** `Hato-<label>-macos-arm64.dmg`, `Hato-<label>-windows-x86_64.zip`, `hatod-<label>-linux-x86_64.tar.gz`, `hatod-<label>-linux-aarch64.tar.gz`, `hatod-<label>-windows-x86_64.zip` and `SHA256SUMS` are present.
2. **Do:** Verify the version label and tag.
   **Expect:** The tag matches `version.py` output; prerelease labels are flagged as prereleases.
3. **Do:** Run `shasum -a 256 -c SHA256SUMS` for all assets.
   **Expect:** Every asset matches its published hash.
4. **Do:** Verify the macOS DMG signature and notarization.
   **Expect:** `spctl`/Gatekeeper accepts it and the Developer ID is correct.
5. **Do:** Verify the Windows ZIP contents and optional signature.
   **Expect:** `Hato\hato.exe` and the bundled daemon are present; signature is valid when signing secrets were configured.
6. **Do:** Inspect the Linux tarballs.
   **Expect:** Static ELF 64-bit daemons for x86_64 and aarch64; no desktop artifact is included.
7. **Do:** Check the workflow's `version`, `linux`, `windows-daemon`, `windows`, `macos` and `publish` jobs.
   **Expect:** The release was created only after all platform builds succeeded; concurrency serialized releases without cancellation.
8. **Do:** Install each artifact and launch once.
   **Expect:** Each starts and reports the version matching the release label (SFT-056/SFT-057).

## Variants
- A prerelease label should be marked `--prerelease` and excluded from "latest" checks (see SFT-065).

## Known limits
- The Windows package may be unsigned; this is documented and produces SmartScreen warnings.
