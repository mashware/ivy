---
id: asp_conditional-wrapper-changes-click-identity_th8r58
slug: conditional-wrapper-changes-click-identity
name: Conditional egui wrappers can break a click across resize
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:14.205Z'
updated_at: '2026-11-30T10:32:43.127Z'
last_verified: '2026-11-30T10:32:43.127Z'
file_paths:
- crates/app/src/viewer/review.rs
symbols:
- right_column
- comment_click_survives_column_height_crossing_resize_threshold
content_hashes:
  crates/app/src/viewer/review.rs: sha256:40e50d9af6167a4fb522cbfd5768d44cd9a350a93dafad73fb47428d4a2ad7e3
tags:
- testing
- review
feature_id: feat_term-core_nx0g1r
---


## What it does

A conditional ScrollArea changes widget ancestry during a press/release when
responsive height crosses its threshold. Stable outer and row IDs alone did not
preserve the click: the measured press at 337 px and release at 387 px crossed a
360 px wrapper branch. Keep the wrapper tree stable; a frame-driven click
regression killed the original conditional wrapper.

## Where it lives

`crates/app/src/viewer/review.rs` (`right_column`; `comment_click_survives_column_height_crossing_resize_threshold`).
