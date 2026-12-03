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
updated_at: '2026-12-03T17:16:10.263192+00:00'
last_verified: '2026-12-03T17:16:10.263192+00:00'
file_paths:
- crates/app/src/usage.rs
- crates/app/src/usage/dashboard/tests.rs
- crates/app/src/usage/report.rs
- crates/app/src/usage/oauth/display_tests.rs
- crates/app/src/usage/chip/popover.rs
- crates/app/src/usage/chip/cost/tests.rs
- crates/app/src/viewer/review.rs
symbols:
- noninitial_file_hunk_and_scrolled_rows_survive_board_and_another_console
content_hashes:
  crates/app/src/usage.rs: sha256:3dcc7036eec2aa1e8599bef40d828f4710445856793ed326041fc7bb3ac72e30
  crates/app/src/usage/dashboard/tests.rs: sha256:80dbf812b8ce90f28fa15855684b48176536aed43752c35ca21c46147735f6e5
  crates/app/src/usage/report.rs: sha256:9d4f7dadb5673d9580e5197fd2cb0d8d54a15297e64df31e968a6463b66dd318
  crates/app/src/usage/oauth/display_tests.rs: sha256:48dfda312b8d4c60a7ad3058d6a112a6911dd884b816692d20ec310d88a511a5
  crates/app/src/usage/chip/popover.rs: sha256:1751efe259a5521a818a40ffe138ac545acf05316026470408d38c1ca29f5d64
  crates/app/src/usage/chip/cost/tests.rs: sha256:06e2d719ef222034f9f6d7a02a1cd3df9b449f97612a8e49ce25f767a4bac543
  crates/app/src/viewer/review.rs: sha256:0db667b65672997e4a97fa730ac8b60923e7b425dda7f641c447bc09516301cc
tags: []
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

A nested ScrollArea can retain Modal's initially measured, undersized Area. In #282 a 1100x740 native window left only a 99-point body until viewport-derived Area sizing and an explicit body height were supplied; removing that sizing compiled and failed the realistic-viewport navigation witness.

Selecting a page does not prove its body was painted. Record the modal PaintList index before the body; inspect only later primitives intersecting their clip and viewport, and read ScrollArea output.state.offset for actual scrolling. A navigation-only fixture must leave every body-effect counter at zero. Four compiled measurement mutants removed chart, prepared rows, scrolling or allowance-share observations and failed their witnesses.

A negative painted-text assertion must name the active surface. A Daily late-response mutant initially survived because the test denied Overview's token label, which Daily never paints. With hide_result=false, asserting the actual waiting surface and absence of Daily's heading/model killed the same compiled identity-gate mutant. Evidence: #282 dashboard/report tests and isolated Linux/X11 native captures, 2026-11-30.

A saved review hunk field does not prove the retained viewport. In the #324 retirement, the former field-only witness seeded hunk=1 on a one-hunk document without painting. A real-wheel second-file/second-hunk witness observes painted row text and positions through Board and another console. A test-only Board scroll reset left the former witness green but failed the painted oracle; a subsequent production-source mutation resetting scroll_to in viewer::suspend also failed that oracle. Fresh byte restoration and the12-test review filter passed. This is bounded Linux test evidence, not native-platform GUI acceptance.

## Where it lives

crates/app/src/usage.rs tests (figures_are_laid_out_above_the_configuration)

crates/app/src/usage/oauth/display_tests.rs
(full_modal_selects_oauth_figures_instead_of_an_inactive_native_or_platform_message),
verified on Linux during #300 with real wheel input and an inactive-source mutation.

crates/app/src/usage/chip/popover.rs and crates/app/src/usage/chip/cost/tests.rs; short-viewport wheel, visible-footer click and reopen regression witnesses from #301.

crates/app/src/usage/dashboard/tests.rs: dashboard_navigation_metric_scroll_and_close_remain_reachable and late-scope witnesses; crates/app/src/usage/report.rs: observe, observe_scroll, selecting_pages_without_body_primitives_proves_nothing.

Retirement preservation evidence: crates/app/src/viewer/review.rs, including the painted-row witness; bounded source/test evidence from3December2026.
