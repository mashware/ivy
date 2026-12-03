---
id: asp_snapshot-text-contract-units_2j0qr2
slug: snapshot-text-contract-units
name: Gentle text limits use UTF-16 units rather than UTF-8 bytes
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:01:52.872Z'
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
feature_id: feat_gentle-native-tasks_1hj07x
---

## Scope after retirement

Reusable Gentle 5.1.0 protocol-unit observation with historical decoder evidence. The native snapshot receiver and probe below were retired on 3 December 2026 under #324. Its admission/display limits are not transferred to the current installed projection.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

Gentle 5.1.0 clips task text in UTF-16 units. A valid 500-character CJK title
can occupy 1500 UTF-8 bytes, so a receiver's display byte budget must not
invalidate the whole snapshot. Separate protocol admission from explicitly
marked display clipping; the native snapshot-text probe produced this title.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/transport/snapshot.rs
