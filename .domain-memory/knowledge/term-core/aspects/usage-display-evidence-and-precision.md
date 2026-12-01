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
updated_at: '2026-12-01T18:33:11.006Z'
last_verified: '2026-12-01T18:33:11.006Z'
file_paths:
  - crates/app/src/usage/dashboard/fidelity_tests.rs
  - crates/app/src/usage/dashboard/history.rs
  - crates/app/src/usage/dashboard/history/tables.rs
  - crates/app/src/usage/dashboard/tests.rs
  - crates/usage-core/src/claude_prices.json
symbols: []
content_hashes:
  crates/app/src/usage/dashboard/fidelity_tests.rs: sha256:2b6cae319df7ab51e7c6c9e961230f8cb39bd47715c8e583ca743c987d217483
  crates/app/src/usage/dashboard/history.rs: sha256:fd39ee7510ae1001aaa5f6daf29428aca84a4b2daa019c263c55ec27cd86f4ec
  crates/app/src/usage/dashboard/history/tables.rs: sha256:76127d85c0832b5208de74aa8059776db4e5f7c7118e048be5f6299167dec661
  crates/app/src/usage/dashboard/tests.rs: sha256:b0d24476ecae664f150a15261aff709058f66b585035ec878689fdc0846c5e78
  crates/usage-core/src/claude_prices.json: sha256:cf24e63e64f90eb3496d38c212fda72428d4bb4aee71d897bb7dcbc6d7ad2dc9
tags:
  - accounting
  - mutation
  - testing
  - usage
  - visual-fidelity
feature_id: feat_term-core_nx0g1r
---

## What it does

Range-wide missing history cannot identify which dated accounting rows are incomplete. Keep a range-wide coverage warning and derive row partiality only from row evidence; propagating the global flag invents certainty about where the missing data belongs. The row-provenance mutant in #282 compiled and failed painted historical-row witnesses.

A cost-format fixture containing only zero and a large amount cannot detect positive amounts rounded into zero. One Sonnet4.6 cache-read token is USD0.0000003; a fixed six-decimal formatter displayed USD0.000000. Complete and partial painted fixtures below half the display quantum distinguish this amount from measured zero. Restoring the fixed-six-decimal formatter compiled and failed. Preserve enough precision or a nonzero bound; do not imply a price of zero. Evidence: #282 review/rendered-output tests and compiled mutations, 2026-11-30.

Partial compact amounts are lower bounds: nearest rounding can make the displayed minimum exceed the evidence. In visual-fidelity review, 1999 tokens painted as >=2.00K and USD2.395 as >=2.40; truncate partial displays instead. Painted boundary witnesses rejected compiled rounding mutants. Test the abbreviated KPI as well as exact tables, and preserve complete tiny positive estimates separately from zero. Evidence: visual-fidelity review and compiled mutations, 2026-12-01.

## Where it lives

crates/app/src/usage/dashboard/history.rs: price and Daily partial labels; dashboard/tests.rs: positive_sub_microdollar_estimates_never_paint_as_measured_zero and range_coverage_does_not_invent_partial_historical_dates; usage-core/src/claude_prices.json: bundled Sonnet4.6 cache-read rate.

Visual-fidelity evidence: crates/app/src/usage/dashboard/fidelity_tests.rs, crates/app/src/usage/dashboard/history/tables.rs
