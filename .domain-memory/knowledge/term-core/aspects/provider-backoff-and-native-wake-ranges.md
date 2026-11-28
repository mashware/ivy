---
id: asp_provider-backoff-and-native-wake-ranges_j5kceq
slug: provider-backoff-and-native-wake-ranges
name: Provider backoff and native repaint have different duration ranges
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T23:05:10.950Z'
updated_at: '2026-11-28T23:05:10.950Z'
last_verified: '2026-11-28T23:05:10.950Z'
file_paths:
- crates/app/src/usage/oauth/feed.rs
symbols:
- Feed::tick
- Feed::due
- provider_holds_schedule_safe_native_wakes_without_admitting_an_early_read
content_hashes:
  crates/app/src/usage/oauth/feed.rs: sha256:7aaeaad23036ec523af527a3a706e81c94a211b3a7185fa67750a3d5d52663b3
tags:
- egui
- eframe
- repaint
- retry-after
- overflow
feature_id: feat_term-core_nx0g1r
---

## What it does

egui 0.36 accepts an arbitrary repaint Duration, but eframe 0.36.1 native glow/wgpu
callbacks add it to Instant without checked addition. Preserving a very large provider
Retry-After hold can therefore panic the native UI before a later short repaint request is
made. Keep the full request-admission hold separate from bounded UI wake intervals. Test
scheduling through the native callback arithmetic; due()-only tests skip the final
consumer and miss this overflow.

## Where it lives

crates/app/src/usage/oauth/feed.rs (Feed::tick, Feed::due,
provider_holds_schedule_safe_native_wakes_without_admitting_an_early_read); pinned eframe
0.36.1 native glow_integration.rs and wgpu_integration.rs. Linux #300 baseline produced an
actual Instant overflow; the restored fix bounded UI wakes to the normal cadence without
shortening 7200-second or u64::MAX provider holds.
