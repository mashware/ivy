---
id: asp_usage-display-evidence-and-precision_cwr5r1
slug: usage-display-evidence-and-precision
name: >-
  Usage display must preserve the scope of uncertainty and distinguish tiny
  positive estimates from zero
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T17:15:56.649Z'
updated_at: '2026-11-30T17:15:56.649Z'
last_verified: '2026-11-30T17:15:56.649Z'
file_paths:
  - crates/app/src/usage/dashboard/history.rs
  - crates/app/src/usage/dashboard/tests.rs
  - crates/usage-core/src/claude_prices.json
symbols: []
content_hashes:
  crates/usage-core/src/claude_prices.json: 'sha256:cf24e63e64f90eb3496d38c212fda72428d4bb4aee71d897bb7dcbc6d7ad2dc9'
tags:
  - usage
  - accounting
  - testing
  - mutation
feature_id: feat_term-core_nx0g1r
---

## What it does

Range-wide missing history cannot identify which dated accounting rows are incomplete. Keep a range-wide coverage warning and derive row partiality only from row evidence; propagating the global flag invents certainty about where the missing data belongs. The row-provenance mutant in #282 compiled and failed painted historical-row witnesses.

A cost-format fixture containing only zero and a large amount cannot detect positive amounts rounded into zero. One Sonnet4.6 cache-read token is USD0.0000003; a fixed six-decimal formatter displayed USD0.000000. Complete and partial painted fixtures below half the display quantum distinguish this amount from measured zero. Restoring the fixed-six-decimal formatter compiled and failed. Preserve enough precision or a nonzero bound; do not imply a price of zero. Evidence: #282 review/rendered-output tests and compiled mutations, 2026-11-30.

## Where it lives

crates/app/src/usage/dashboard/history.rs: price and Daily partial labels; dashboard/tests.rs: positive_sub_microdollar_estimates_never_paint_as_measured_zero and range_coverage_does_not_invent_partial_historical_dates; usage-core/src/claude_prices.json: bundled Sonnet4.6 cache-read rate.
