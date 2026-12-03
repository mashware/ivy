---
id: asp_console-panel-product-direction_jgg8qh
slug: console-panel-product-direction
name: Keep the full Gentle console as the working surface and project state into its
  existing Ivy panel
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-02T12:53:23.631Z'
updated_at: '2026-12-03T17:16:10.263192+00:00'
last_verified: '2026-12-03T17:16:10.263192+00:00'
file_paths:
- docs/05-roadmap.md
- docs/02-decisions.md
- docs/05-roadmap-historical.md
symbols: []
content_hashes:
  docs/05-roadmap.md: sha256:eb653c71b68b44d26e7e7e24eac66299446e74793d9b3285f92ce126cc139474
  docs/02-decisions.md: sha256:36358a103276f47511b988a4dbea4684b9fc367d2fa7abeed6246eb9bf8280f7
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- gentle
- product-direction
- console
- panel
- ownership
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

The owner superseded the separate native Gentle conversation direction in epic #324: keep the full Gentle TUI as the working surface and project producer-declared sidebar information into the originating console's existing Ivy information panel. The separate chat removes useful console interaction and does not provide the requested integration. Ivy's existing usage display remains the single Ivy surface for consumption.

This direction preserves ordinary console input, questions and commands. The first proof in #325 establishes source and ownership only. Delivery #328 implements installed activation, ownership and lifecycle and updates the roadmap and decisions to the corrected direction. The separate conversation and its exclusive RPC/Board/review implementation were retired in the #324 delivery on 3 December 2026; ordinary-console input and its owner-panel adapter remain. Real Codex account acceptance and native macOS/Windows acceptance remain later epic checks. The previous native-session evidence remains historical evidence and reusable protocol knowledge, not acceptance of the corrected product direction. Neither #328 nor the knowledge update establishes those later outcomes or authorizes a release.

## Where it lives

Epic https://github.com/mashware/ivy/issues/324 contains the corrected product outcome and removal scope; issue https://github.com/mashware/ivy/issues/325 and prototypes/gentle-tui/README.md describe the first proof. Delivery https://github.com/mashware/ivy/issues/328 updates docs/05-roadmap.md and docs/02-decisions.md for the production adapter. The owner approved the earlier four-entry knowledge consolidation with the feature PR preview on 2 December 2026. That earlier approval does not authorize this later retirement-maintenance proposal.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.
