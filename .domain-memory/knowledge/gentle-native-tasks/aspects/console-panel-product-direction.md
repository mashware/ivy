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
updated_at: '2026-12-03T19:17:43.241709+00:00'
last_verified: '2026-12-03T19:17:43.241709+00:00'
file_paths:
- docs/05-roadmap.md
- docs/02-decisions.md
- docs/05-roadmap-historical.md
- docs/gentle-client-matrix.md
symbols: []
content_hashes:
  docs/05-roadmap.md: sha256:c0c59615855e59789ef1af27f87774004e2291049b4c19467a3987959a832171
  docs/02-decisions.md: sha256:3fbab6dd85403e58053766ee93667607829bcfc3e367ff10e617b2fe5eded034
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
  docs/gentle-client-matrix.md: sha256:3cb003668d07f8caa97e4cc5b3ff441db0b31d28f4ee4035559f1ea064cacab7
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

This direction preserves ordinary console input, questions and commands. The first proof in #325 establishes source and ownership only. Delivery #328 implements installed activation, ownership and lifecycle and updates the roadmap and decisions to the corrected direction. The separate conversation and its exclusive RPC/Board/review implementation were retired in the #324 delivery on 3 December 2026; ordinary-console input and its owner-panel adapter remain. Real Codex account feature acceptance was observed on 3 December 2026 in #334: Gentle Shell 5.1.0 / Pi 1.6.1 / Node 24.14.1 used the existing OAuth account through openai-codex/gpt-6.1-sol in an ordinary Ivy console on Linux X11/Xvfb to implement the Gentle theme. Native input, permission answers and task progress stayed with the same owning console and panel; explicit agent-end and 3/3 declared tasks established completion. Native macOS/Windows interaction remains unverified. This result is not a standalone Codex CLI run or a release authorization. The previous native-session evidence remains historical evidence and reusable protocol knowledge, not acceptance of the corrected product direction. The earlier adapter proof and historical native-session evidence are not substitutes for this real-account result; no release or account configuration changes were authorized.

## Where it lives

Epic https://github.com/mashware/ivy/issues/324 contains the corrected product outcome and removal scope; issue https://github.com/mashware/ivy/issues/325 and prototypes/gentle-tui/README.md describe the first proof. Delivery https://github.com/mashware/ivy/issues/328 updates docs/05-roadmap.md and docs/02-decisions.md for the production adapter. The real-account result and its client/platform limits are recorded in docs/gentle-client-matrix.md#real-codex-feature-acceptance and linked from the current roadmap.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.
