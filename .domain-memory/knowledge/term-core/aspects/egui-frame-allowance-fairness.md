---
id: asp_egui-frame-allowance-fairness_fdeyfg
slug: egui-frame-allowance-fairness
name: >-
  Repeated egui passes must preserve both the frame allowance and fairness
  cursor
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:01:57.804Z'
updated_at: '2026-11-28T22:01:57.804Z'
last_verified: '2026-11-28T22:01:57.804Z'
file_paths:
  - crates/app/src/chrome/gentle_task.rs
  - crates/app/src/chrome/gentle_task/conversation_view/tests.rs
symbols: []
content_hashes: {}
tags:
  - testing
  - review
feature_id: feat_term-core_nx0g1r
---
 ## What it does

egui can repeat UI work within one frame. Recreating a transcript byte allowance
each pass defeats a per-frame cap; advancing the rotation after exhaustion can
repeatedly put the same session first and starve another. Retain both allowance
and fairness cursor across passes. A regression needs two continuously
backlogged sessions, repeated passes and consecutive frames; a single backlog
cannot detect starvation.

## Where it lives

crates/app/src/chrome/gentle_task.rs,
crates/app/src/chrome/gentle_task/conversation_view/tests.rs
