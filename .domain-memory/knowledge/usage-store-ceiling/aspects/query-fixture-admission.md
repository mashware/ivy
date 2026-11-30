---
id: asp_query-fixture-admission_ct0r8y
slug: query-fixture-admission
name: A private cache leaf inside a group-writable repository does not reach the public
  usage reader
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T14:55:33.046Z'
updated_at: '2026-11-30T14:55:33.046Z'
last_verified: '2026-11-30T14:55:33.046Z'
file_paths:
- crates/usage-core/src/confined.rs
- crates/usage-core/src/control.rs
- crates/usage-core/src/collector.rs
- crates/usage-core/src/collector/query_fixture.rs
symbols:
- open_absolute
- Control::ready
- Service::new
content_hashes:
  crates/usage-core/src/confined.rs: sha256:582e57d350a1054794b627c03f16bd26b64c320a7dd0504971953acb73a76489
  crates/usage-core/src/control.rs: sha256:fe487be2af91a4320491e13e40e1601e5017d39c684755232b757ee60e1c8a68
  crates/usage-core/src/collector.rs: sha256:31816ae90abf1a3f34838913001b95e507269b08a5dfea00b6be79f5aa4f714a
  crates/usage-core/src/collector/query_fixture.rs: sha256:619d61564cfd1001d153e7ea82c97746fa652b019f0c90d5fef3e97e7406041a
tags:
- usage
- privacy
- measurement
feature_id: feat_usage-store-ceiling_wv1bbd
---

## What it does

A synthetic retained-store cache under a group-writable repository path is rejected before its SQL query, even when the cache leaf is 0700: confined::open_absolute validates every ancestor. In the #291 probe, the public Service returned Error for this setup, not Deadline. Weakening user directory permissions would defeat the admission boundary.

Measure the actual frozen summary/ledger calculation directly, or place the cache under an entirely safe ancestor chain. Direct normalized-row seeding establishes reader cost and bytes per event; it does not establish importer or public-Service startup behavior. Cross-process Clear and generation fencing need separate public-Service fixtures under safe temporary directories. The #291 lifecycle source record also needed its terminating JSONL newline: an unterminated valid JSON object was correctly treated as a partial record and yielded no accepted tokens.

## Where it lives

confined.rs: open_absolute and ancestor checks; control.rs: Control::ready; collector.rs: Service entry point; collector/query_fixture.rs: explicit synthetic seed; collector/query_lifecycle_tests.rs: independent Service/Clear witness. Evidence: #291 synthetic setup and lifecycle experiments, 2026-11-30.
