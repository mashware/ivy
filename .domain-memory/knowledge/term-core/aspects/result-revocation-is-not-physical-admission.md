---
id: asp_result-revocation-is-not-physical-admission_v86k7x
slug: result-revocation-is-not-physical-admission
name: Result revocation and physical single-flight admission have separate lifetimes
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T23:05:06.858Z'
updated_at: '2026-11-30T10:32:55.171Z'
last_verified: '2026-11-30T10:32:55.171Z'
file_paths:
- crates/app/src/usage/oauth/feed.rs
symbols:
- Feed
- Pending
- revoked_physical_read_drains_before_reenable_can_start_another
content_hashes:
  crates/app/src/usage/oauth/feed.rs: sha256:28c27822a30654c528eb8e7e6aa9bd567bfe87a54a6163d9b57cad45f2775763
tags:
- concurrency
- single-flight
- revocation
- testing
feature_id: feat_term-core_nx0g1r
---


## What it does

Suppressing a revoked result does not cancel synchronous I/O. Dropping the only pending
handle on disable can therefore remove single-flight admission while its physical request
still runs; immediate re-enable then admits a second request. Forget the visible reading
immediately, retain and drain the physical operation, suppress its revoked publication and
wake on completion. Exercise revocation while a controllable transport is blocked, with
actual request counts and a later successful read, rather than after the result has
already arrived.

## Where it lives

crates/app/src/usage/oauth/feed.rs (Feed, Pending and
revoked_physical_read_drains_before_reenable_can_start_another). Linux #300 regressions
rejected independent mutations removing admission retention, publication revocation or
completion wake.
