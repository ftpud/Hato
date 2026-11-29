# INC-015 — Rendering and remote performance

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-25 → 2026-11-26 |
| Commits | `d1bffe6` cached daemon ensure, slow-op log · `7054f5a` pipelined SFTP, fewer idle redraws · `bc3d8fa` cached module panels, isolated scrollbar animations · `1d5490f` damage-region Metal redraw · `7eb26b3` activity animation cap · `4094ece` pixel terminal scrolling · `354b2ff` PLUGIN-DOCS guide |
| Related docs | `docs/UI_PERFORMANCE.md`, `vendor/gpui-pre-apple/HATO-PATCH.md`, `PLUGIN-DOCS/` |

## Goal

Cut CPU, GPU and network cost so Hato stays responsive on remote projects and idles cheaply.

## Scope

- SSH: ensure daemon once per connection, share concurrent ensures, cache binary digest.
- Slow-op logging (`HATO_SLOW_OP_MS`, default 200 ms).
- Pipelined SFTP requests.
- Native view caching for module panels; isolated scrollbar animations.
- Metal damage-region rendering (≤ 4 scissored rects, retained texture; `HATO_FULL_REDRAW=1` to disable).
- Window-wide activity animation cap (`motion.activityFps`) on a shared 60 Hz clock.
- Smooth pixel terminal scrolling.
- PLUGIN-DOCS developer guide.

## Functional requirements

- **FR-1** Repeated project actions on a live SSH connection only check `hello` instead of reinstalling.
- **FR-2** Identical frames skip the GPU entirely.
- **FR-3** Spinners, busy rows and ambient effects respect the activity FPS cap.
- **FR-4** Terminal scrolls by pixels.

## Non-functional requirements

- **NFR-1** Damaged redraws are pixel-identical to full redraws (GPU tests).
- **NFR-2** Slow-op logs never include file contents.

## Acceptance criteria

- [x] Cached 100-message workspace redraws in ~0.4 ms CPU (vs 7.7 ms rebuilt).
