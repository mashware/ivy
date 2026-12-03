---
id: asp_node-launcher-runtime-identity_3bhaat
slug: node-launcher-runtime-identity
name: Node launcher runtime identity
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-01T20:08:49.062Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- crates/app/src/chrome/gentle.rs
- resources/agent-integrations/gentle/fixture.ts
- resources/agent-integrations/gentle/transport.test.ts
- docs/05-roadmap-historical.md
symbols:
- command
content_hashes:
  crates/app/src/chrome/gentle.rs: sha256:d50f5fd899f26fcbd432a8484c2e81176b459d19e4a486dc4aa9c662aad14a75
  resources/agent-integrations/gentle/fixture.ts: sha256:aafe0aa3b5f03a91791fd5159c6aa3775825ba1e58982e1e499a6b92be258837
  resources/agent-integrations/gentle/transport.test.ts: sha256:ce744b640399dcc92d281dc69411ea4ca3c3bc6f4bb1d378600ee00e005f13f2
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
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

A portable /usr/bin/env node fixture may invoke Volta's dispatcher, which forks the real Node process; killing only the returned Child then leaves the stubborn interpreter holding stdout. Exact-child process tests must launch the actual runtime inode without PATH dispatch. A shebang with a dynamic interpreter pathname fails when that pathname contains spaces, so the final owned fixture uses a fixed shell and quoted exec of process.execPath and its copied script. Spaces, apostrophes, shell metacharacters and observed child exit are tested through actual pipes.

## Where it lives

Current runtime construction: crates/app/src/chrome/gentle.rs — command preserves the selected interpreter's invocation identity under D131. Current exact-child fixture evidence from #328: resources/agent-integrations/gentle/fixture.ts and transport.test.ts preserve real runtime identity through quoted exec and observe exit through actual pipes.

Historical runtime evidence included the removed crates/app/src/chrome/gentle_task/transport/process.rs: actual Volta version/execPath controls and repaired RPC task/helper/continuation with process snapshots and Node absent from desktop PATH. That consumer was retired under #324 on 3 December 2026. This is fixture/process-identity knowledge, not a claim that every external helper override avoids PATH.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.
