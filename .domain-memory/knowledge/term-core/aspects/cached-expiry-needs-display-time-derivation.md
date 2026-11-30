---
id: asp_cached-expiry-needs-display-time-derivation_hbhz86
slug: cached-expiry-needs-display-time-derivation
name: A reset repaint cannot advance cached derived expiry
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T23:05:04.774Z'
updated_at: '2026-11-30T10:32:48.703Z'
last_verified: '2026-11-30T10:32:48.703Z'
file_paths:
- crates/app/src/usage/oauth/feed.rs
- crates/app/src/usage/oauth/display_tests.rs
- crates/app/src/usage/allowances.rs
symbols:
- Feed::source
- cached_oauth_reset_changes_the_actual_chip_summary_and_full_modal_at_the_deadline
content_hashes:
  crates/app/src/usage/oauth/feed.rs: sha256:28c27822a30654c528eb8e7e6aa9bd567bfe87a54a6163d9b57cad45f2775763
  crates/app/src/usage/oauth/display_tests.rs: sha256:53292b8ae1863ac04a16edd742a07838f6362e07a1a6025f5e25856877769fe9
  crates/app/src/usage/allowances.rs: sha256:9a66a0f72ed60fe4c129a0350f371d22185b8c5ccb596eff91e3a29941fa5cc1
tags:
- allowances
- expiry
- testing
feature_id: feat_term-core_nx0g1r
---


## What it does

A repaint at a quota reset cannot advance a derived expiry flag stored when a response was
fetched. Recompute the display-time expiry from the reset boundary while preserving the
original observation time; otherwise an old percentage remains fresh-looking after reset.
Expiry is not a new reading and must not synthesize zero. The actual chip, summary and
clipped full-modal regression changes 42% to a grey dash at the deadline and fails when
expiry is frozen.

## Where it lives

crates/app/src/usage/oauth/feed.rs (Feed::source);
crates/app/src/usage/oauth/display_tests.rs
(cached_oauth_reset_changes_the_actual_chip_summary_and_full_modal_at_the_deadline);
crates/app/src/usage/allowances.rs. Verified on Linux during #300 with a compiling
mutation and restored green control.
