---
id: asp_grid-frame-layout-and-width_ftdxx4
slug: grid-frame-layout-and-width
name: >-
  An egui Frame in a Grid inherits its layout and consumes margins outside its
  inner width
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T17:15:52.004Z'
updated_at: '2026-11-30T17:15:52.004Z'
last_verified: '2026-11-30T17:15:52.004Z'
file_paths:
  - crates/app/src/usage/dashboard/limits.rs
  - crates/app/src/usage/dashboard/history.rs
  - crates/app/src/usage/dashboard/tests.rs
  - crates/app/src/usage/oauth/display_tests.rs
symbols: []
content_hashes: {}
tags:
  - egui
  - layout
  - testing
  - mutation
feature_id: feat_term-core_nx0g1r
---

## What it does

A Frame placed in an egui Grid inherits horizontal layout: a card with heading, labels and values needs an explicit vertical child. In #282 the inherited layout put the Codex heading at x1275 in a 1400-point viewport; restoring it compiled and failed the clipped-value/wheel witness.

A width set inside Frame is its inner width. Grid adds each frame margin/stroke plus inter-column spacing. Counting the entire available width as card interiors widened populated Overview beyond a 1100-point window although an empty modal fit. Subtract Frame::total_margin().sum().x per card and the actual gaps. The old arithmetic compiled and failed the settled full-modal horizontal-bound witness; native before/after confirmed the result. Evidence: #282 isolated Linux/X11 captures and compiled mutations, 2026-11-30.

## Where it lives

crates/app/src/usage/dashboard/limits.rs: allowance cards; dashboard/history.rs: Overview card widths; dashboard/tests.rs: populated_overview_cards_keep_modal_width_inside_the_viewport; usage/oauth/display_tests.rs: selected-source wheel/clip witness.
