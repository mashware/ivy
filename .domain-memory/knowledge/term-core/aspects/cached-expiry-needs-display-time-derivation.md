---
id: asp_cached-expiry-needs-display-time-derivation_hbhz86
slug: cached-expiry-needs-display-time-derivation
name: A reset repaint cannot advance cached derived expiry
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T23:05:04.774Z'
updated_at: '2026-11-28T23:05:04.774Z'
last_verified: '2026-11-28T23:05:04.774Z'
file_paths:
- crates/app/src/usage/oauth/feed.rs
- crates/app/src/usage/oauth/display_tests.rs
- crates/app/src/usage/allowances.rs
symbols:
- Feed::source
- cached_oauth_reset_changes_the_actual_chip_summary_and_full_modal_at_the_deadline
content_hashes:
  crates/app/src/usage/oauth/feed.rs: sha256:7aaeaad23036ec523af527a3a706e81c94a211b3a7185fa67750a3d5d52663b3
  crates/app/src/usage/oauth/display_tests.rs: sha256:53292b8ae1863ac04a16edd742a07838f6362e07a1a6025f5e25856877769fe9
  crates/app/src/usage/allowances.rs: sha256:0af5fcec654d307cdaf3979cc487a997a812b8303488750059321dff70762f8d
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
