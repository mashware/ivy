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
updated_at: '2026-12-02T12:53:23.631Z'
last_verified: '2026-12-02T12:53:23.631Z'
file_paths:
- docs/05-roadmap.md
- docs/02-decisions.md
symbols: []
content_hashes:
  docs/05-roadmap.md: sha256:6156b7ceeceaf674f1c3dc34a635e776870371a90963a0a828a83073ad11e5c0
  docs/02-decisions.md: sha256:f30a586ed82daf576161c39721a1c15322edaa7cb618b480d9634c65f125b75e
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

This direction preserves ordinary console input, questions and commands. The first proof in #325 establishes source and ownership only; production activation, lifecycle handling and removal of the rejected conversation path are later epic work. The previous native-session evidence remains historical evidence and reusable protocol knowledge, not acceptance of the corrected product direction. The owner approved publication of this finding with the proof PR on 2 December 2026.

## Where it lives

Epic https://github.com/mashware/ivy/issues/324 contains the corrected product outcome and removal scope; issue https://github.com/mashware/ivy/issues/325 and prototypes/gentle-tui/README.md describe the first proof. docs/05-roadmap.md and docs/02-decisions.md still describe the earlier direction at proof publication; update them with the production/removal work rather than treating that prose as the current acceptance target.
