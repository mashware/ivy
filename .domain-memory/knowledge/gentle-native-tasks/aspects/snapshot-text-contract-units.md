---
id: asp_snapshot-text-contract-units_2j0qr2
slug: snapshot-text-contract-units
name: Gentle text limits use UTF-16 units rather than UTF-8 bytes
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:01:52.872Z'
updated_at: '2026-11-28T22:01:52.872Z'
last_verified: '2026-11-28T22:01:52.872Z'
file_paths:
  - crates/app/src/chrome/gentle_task/transport/snapshot.rs
symbols: []
content_hashes: {}
tags:
  - testing
  - review
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

Gentle 5.1.0 clips task text in UTF-16 units. A valid 500-character CJK title can occupy 1500 UTF-8 bytes, so a receiver's display byte budget must not invalidate the whole snapshot. Separate protocol admission from explicitly marked display clipping; the native snapshot-text probe produced this title.

## Where it lives

crates/app/src/chrome/gentle_task/transport/snapshot.rs
