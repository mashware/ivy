---
id: asp_egui-frame-allowance-fairness_fdeyfg
slug: egui-frame-allowance-fairness
name: Repeated egui passes must preserve both the frame allowance and fairness cursor
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:01:57.804Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- docs/05-roadmap-historical.md
symbols: []
content_hashes:
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- testing
- review
feature_id: feat_term-core_nx0g1r
---

## Scope after retirement

Reusable framework/fairness lesson from the standalone transcript graph retired on 3 December 2026 under #324. The former allowance and witnesses below are historical; this makes no claim about a current transcript cap, console pump budget or performance change.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.



## Historical lesson and evidence

egui can repeat UI work within one frame. Recreating a transcript byte allowance
each pass defeats a per-frame cap; advancing the rotation after exhaustion can
repeatedly put the same session first and starve another. Retain both allowance
and fairness cursor across passes. A regression needs two continuously
backlogged sessions, repeated passes and consecutive frames; a single backlog
cannot detect starvation.

## Former implementation (historical)

crates/app/src/chrome/gentle_task.rs,
crates/app/src/chrome/gentle_task/conversation_view/tests.rs
