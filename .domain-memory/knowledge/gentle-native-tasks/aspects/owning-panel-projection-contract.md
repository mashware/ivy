---
id: asp_owning-panel-projection-contract_zvb86h
slug: owning-panel-projection-contract
name: >-
  Populated Gentle state must survive the private receiver, Unicode and question
  budgets
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-02T19:54:56.508Z'
updated_at: '2026-12-02T19:54:56.508Z'
last_verified: '2026-12-02T19:54:56.508Z'
file_paths:
  - resources/agent-integrations/gentle/projection.ts
  - resources/agent-integrations/gentle/projection.test.ts
  - resources/agent-integrations/gentle/transport.ts
  - resources/agent-integrations/gentle/transport.test.ts
  - crates/panel-control/src/gentle.rs
symbols: []
content_hashes:
  resources/agent-integrations/gentle/projection.ts: sha256:aa29d696f67a25ea0b6b2ce42ad9004a59ffe0c62773f21f93b1fdc20e320a1e
  resources/agent-integrations/gentle/projection.test.ts: sha256:3c152eaef7cf74ab5cbc0444b37ed0c9214b34686f80b673dae586e685fcd4f5
  resources/agent-integrations/gentle/transport.ts: sha256:38d882f276f9c6726e2c0abb1f515a8a635d02777e2a10236374de7379e516d3
  resources/agent-integrations/gentle/transport.test.ts: sha256:ce744b640399dcc92d281dc69411ea4ca3c3bc6f4bb1d378600ee00e005f13f2
  crates/panel-control/src/gentle.rs: sha256:5c0e721f85cbc8ee796ad5d16449cfb81feb77bfe0727e6f8aca27e1b149ea80
tags:
  - gentle
  - panel
  - unicode
  - bounds
  - testing
  - validation
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

An empty installed snapshot cannot prove producer/receiver compatibility: populated Gentle sections initially emitted the generic panel's indent field, which the narrower private receiver rejects. Exercise real populated tasks, helpers and questions and assert the receiving line allowlist independently.

Gentle Shell 5.1.0 truncates some titles with UTF-16 slicing and can expose a lone surrogate. JavaScript JSON serialization escapes it, but Rust's strict JSON decoding rejects it. Normalize to well-formed Unicode before clipping and serialization; an emoji crossing the upstream title boundary is the useful witness.

Upstream-supported task/helper lists can consume the whole line or byte budget before a pending question. Allocate question, options and answer-in-console hint before routine lists, and assert visible content at actual producer limits. Wait attention alone is not proof that the question is visible.

Decoded helper replies need primitive-type checks before token/enum validation: RegExp.test or String(value) can accept one-element arrays. Four actual-pipe mutants rejected array credentials/reasons only after primitive admission.

## Where it lives

Evidence from #328: populated installed Linux journey; projection tests including private-line, lone-surrogate and row/byte priority mutants; actual-pipe transport primitive-reply tests. See resources/agent-integrations/gentle/projection.ts, projection.test.ts, transport.ts and transport.test.ts; crates/panel-control/src/gentle.rs holds the narrower receiver. Bounded installed-client receipts are under prototypes/gentle-panel-adapter/evidence/.
