---
id: asp_popup-paint-test-root-frame-disguise_h9kmxm
slug: popup-paint-test-root-frame-disguise
name: Popup paint assertions can accidentally measure the root frame
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-25T21:13:35.070Z'
updated_at: '2026-11-30T10:31:28.289Z'
last_verified: '2026-11-30T10:31:28.289Z'
file_paths:
- crates/app/src/viewer/code_header/tests.rs
- crates/app/src/viewer/code_header/tests/window.rs
symbols:
- painted_shapes
- the_actual_menu_paints_both_wrap_states_and_keeps_comfortable_padding
content_hashes:
  crates/app/src/viewer/code_header/tests.rs: sha256:66c9f8ddd37bb21117cdae7393b099f31cf0ccf4cb21e62e6b58040d06c679ec
  crates/app/src/viewer/code_header/tests/window.rs: sha256:2a2bb08683b744f11f02fe00a698b4dc8028a4c1a413111fa6cb1310cae67227
tags:
- tests
- egui
feature_id: feat_term-core_nx0g1r
---


## What it does

egui popup frame drawing may be nested in Shape::Vec. A test inspecting only top-level
Rect shapes accidentally selected the 900x600 root frame as the menu, so its
text-to-frame padding assertion stayed green when menu padding was deliberately removed.
Flatten the shape tree, identify the bounded popup, and compare its frame with actual
AccessKit button bounds plus painted label bounds; the same padding mutation then
failed.

## Where it lives

crates/app/src/viewer/code_header/tests.rs,
crates/app/src/viewer/code_header/tests/window.rs; symbols: painted_shapes,
the_actual_menu_paints_both_wrap_states_and_keeps_comfortable_padding. Evidence: issue
245 regression tests and targeted mutation checks (November 2026).
