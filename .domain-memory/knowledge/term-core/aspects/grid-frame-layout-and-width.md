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
updated_at: '2026-12-01T18:33:08.316Z'
last_verified: '2026-12-01T18:33:08.316Z'
file_paths:
  - crates/app/src/usage/dashboard/fidelity_tests.rs
  - crates/app/src/usage/dashboard/history.rs
  - crates/app/src/usage/dashboard/history/tables.rs
  - crates/app/src/usage/dashboard/limits.rs
  - crates/app/src/usage/dashboard/tests.rs
  - crates/app/src/usage/dashboard/visual_tests.rs
  - crates/app/src/usage/oauth/display_tests.rs
symbols: []
content_hashes:
  crates/app/src/usage/dashboard/fidelity_tests.rs: sha256:2b6cae319df7ab51e7c6c9e961230f8cb39bd47715c8e583ca743c987d217483
  crates/app/src/usage/dashboard/history.rs: sha256:fd39ee7510ae1001aaa5f6daf29428aca84a4b2daa019c263c55ec27cd86f4ec
  crates/app/src/usage/dashboard/history/tables.rs: sha256:76127d85c0832b5208de74aa8059776db4e5f7c7118e048be5f6299167dec661
  crates/app/src/usage/dashboard/limits.rs: sha256:35d3fc9364216260b590bb0758c5e08fdb1cfe49ec9743e001e7b78f6e127628
  crates/app/src/usage/dashboard/tests.rs: sha256:b0d24476ecae664f150a15261aff709058f66b585035ec878689fdc0846c5e78
  crates/app/src/usage/dashboard/visual_tests.rs: sha256:65f3e4058dc09c7ded35e0386bb29c2bb665c6e0be24a2de0a2df6a47532c81e
  crates/app/src/usage/oauth/display_tests.rs: sha256:48dfda312b8d4c60a7ad3058d6a112a6911dd884b816692d20ec310d88a511a5
tags:
  - egui
  - layout
  - mutation
  - testing
  - visual-fidelity
feature_id: feat_term-core_nx0g1r
---

## What it does

A Frame placed in an egui Grid inherits horizontal layout: a card with heading, labels and values needs an explicit vertical child. In #282 the inherited layout put the Codex heading at x1275 in a 1400-point viewport; restoring it compiled and failed the clipped-value/wheel witness.

A width set inside Frame is its inner width. Grid adds each frame margin/stroke plus inter-column spacing. Counting the entire available width as card interiors widened populated Overview beyond a 1100-point window although an empty modal fit. Subtract Frame::total_margin().sum().x per card and the actual gaps. The old arithmetic compiled and failed the settled full-modal horizontal-bound witness; native before/after confirmed the result. Evidence: #282 isolated Linux/X11 captures and compiled mutations, 2026-11-30.

In the visual-fidelity validation (2026-12-01), a right-to-left Grid child placed large numeric values outside their intended columns although a small default-font fixture passed. Reserve exact numeric rectangles and use identical measured widths for headers and values. The actual bundled-font witness killed the old-allocator mutant. For wrapped legends, galley allocation rectangles can include leading whitespace and multiple rows; use visible glyph mesh bounds to associate a marker with text, and keep the color-identity fixture separate from viewport/wrapping coverage.

## Where it lives

crates/app/src/usage/dashboard/limits.rs: allowance cards; dashboard/history.rs: Overview card widths; dashboard/tests.rs: populated_overview_cards_keep_modal_width_inside_the_viewport; usage/oauth/display_tests.rs: selected-source wheel/clip witness.

Visual-fidelity evidence: crates/app/src/usage/dashboard/history/tables.rs, crates/app/src/usage/dashboard/visual_tests.rs, crates/app/src/usage/dashboard/fidelity_tests.rs
