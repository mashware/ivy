---
id: asp_a-clicked-console-path-is-relative-only-without-osc7_fk5bk0
slug: a-clicked-console-path-is-relative-only-without-osc7
name: 'A path clicked in a console arrives relative exactly when the console sent
  no OSC 7: the handler must join it onto the console''s real directory'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-20T23:24:45.428Z'
updated_at: '2026-12-03T17:16:10.263192+00:00'
last_verified: '2026-12-03T17:16:10.263192+00:00'
file_paths:
- crates/app/src/links/local.rs
- crates/app/src/links/console.rs
- crates/app/src/viewer/origin.rs
- crates/app/src/lib.rs
- crates/app/src/tests/windows_fixture.rs
- crates/term-core/src/lib.rs
- crates/app/src/viewer/review.rs
symbols:
- LocalTarget::parse
- PaintedConsole::local_at
- source
- pane_with
- Pty::working_directory
content_hashes:
  crates/app/src/links/local.rs: sha256:713ce97d50f8353986a828370e91757c2fc0b19239d79e777ae0426b03bf1eb0
  crates/app/src/links/console.rs: sha256:51c861fc5153b239d68594c8376f29f0e01f512c88d7918c9731f8157c7dc993
  crates/app/src/viewer/origin.rs: sha256:b2a8c41dc0e7b3912d16ce78fa4317bf62b6a0220d2529796b2fa312764592e3
  crates/app/src/lib.rs: sha256:71f680d1eb63bce74513252e59d4cbb370074d074fab378619d8242ab298cb68
  crates/app/src/tests/windows_fixture.rs: sha256:1678dc0172a1d77d45dcb3804101f8ad026b623e3986bd0597a95687f79e6ef4
  crates/term-core/src/lib.rs: sha256:dbd160432f44090337ba526de9efcad47b332b0513d36cf28d8af62acf192bd9
  crates/app/src/viewer/review.rs: sha256:0db667b65672997e4a97fa730ac8b60923e7b425dda7f641c447bc09516301cc
tags:
- links
- osc7
- trap
feature_id: feat_term-core_nx0g1r
---

## What it does

`LocalTarget::parse` joins a relative path onto the cwd it is given, and its only production
caller (`PaintedConsole::local_at`) passes the SCREEN's OSC 7 directory. So a clicked path reaches
its handler still relative exactly when the console published no usable OSC 7 report (plain bash on
Linux, default zsh on macOS). The console's real directory from native discovery
(`pane.pty.working_directory()`, Linux and macOS) is only consulted by `viewer::origin::source()`
and by Files' `nav.source`.

Rule: any new handler of a clicked path joins a relative path onto `source(window, pane).cwd`
itself, and refuses only when that is `None` (a remote or invalid OSC 7 report). Refusing relative
paths breaks every shell without OSC 7 while the same path through Files works.

Evidence: regression in #178's image viewer found by the built-in review and confirmed by a skeptic
reading local.rs, console.rs and origin.rs at 4a333ce; fixed and tested in the same PR.

Portable UI fixtures must establish their directory explicitly. On Windows Pty::working_directory returns None; the app pane_with fixture seeds a screen OSC7 directory only for its supported explicit cd directory command. A plain sleep neighbor plus console_directory(...).unwrap() can pass on Linux yet fail in Windows before reaching the intended assertion. The #324 review corrected the retained-review witness with an existing temp_dir-backed explicit-directory command, preserving the assertion and Windows test inclusion. This is source-derived Windows evidence; no native Windows execution was performed.

## Where it lives

crates/app/src/links/local.rs; crates/app/src/links/console.rs; crates/app/src/viewer/origin.rs (source)

Retirement preservation evidence: crates/app/src/viewer/review.rs, including the painted-row witness; bounded source/test evidence from3December2026.
