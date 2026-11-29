# SFT-063 — Responsiveness, idle usage and large lists

| | |
| --- | --- |
| Covers | INC-015 · rendering, SFTP, cached panels, Metal redraw |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the app stays responsive on large projects and remote workspaces and is quiet when idle.

## Preconditions
- A project with thousands of files and a long Git history; an SSH project; an activity monitor or profiling tool.

## Test sequence
1. **Do:** Open a large file tree and scroll rapidly.
   **Expect:** Virtualized rows stay smooth; no visible frame stalls or missing rows.
2. **Do:** Open a large transcript or changes list and scroll.
   **Expect:** CPU does not spike continuously; only visible rows are rendered.
3. **Do:** Transfer many small files over SSH.
   **Expect:** Pipelined SFTP keeps progress moving; the UI remains responsive during transfer.
4. **Do:** Leave the app idle with a project open and measure CPU/GPU for 5 minutes.
   **Expect:** Idle usage is low and stable; no runaway animation or watcher loop.
5. **Do:** Set "Activity animation" to Fluid 60 and Low 8, comparing idle usage.
   **Expect:** Higher FPS costs more while active but both settle low when idle.
6. **Do:** On macOS toggle `HATO_FULL_REDRAW=1` and compare scrolling.
   **Expect:** Damage-region redraw is the default; full redraw is a diagnostic fallback.
7. **Do:** Set `HATO_SLOW_OP_MS` low and exercise remote operations.
   **Expect:** Slow operations are logged without changing behavior.
8. **Do:** Switch workspaces repeatedly with several panels open.
   **Expect:** Cached panels return quickly and no stale content flashes.

## Variants
- Windows: verify Direct3D 11 rendering does not degrade with many panels; Linux: verify no desktop build is assumed.

## Known limits
- Large gradients/shadows and some native canvas paths remain GPU costs; visual review of every panel is still pending upstream.
