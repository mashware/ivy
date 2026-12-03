---
id: asp_cfg-disabled-sibling-callers_w3yqn7
slug: cfg-disabled-sibling-callers
name: A helper extraction must inspect cfg-disabled sibling callers
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:03.246Z'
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

Reusable cross-platform extraction lesson from the standalone process graph retired on 3 December 2026 under #324. PR #303 and the former Windows failure below are historical evidence; no unrelated current Windows module is substituted.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

Moving a helper can pass every Linux test while a Windows-only sibling retains
its old module path. Native Windows CI in PR 303 failed E0425 before tests ran.
Audit cfg-disabled callers after extraction and check both the explicit sibling
path and pub(super) visibility; platform-specific compilation is the witness.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/transport/process/owned.rs,
crates/app/src/chrome/gentle_task/transport/process/windows.rs,
crates/app/src/chrome/gentle_task/transport/process.rs
