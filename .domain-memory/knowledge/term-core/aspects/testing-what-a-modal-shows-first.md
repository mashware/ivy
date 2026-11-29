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
updated_at: '2026-11-29T20:27:11.114Z'
last_verified: '2026-11-29T20:27:11.114Z'
file_paths:
- crates/app/src/usage.rs
- crates/app/src/usage/oauth/display_tests.rs
- crates/app/src/usage/chip/popover.rs
- crates/app/src/usage/chip/cost/tests.rs
symbols:
- figures_are_laid_out_above_the_configuration
- full_modal_selects_oauth_figures_instead_of_an_inactive_native_or_platform_message
content_hashes:
  crates/app/src/usage.rs: sha256:b65cd4e078d135a8d12b0660c206891c32c4b472985d3e8eab5261acfebc63d8
  crates/app/src/usage/oauth/display_tests.rs: sha256:53292b8ae1863ac04a16edd742a07838f6362e07a1a6025f5e25856877769fe9
  crates/app/src/usage/chip/popover.rs: sha256:5812365de3a5a559da124fa58e7cf727dd837292901acf1d56ec0d5c4e6d80aa
  crates/app/src/usage/chip/cost/tests.rs: sha256:06e2d719ef222034f9f6d7a02a1cd3df9b449f97612a8e49ce25f767a4bac543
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

A figure inside the summary's own rectangle and painter clip may still be outside the window. In #301, 900-point tests passed while a 505-point summary escaped a 480-point viewport. Test visible clipped rectangles against the viewport, drive real wheel input, and click the footer; a parent-rectangle assertion alone cannot prove reachability.

## Where it lives

crates/app/src/usage.rs tests (figures_are_laid_out_above_the_configuration)

crates/app/src/usage/oauth/display_tests.rs
(full_modal_selects_oauth_figures_instead_of_an_inactive_native_or_platform_message),
verified on Linux during #300 with real wheel input and an inactive-source mutation.

crates/app/src/usage/chip/popover.rs and crates/app/src/usage/chip/cost/tests.rs; short-viewport wheel, visible-footer click and reopen regression witnesses from #301.
