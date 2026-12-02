---
id: asp_native-window-drag-retains-egui-interaction_2vw4tm
slug: native-window-drag-retains-egui-interaction
name: >-
  A native window move may keep the release: finish both egui drag ownership and
  pointer button state
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-02T17:50:45.538Z'
updated_at: '2026-12-02T17:50:45.538Z'
last_verified: '2026-12-02T17:50:45.538Z'
file_paths:
  - crates/app/src/chrome.rs
  - crates/app/src/chrome/input.rs
symbols:
  - before_keys
  - claim
  - 'Context::stop_dragging'
content_hashes:
  crates/app/src/chrome.rs: 'sha256:0939cb15c37b7134ba7780f07d44f1c9c5662252138838805886d45b9d9465bc'
  crates/app/src/chrome/input.rs: 'sha256:8d4326c6593271cfdf690367ff585d15bc630ded491d8675d929f3479a341768'
tags:
  - egui
  - native-window
  - wayland
  - input-ownership
  - mutation
feature_id: feat_term-core_nx0g1r
---

## What it does

A native window move may not return a button release to the application. In egui 0.36.1 a new press does not clear an existing dragged identity, so a handler that acts only on drag_started can miss the next move; the later observed release restores the following attempt. A warmed multi-frame probe and local Wayland state/dispatch traces demonstrate this sequence, independently corroborated by https://github.com/emilk/egui/issues/7959. The application trace does not identify the native layer that lost the release or measure physical movement per gesture.

Context::stop_dragging clears the dragged identity and potential drag, but leaves PointerState button-down state. Ending only the drag can restore move dispatches while Ivy's held chrome claim still swallows the next tab click. Independent mutations distinguish the two obligations: removing stop_dragging loses the second native move; removing the pointer reset loses the next tab selection. An actual native handoff therefore has to end both tracking states, rather than wait for a release that may never arrive or add a second persistent gesture tracker. Ordinary clicks retain their release sequence and double-click maximization.

The corrected release build was verified by the owner on native Wayland. Native macOS/Windows were not exercised in this delivery; the input regressions use the existing portable fixture translation.

## Where it lives

crates/app/src/chrome.rs: before_keys native StartDrag handoff and cfg(test) tests repeated_native_drags_start_without_any_returned_releases, a_tab_click_after_native_movement_needs_no_missing_release_to_recover, ordinary_double_click_still_maximizes_without_starting_native_movement. crates/app/src/chrome/input.rs: claim and its held-input latch. docs/02-decisions.md: D66 handoff amendment (2 December 2026).
