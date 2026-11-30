---
id: asp_bounded-model-provenance_ypwmx0
slug: bounded-model-provenance
name: Unordered model eviction must preserve partial and overflow provenance, not
  only numeric totals
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T14:55:39.079Z'
updated_at: '2026-11-30T14:55:39.079Z'
last_verified: '2026-11-30T14:55:39.079Z'
file_paths:
- crates/usage-core/src/collector/summary.rs
- crates/usage-core/src/collector/summary_model_tests.rs
- crates/usage-core/src/pricing.rs
- crates/usage-core/src/pricing_merge_tests.rs
- crates/usage-core/src/claude.rs
- crates/usage-core/src/codex.rs
symbols:
- Models
- Accumulator::merge
- EstimateTotal::merge
- model_binding
content_hashes:
  crates/usage-core/src/collector/summary.rs: sha256:a10a8a8ab743207790c5cfd0192f94b7529f616a0dfa13840143911d2a27aebb
  crates/usage-core/src/collector/summary_model_tests.rs: sha256:9c1e0ce49c5f206c65b90189fb01ae0830c245aea877d85eeb1af1e08495ff90
  crates/usage-core/src/pricing.rs: sha256:59ec6ddb6f5ebab0131bd1b70f8fcc9b43d9a57fde414765fcffd171cc791ddd
  crates/usage-core/src/pricing_merge_tests.rs: sha256:c4b0c89d9556c4dca88299003b108bcdc9e36503268bd3529830e9346700c892
  crates/usage-core/src/claude.rs: sha256:f456c20e2a80f818607aa2ae203ae09474dd868db2b7e1c134748d84e34c86eb
  crates/usage-core/src/codex.rs: sha256:d0c2b34d4736825a0fbe97b6ffcb59976d667f342704f217f0531d3fa9d195de
tags:
- usage
- accounting
- testing
feature_id: feat_usage-store-ceiling_wv1bbd
---

## What it does

At frozen base 0fb561c7, persisted model labels are normalized: Claude keeps 21 bundled catalog labels and Codex six allowlisted labels, with other identities becoming NULL. Raw identity hashes are not summary grouping labels. Arbitrary imported model strings therefore do not justify a new cardinality defense; preserve the existing fifty-key reader guarantee and label direct-ledger boundary fixtures honestly.

An unordered selector keeps the fifty smallest raw nullable keys per provider. NULL sorts first and differs from the literal display label Unknown model. A later smaller key can evict an accumulated group; its counts, known/partial flags and unfinished price state must merge into the remainder. The retained maximum only decreases, so an evicted key cannot later regain eligibility.

Numeric conservation alone missed a partial-flag omission: a mutant initially survived until an evicted conflicting-model witness asserted the resulting remainder was partial. Finished Unavailable prices also conflate missing prices with overflow; merging unfinished integer estimates preserves sticky overflow and priced zero. Tests cover zero plus unknown, overflow from either side, newly overflowing merges and exact integers above 2^53.

## Where it lives

collector/summary.rs: Models and Accumulator; pricing.rs: EstimateTotal; summary_model_tests.rs and pricing_merge_tests.rs: independent boundary/provenance witnesses. claude.rs and codex.rs: persisted-label normalization. Evidence: #291 model/price tests and six compiling mutations, 2026-11-30.
