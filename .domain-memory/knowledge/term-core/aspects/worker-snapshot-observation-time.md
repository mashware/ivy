---
id: asp_worker-snapshot-observation-time_j7gh56
slug: worker-snapshot-observation-time
name: Snapshot observation time belongs to the background read
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:19.260Z'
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

Reusable background-read lesson from the native review wrapper retired on 3 December 2026 under #324. Its snapshot-specific observation/fingerprint contract and witnesses below are historical. The surviving generic loader does not establish that contract and is not registered as its live implementation.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

A completed background file read may wait while its view is hidden. Assigning
the timestamp on GUI consumption falsely makes old bytes appear fresh, including
in forwarded feedback. Capture observation time and fingerprint alongside
content in the worker result. Test delayed consumption after the read completes
for both text and images.

## Former implementation (historical)

crates/app/src/viewer/native/local.rs, crates/app/src/viewer/load.rs
