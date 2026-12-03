---
id: asp_decoder-admission-before-owner-side-effects_2n8hks
slug: decoder-admission-before-owner-side-effects
name: Response admission must precede ownership side effects
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:25.067Z'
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

Reusable response-admission lesson from the private RPC decoder retired on 3 December 2026 under #324. Request classes, switching fields and sequence-rewind witnesses below describe that historical receiver; they are not the current installed owner's decoder.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

A foreign or oversized response can retire the active owner if changed or
session_switching fields are applied before rejection. Enforce size and exact
pending request class before any semantic side effect; an integration that
admits no owner-transition command must not treat arbitrary responses as
ownership evidence. Pair the foreign-response negative witness with an admitted
sequence-rewind event positive control.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/transport/wire.rs,
crates/app/src/chrome/gentle_task/transport/process.rs
