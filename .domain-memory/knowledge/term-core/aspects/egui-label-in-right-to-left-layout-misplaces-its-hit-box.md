---
id: asp_egui-label-in-right-to-left-layout-misplaces-its-hit-box_cbwct8
slug: egui-label-in-right-to-left-layout-misplaces-its-hit-box
name: >-
  An egui label inside a right-to-left layout paints its text away from its hit
  box
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-01T21:55:45.600Z'
updated_at: '2026-12-01T21:55:45.600Z'
last_verified: '2026-12-01T21:55:45.600Z'
file_paths:
  - crates/app/src/usage/dashboard/style.rs
  - crates/app/src/usage/dashboard/limits.rs
symbols:
  - card_header
  - link
  - compact_window
content_hashes: {}
tags:
  - egui
  - layout
  - hit-test
  - usage-dashboard
feature_id: feat_term-core_nx0g1r
---

## What it does

In egui 0.36, a `Label` added inside `ui.with_layout(Layout::right_to_left(..))` nested in a
horizontal row paints its galley about one label-width to the right of the response rect it reports.
In #320 the card-header link "All models" was painted at x 1043-1098 while its response rect was x
988-1043. A pointer on the visible text was never `hovered()`, so the link could not be clicked.
Debug output showed `hovered=false` with the pointer on the painted word. Lay such rows out left to
right with an explicit `add_space(available - measured_width)` before the label. A click test that
aims at the painted text rect catches the bug; one that aims at `response.rect` does not. Hover-only
labels in the same layout (the compact allowance rows) show the same offset for their tooltip area.

## Where it lives

crates/app/src/usage/dashboard/style.rs (card_header, link); crates/app/src/usage/dashboard.rs
(banner); crates/app/src/usage/dashboard/limits.rs (compact_window, still right-to-left)
