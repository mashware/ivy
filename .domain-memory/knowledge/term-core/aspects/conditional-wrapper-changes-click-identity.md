---
id: asp_conditional-wrapper-changes-click-identity_th8r58
slug: conditional-wrapper-changes-click-identity
name: Conditional egui wrappers can break a click across resize
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:14.205Z'
updated_at: '2026-11-28T22:02:14.205Z'
last_verified: '2026-11-28T22:02:14.205Z'
file_paths:
  - crates/app/src/viewer/review.rs
  - crates/app/src/chrome/gentle_task/conversation_view/tests.rs
symbols: []
content_hashes:
  crates/app/src/viewer/review.rs: 'sha256:b7decb2c913db0963f2290a7b8cf75abd78dd7f9844a2c2e0a63ab872c64bfdf'
tags:
  - testing
  - review
feature_id: feat_term-core_nx0g1r
---

## What it does

A conditional ScrollArea changes widget ancestry during a press/release when responsive height crosses its threshold. Stable outer and row IDs alone did not preserve the click: the measured press at 337 px and release at 387 px crossed a 360 px wrapper branch. Keep the wrapper tree stable; a frame-driven click regression killed the original conditional wrapper.

## Where it lives

crates/app/src/viewer/review.rs, crates/app/src/chrome/gentle_task/conversation_view/tests.rs
