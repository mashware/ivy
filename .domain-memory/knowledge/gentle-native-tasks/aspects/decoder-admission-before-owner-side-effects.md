---
id: asp_decoder-admission-before-owner-side-effects_2n8hks
slug: decoder-admission-before-owner-side-effects
name: Response admission must precede ownership side effects
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:25.067Z'
updated_at: '2026-11-28T22:02:25.067Z'
last_verified: '2026-11-28T22:02:25.067Z'
file_paths:
  - crates/app/src/chrome/gentle_task/transport/wire.rs
  - crates/app/src/chrome/gentle_task/transport/process.rs
symbols: []
content_hashes: {}
tags:
  - testing
  - review
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

A foreign or oversized response can retire the active owner if changed or session_switching fields are applied before rejection. Enforce size and exact pending request class before any semantic side effect; an integration that admits no owner-transition command must not treat arbitrary responses as ownership evidence. Pair the foreign-response negative witness with an admitted sequence-rewind event positive control.

## Where it lives

crates/app/src/chrome/gentle_task/transport/wire.rs, crates/app/src/chrome/gentle_task/transport/process.rs
