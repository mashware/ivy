---
id: asp_worker-snapshot-observation-time_j7gh56
slug: worker-snapshot-observation-time
name: Snapshot observation time belongs to the background read
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:19.260Z'
updated_at: '2026-11-28T22:02:19.260Z'
last_verified: '2026-11-28T22:02:19.260Z'
file_paths:
  - crates/app/src/viewer/native/local.rs
  - crates/app/src/viewer/load.rs
symbols: []
content_hashes:
  crates/app/src/viewer/load.rs: 'sha256:5f2b6648e1733b5bb3cf58cbf57c58532768dea8556690bdc14a60b3f31f3f94'
tags:
  - testing
  - review
feature_id: feat_term-core_nx0g1r
---
 ## What it does

A completed background file read may wait while its view is hidden. Assigning
the timestamp on GUI consumption falsely makes old bytes appear fresh, including
in forwarded feedback. Capture observation time and fingerprint alongside
content in the worker result. Test delayed consumption after the read completes
for both text and images.

## Where it lives

crates/app/src/viewer/native/local.rs, crates/app/src/viewer/load.rs
