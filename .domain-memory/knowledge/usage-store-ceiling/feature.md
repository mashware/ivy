---
id: feat_usage-store-ceiling_wv1bbd
slug: usage-store-ceiling
name: 'The usage store''s page ceiling must be sized from the bytes a real event takes:
  a guessed 192 MiB stopped a real Claude history at a sixth of the event ceiling'
type: feature
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-27T15:47:15.578Z'
updated_at: '2026-11-30T14:54:39.585Z'
last_verified: '2026-11-30T14:54:39.585Z'
file_paths:
- crates/usage-core/src/ledger.rs
- crates/usage-core/src/ledger_tests.rs
- crates/usage-core/examples/measure_usage.rs
- crates/usage-core/src/collector/summary.rs
- scripts/measure-usage-queries.py
symbols:
- MAX_PAGES
- MAX_EVENTS
- QUERY_TIME
- Ledger::visit
- summary::read
content_hashes:
  crates/usage-core/src/ledger.rs: sha256:2d1ddab041d609f72f6391d86ecd2daad533babbab0f236003bdc631a4c8b1c2
  crates/usage-core/src/ledger_tests.rs: sha256:ba1b12dbf984eb5ccd3a8e584e60103c95442699d5133f89655a2b7358af039e
  crates/usage-core/examples/measure_usage.rs: sha256:f55b8aa1d2857f5e5118f9f1e885f477c4a662546f79e3a7c8b7713fb9be3f24
  crates/usage-core/src/collector/summary.rs: sha256:a10a8a8ab743207790c5cfd0192f94b7529f616a0dfa13840143911d2a27aebb
  scripts/measure-usage-queries.py: sha256:e043d1cb1c78140ff0f06caf037ab87523b41b9901aea7d3bfd12e83ce0c444d
tags:
- usage
- sqlite
- measurement
relations:
  depends_on: []
  triggers: []
  related_to: []
---

## What it does

A real Claude Code event costs about 1.19 KB of SQLite pages in the usage ledger, with two
observations per event on average: 169 223 events filled exactly 49 152 pages of 4 KiB, and a
full 9.7 GB history of 360 671 events took 102 496 pages (~400 MiB).

The 192 MiB ceiling shipped with the first usage delivery was set without measuring an event. It
fired at a sixth of the one-million-event ceiling, before a first success time was recorded, and
the window then looked empty (#281, D127 amended: 1.25 GiB).

The synthetic witness `examples/measure_usage.rs` fills its gigabyte with user records that carry
no usage, so it cannot size the store. Any change to the schema, an index or either ceiling must
be checked against bytes per real event; `page_ceiling_fits_the_event_ceiling_at_the_bytes_an_event_takes`
ties the two ceilings at the measured 1 190 bytes. The realistic #291 witness below establishes that the former two-second query budget fails near one million events.

Evidence: probe through the public Service and sqlite counts over the reporter's real store,
2026-11-27.

## Frozen query trials (#291, 2026-11-30)
At base `0fb561c7`, one million canonical events and two million observations used 1,199.39 bytes/event.
Three cold full-summary processes per 7/30/90/365-day range and three warm annual calculations expired
at two seconds. Both ordered passes and callbacks share the deadline, so SQL-only or monthly timing
cannot establish annual acceptance. Preserving both SQL orders while forcing scans produced temporary
sorts, 98.2 MiB peak RSS and 4.382–9.429 s yearly cold completion in a scratch ten-second trial.

The single-pass candidate `06813f0a` uses bounded model aggregation, a twenty-second deadline and an
independent fifteen-second / 64 MiB guard. Its complete 42-case local matrix still failed two cold
seven-day samples (15.62 s and Deadline); warm annual calculation was 0.433–0.468 s with about 10 MiB
Day RSS. These are trial evidence, not cold acceptance. Later native host admission rejected CPU and
storage activity without starting another reader; background writes and file-page waits do not prove
the earlier cause.

The one-million-key ceiling is not a physical-version or source-row bound; the page ceiling and
deadline bound those reads. Comparison and title-bar reads may run sequentially with separate budgets,
nominally holding the lifecycle guard for forty seconds; IO and unread replies can extend that.
Retain Clear and cancellation witnesses and every failed or invalid trial.

An independent Ubuntu runner subsequently passed all 42 prescribed cases (CI run 46445010744,
PR #311): maximum 4.389 s and 16,160 KiB peak RSS. Yearly Day completed in 4.040–4.070 s with
cold OS pages and 0.869–0.878 s warm. All totals, cache residency, compiled input and executable
identities were verified. This closes acceptance for the calibrated Linux fixture; it does not
establish every physical-version/NULL distribution, native platform timing or immunity to
arbitrary storage contention. The earlier failed and invalid trials remain valid evidence.

## Where it lives

crates/usage-core/src/ledger.rs (MAX_PAGES, MAX_EVENTS, QUERY_TIME); crates/usage-core/src/ledger_tests.rs; crates/usage-core/examples/measure_usage.rs; collector/summary.rs (full callbacks); scripts/measure-usage-queries.py (normalized synthetic guard and evidence).
