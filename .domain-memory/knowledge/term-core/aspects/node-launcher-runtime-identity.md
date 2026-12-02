---
id: asp_node-launcher-runtime-identity_3bhaat
slug: node-launcher-runtime-identity
name: Node launcher runtime identity
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-01T20:08:49.062Z'
updated_at: '2026-12-02T19:55:14.345Z'
last_verified: '2026-12-02T19:55:14.345Z'
file_paths:
  - crates/app/src/chrome/gentle.rs
  - crates/app/src/chrome/gentle_task/transport/process.rs
  - resources/agent-integrations/gentle/fixture.ts
  - resources/agent-integrations/gentle/transport.test.ts
symbols:
  - command
  - run
content_hashes:
  crates/app/src/chrome/gentle.rs: sha256:d50f5fd899f26fcbd432a8484c2e81176b459d19e4a486dc4aa9c662aad14a75
  crates/app/src/chrome/gentle_task/transport/process.rs: sha256:9cd2714b5c21050419a2432b7fd8fd4b228de605a0d99c478f52124682ff1b7a
  resources/agent-integrations/gentle/fixture.ts: sha256:aafe0aa3b5f03a91791fd5159c6aa3775825ba1e58982e1e499a6b92be258837
  resources/agent-integrations/gentle/transport.test.ts: sha256:ce744b640399dcc92d281dc69411ea4ca3c3bc6f4bb1d378600ee00e005f13f2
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

Original runtime evidence: crates/app/src/chrome/gentle.rs and crates/app/src/chrome/gentle_task/transport/process.rs; actual Volta version/execPath controls and repaired native RPC task/helper/continuation with process snapshots and Node absent from desktop PATH. Exact-child fixture evidence from #328: resources/agent-integrations/gentle/fixture.ts and transport.test.ts. This is fixture/process-identity knowledge, not a claim that every external helper override avoids PATH.
