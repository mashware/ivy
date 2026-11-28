---
id: asp_bounded-streaming-control-handoffs_ctg9gd
slug: bounded-streaming-control-handoffs
name: Transcript streaming must bypass both bounded control handoffs
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:00:26.526Z'
updated_at: '2026-11-28T22:00:26.526Z'
last_verified: '2026-11-28T22:00:26.526Z'
file_paths:
  - crates/app/src/chrome/gentle_task/transport.rs
  - crates/app/src/chrome/gentle_task/transport/wire.rs
  - crates/app/src/chrome/gentle_task/transport/process.rs
symbols: []
content_hashes: {}
tags:
  - gentle
  - streaming
  - backpressure
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

A display stream that bypasses only the supervisor-to-GUI queue can still block control traffic at the reader-to-supervisor queue. Coalesce display updates before both bounded handoffs; a second blocking display queue merely moves the stall. Saturate each boundary and test shutdown independently, because a successful ordinary stream does not prove control remains live.

## Where it lives

crates/app/src/chrome/gentle_task/transport.rs, transport/wire.rs and transport/process.rs.
