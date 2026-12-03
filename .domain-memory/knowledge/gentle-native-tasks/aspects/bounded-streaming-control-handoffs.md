---
id: asp_bounded-streaming-control-handoffs_ctg9gd
slug: bounded-streaming-control-handoffs
name: Transcript streaming must bypass both bounded control handoffs
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:00:26.526Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- docs/05-roadmap-historical.md
symbols: []
content_hashes:
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- gentle
- streaming
- backpressure
feature_id: feat_gentle-native-tasks_1hj07x
---

## Scope after retirement

Reusable concurrency lesson from the standalone RPC transcript graph, retired on 3 December 2026 under #324. The two handoffs and their saturation evidence below are historical; they do not assert that the current installed adapter has those queues or bounds.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

A display stream that bypasses only the supervisor-to-GUI queue can still block
control traffic at the reader-to-supervisor queue. Coalesce display updates
before both bounded handoffs; a second blocking display queue merely moves the
stall. Saturate each boundary and test shutdown independently, because a
successful ordinary stream does not prove control remains live.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/transport.rs, transport/wire.rs and
transport/process.rs.
