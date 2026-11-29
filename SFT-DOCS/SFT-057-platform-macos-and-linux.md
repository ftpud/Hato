# SFT-057 — macOS install and Linux daemon artifacts

| | |
| --- | --- |
| Covers | INC-006, INC-007 · `docs/RELEASING.md`, `tools/release/package-*.sh` |
| Platforms | macOS, Linux |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the published artifacts for macOS and Linux are usable and correctly versioned.

## Preconditions
- Signed macOS ARM64 DMG and the Linux `hatod` tarballs from a release.

## Test sequence
1. **Do:** Mount the DMG and drag Hato to Applications, then launch it.
   **Expect:** The app launches from the signed/notarized bundle with no Gatekeeper block.
2. **Do:** Check the bundle version and the `Contents/Resources/release-version` file.
   **Expect:** `CFBundleShortVersionString` is the numeric version and the resource contains the full release label.
3. **Do:** Verify the runtime copy under `~/Library/Application Support/Hato/runtimes/<release>/`.
   **Expect:** The launcher uses that runtime; `HATO_RUNTIME_HOME` relocates it when set.
4. **Do:** On Linux verify `hatod-<label>-linux-x86_64.tar.gz` and `-aarch64.tar.gz`.
   **Expect:** Each contains an ELF 64-bit static executable that runs `hato daemon status`/`features`.
5. **Do:** Confirm there is no Linux desktop artifact in the release.
   **Expect:** Only daemon tarballs are published; no desktop update is offered for Linux (see SFT-065).
6. **Do:** Run a Linux SSH project against the daemon.
   **Expect:** Terminals, Git, files and agents work over SSH; report Linux desktop as untested rather than assumed working.
7. **Do:** Check the `SHA256SUMS` file against the downloaded assets.
   **Expect:** Every published asset matches its hash (see SFT-061).

## Variants
- macOS reduce-motion setting and Metal rendering: verify Hato follows the OS setting (SFT-006).
- `HATO_FULL_REDRAW=1` and `HATO_SLOW_OP_MS` are diagnostic aids; verify they are documented.

## Known limits
- Linux desktop builds are not published or tested; only remote Linux workspaces are expected to work.
