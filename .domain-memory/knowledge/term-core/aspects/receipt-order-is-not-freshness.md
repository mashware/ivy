---
id: asp_receipt-order-is-not-freshness_90edd5
slug: receipt-order-is-not-freshness
name: Freshness timestamps cannot order independent same-second publications
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T17:39:40.372Z'
updated_at: '2026-11-30T10:31:40.486Z'
last_verified: '2026-11-30T10:31:40.486Z'
file_paths:
- crates/app/src/usage/quota_broker.rs
- crates/app/src/usage/quota_view.rs
- crates/app/src/usage/quota_broker/tests.rs
symbols:
- chip_source
content_hashes:
  crates/app/src/usage/quota_broker.rs: sha256:7baab46410a8820b922cc63776c1d960b63a054ea63e5bbe3eb18b2f767aec7f
  crates/app/src/usage/quota_view.rs: sha256:682d077bceb379843c4f05c59ed03e535142d3cfc09a95bedafa703993206d97
  crates/app/src/usage/quota_broker/tests.rs: sha256:890a8241a7ebc8374b6819bc4b54c93c094c55d4a56ea076aecf376ee1903096
tags:
- ordering
- freshness
- concurrency
- timestamps
feature_id: feat_term-core_nx0g1r
---


## What it does

A freshness timestamp and a publication order answer different questions. Whole epoch seconds
can date a reading but cannot select the latest independent producer when two readings arrive in
the same second: max_by_key over installation order chooses its last tied element. The observed
A/B reducer selected B=22 after a later A=88 at second 100; advancing A to 101 changed the
result, exposing the tie. Use a strict shared receipt sequence for source selection while
retaining epoch timestamps for freshness and display. Read the sequence and snapshot
consistently under the same owner lock. Expiry and termination are state changes, not new
producer receipts, so they must not renew receipt order or freshness; repeated fresh same-launch
snapshots retain their existing wake coalescing.

## Where it lives

crates/app/src/usage/quota_broker.rs (Model publication and Wake receipt sequence);
crates/app/src/usage/quota_view.rs (chip_source); crates/app/src/usage/quota_broker/tests.rs.
Verified 2026-11-28 with same-second latest-source and expiry controls plus mutations restoring
timestamp-only selection or renewed expiry order.
