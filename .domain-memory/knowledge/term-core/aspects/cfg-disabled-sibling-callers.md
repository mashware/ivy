---
id: asp_cfg-disabled-sibling-callers_w3yqn7
slug: cfg-disabled-sibling-callers
name: A helper extraction must inspect cfg-disabled sibling callers
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:03.246Z'
updated_at: '2026-11-28T22:02:03.246Z'
last_verified: '2026-11-28T22:02:03.246Z'
file_paths:
  - crates/app/src/chrome/gentle_task/transport/process/owned.rs
  - crates/app/src/chrome/gentle_task/transport/process/windows.rs
  - crates/app/src/chrome/gentle_task/transport/process.rs
symbols: []
content_hashes: {}
tags:
  - testing
  - review
feature_id: feat_term-core_nx0g1r
---
 ## What it does

Moving a helper can pass every Linux test while a Windows-only sibling retains
its old module path. Native Windows CI in PR 303 failed E0425 before tests ran.
Audit cfg-disabled callers after extraction and check both the explicit sibling
path and pub(super) visibility; platform-specific compilation is the witness.

## Where it lives

crates/app/src/chrome/gentle_task/transport/process/owned.rs,
crates/app/src/chrome/gentle_task/transport/process/windows.rs,
crates/app/src/chrome/gentle_task/transport/process.rs
