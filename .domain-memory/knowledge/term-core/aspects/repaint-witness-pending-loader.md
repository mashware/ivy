---
id: asp_repaint-witness-pending-loader_59ee2g
slug: repaint-witness-pending-loader
name: A nonzero egui repaint delay is not an idle fixture
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T09:13:54.272Z'
updated_at: '2026-11-30T09:13:54.272Z'
last_verified: '2026-11-30T09:13:54.272Z'
file_paths:
  - crates/app/src/viewer/image.rs
  - crates/app/src/viewer.rs
  - crates/app/src/viewer/load.rs
  - crates/app/src/viewer/origin.rs
symbols:
  - closing_a_marked_image_asks_for_the_next_frame
  - 'State::poll'
  - 'State::open'
  - spawn
  - close_tab
content_hashes:
  crates/app/src/viewer/image.rs: 'sha256:e3f6268dc860de4b335c867c641a4c6937959e01494de15ea7034403e88990ff'
  crates/app/src/viewer.rs: 'sha256:20bce0726c349ec026c8a4e4458ca05b22838c681eaeef0c373b3350c1d12d7d'
  crates/app/src/viewer/load.rs: 'sha256:5f2b6648e1733b5bb3cf58cbf57c58532768dea8556690bdc14a60b3f31f3f94'
  crates/app/src/viewer/origin.rs: 'sha256:b2a8c41dc0e7b3912d16ce78fa4317bf62b6a0220d2529796b2fa312764592e3'
tags:
  - egui
  - repaint
  - test-disguise
  - async
  - fixture-isolation
feature_id: feat_term-core_nx0g1r
---

## What it does

A pending asynchronous viewer job schedules a later repaint while its worker may request an immediate repaint on completion. Therefore a settling loop that stops when repaint_delay is nonzero does not establish that the fixture is idle. An unrelated Git completion arriving after that check can satisfy an image-close repaint assertion even when the unmarked image close requested none.

Isolate unrelated repaint producers in a close-specific test fixture. An empty Changes state pinned to the console retains the drawer and its keyboard ownership without starting the Git loader. Keep both marked and unmarked assertions; removing a negative control or lengthening a sleep would conceal the interference.

Evidence, 30 November 2026: a test-only gated job through the production load::spawn path reproduced closing_a_marked_image_asks_for_the_next_frame's marked:false failure. With the isolated fixture, removing only close_tab's required repaint still fails marked:true. Restoring source and rebuilding passes the targeted test, then the complete workspace suite passes. No production loader hook, retry, timeout or relaxed assertion was added.

## Where it lives

crates/app/src/viewer/image.rs: closing_a_marked_image_asks_for_the_next_frame; crates/app/src/viewer.rs: State::poll and State::open; crates/app/src/viewer/load.rs: spawn completion wake; crates/app/src/viewer/origin.rs: close_tab.
