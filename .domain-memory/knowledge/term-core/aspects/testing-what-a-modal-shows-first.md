---
id: asp_testing-what-a-modal-shows-first_77205n
slug: testing-what-a-modal-shows-first
name: 'Testing what an egui Modal shows without scrolling: two passes, and the window
  size the person had'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-27T15:47:15.883Z'
updated_at: '2026-11-28T23:05:47.785Z'
last_verified: '2026-11-28T23:05:47.785Z'
file_paths:
- crates/app/src/usage.rs
- crates/app/src/usage/oauth/display_tests.rs
symbols:
- figures_are_laid_out_above_the_configuration
- full_modal_selects_oauth_figures_instead_of_an_inactive_native_or_platform_message
content_hashes:
  crates/app/src/usage.rs: sha256:9e274af0aff8648a8cd71989bd61e2632bdff5178318bd11755d11d9f620289c
  crates/app/src/usage/oauth/display_tests.rs: sha256:53292b8ae1863ac04a16edd742a07838f6362e07a1a6025f5e25856877769fe9
tags:
- egui
- testing
- mutation
feature_id: feat_term-core_nx0g1r
---

## What it does

To prove something is visible in an egui 0.36 Modal without scrolling, read the painted
Text
shapes of the SECOND pass (the first only measures the modal and paints nothing) and give
RawInput the screen_rect the person actually had. The inner ScrollArea takes its max
height from
the window and culls what lies below its viewport, so the painted texts are what a person
sees
first. A 4000 px tall window proves nothing about the fold.

In #281 the figures-first test, at the reported 1100x740, fails against main's old
usage.rs
(«figures in the first view») and passes with the fix; a reviewer reasoning from the 4000
px
version wrongly concluded it passed on the old layout. Mutate against the real old file,
not a
hand-made approximation of it.

Also: `egui::Context::run` does not exist here, use `run_ui`; clear `textures_delta` of
every
pass, or dropping the output panics.

For below-fold figures, keep the realistic viewport and drive actual wheel events inside
the captured ScrollArea clip. Assert the figure's clipped painted rectangle and heading
motion, with distinct selected and inactive source values. In #300, a one-frame text
inventory failed because the Codex rows were culled; actual scrolling reached selected
OAuth 42% versus inactive native 99%, and restoring the inactive source made the assertion
fail.

## Where it lives

crates/app/src/usage.rs tests (figures_are_laid_out_above_the_configuration)

crates/app/src/usage/oauth/display_tests.rs
(full_modal_selects_oauth_figures_instead_of_an_inactive_native_or_platform_message),
verified on Linux during #300 with real wheel input and an inactive-source mutation.
