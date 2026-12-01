---
id: asp_node-launcher-runtime-identity_3bhaat
slug: node-launcher-runtime-identity
name: Node launcher runtime identity
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-01T20:08:49.062Z'
updated_at: '2026-12-01T20:08:49.062Z'
last_verified: '2026-12-01T20:08:49.062Z'
file_paths:
  - crates/app/src/chrome/gentle.rs
  - crates/app/src/chrome/gentle_task/transport/process.rs
symbols:
  - command
  - run
content_hashes:
  crates/app/src/chrome/gentle.rs: sha256:2d3c4b5a17a35689f770133217e3cdd7b074eb9c97153315a1229122d0988d92
  crates/app/src/chrome/gentle_task/transport/process.rs: sha256:9cd2714b5c21050419a2432b7fd8fd4b228de605a0d99c478f52124682ff1b7a
tags:
  - gentle
  - node
  - volta
  - runtime
  - testing
feature_id: feat_term-core_nx0g1r
---

## What it does

Volta dispatch depends on the original node invocation name, so canonicalizing the shim path can change its behavior. Normal installed Pi/helper children preserve the parent runtime through process.execPath and an adjacent CLI entry, allowing absolute Node launch without rewriting PATH. Explicit helper overrides and missing adjacent entries can still fall back to PATH and are outside this bounded claim.

## Where it lives

crates/app/src/chrome/gentle.rs and crates/app/src/chrome/gentle_task/transport/process.rs.
Evidence: actual Volta version/execPath controls and repaired nativeRPC task/helper/continuation with process snapshots and Node absent from desktop PATH.
