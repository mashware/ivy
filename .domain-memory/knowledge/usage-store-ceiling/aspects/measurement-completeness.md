---
id: asp_measurement-completeness_gzwp2z
slug: measurement-completeness
name: A persisted successful benchmark verdict requires every expected unique case
  before it is written
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T14:55:45.578Z'
updated_at: '2026-11-30T14:55:45.578Z'
last_verified: '2026-11-30T14:55:45.578Z'
file_paths:
- scripts/measure-usage-queries.py
- scripts/tests/test_measure_usage_queries.py
- crates/usage-core/src/collector/query_ceiling.rs
symbols: []
content_hashes:
  scripts/measure-usage-queries.py: sha256:e043d1cb1c78140ff0f06caf037ab87523b41b9901aea7d3bfd12e83ce0c444d
  scripts/tests/test_measure_usage_queries.py: sha256:2c525e38f5945f6d4f93301b4616d7e49e2c0c127fcaf23bbb671626314f96e3
  crates/usage-core/src/collector/query_ceiling.rs: sha256:87ded10347ddd24d42ff1eb323138b4085a0702f2a2fcff1845381d256fecab6
tags:
- measurement
- usage
- testing
feature_id: feat_usage-store-ceiling_wv1bbd
---

## What it does

A successful child exit is insufficient evidence of a completed benchmark. The #291 launcher originally persisted passed:true and only afterward checked its sample count; zero or forty-one samples could leave a successful JSONL verdict even though the launcher then raised. Forty-two outputs could also hide a duplicate replacing a missing case, or a diagnostic could report the wrong case.

Compute the final verdict from exit status, expected count and the exact unique cache/operation/range/repetition set before persisting it. Witness the saved JSONL through the launcher's real main entry point with successful but incomplete, duplicate and mismatched child output. Retain explicit failed and invalid runs; a later exception or successful sample cannot retract or replace their evidence.

The Linux ceiling guard uses fresh processes/private pagers and mincore-verified owned-file OS-cold or OS-warm state. It does not reset storage-device caches. Rust builds invalidate timing admission; sampled host IO/CPU activity can also prevent a machine-at-rest claim. Keep independently obtained controlled-run evidence separate from local diagnostics.

## Where it lives

scripts/measure-usage-queries.py: persisted case coverage/verdict; scripts/tests/test_measure_usage_queries.py: saved-evidence witnesses; collector/query_ceiling.rs: exact 42-case production calculation and cache preparation. Evidence: four old-launcher failures reproduced and corrected in #291, 2026-11-30.
