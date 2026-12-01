---
id: asp_stands-apart-is-a-surface-threshold-not-ink-contrast_cgtf3b
slug: stands-apart-is-a-surface-threshold-not-ink-contrast
name: >-
  Roles::stands_apart separates two surfaces, it does not say ink reads: an icon
  or a tint needs a real contrast ratio, and translucent fills blended first
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-18T19:35:25.429Z'
updated_at: '2026-12-01T18:32:25.325Z'
last_verified: '2026-12-01T18:32:25.325Z'
file_paths:
  - crates/app/src/theme/roles.rs
  - crates/app/src/ui/icons/file_kind.rs
  - crates/app/src/usage/dashboard/fidelity_tests.rs
  - crates/app/src/usage/dashboard/history/tables.rs
  - crates/app/src/usage/dashboard/style.rs
symbols:
  - apart
  - legible_or
  - panel_or
  - row_grounds
  - stands_apart
content_hashes:
  crates/app/src/theme/roles.rs: sha256:16ac653afd9d5a00f2041b4364b2f336dbb8bc9b51a00395b89f4c100a32a38b
  crates/app/src/ui/icons/file_kind.rs: sha256:ef92b5378782e326bb9aa200951d32021bd0de32eb53e2f6538cc43585deda73
  crates/app/src/usage/dashboard/fidelity_tests.rs: sha256:2b6cae319df7ab51e7c6c9e961230f8cb39bd47715c8e583ca743c987d217483
  crates/app/src/usage/dashboard/history/tables.rs: sha256:76127d85c0832b5208de74aa8059776db4e5f7c7118e048be5f6299167dec661
  crates/app/src/usage/dashboard/style.rs: sha256:ba22776aaa3f9f2198440de4e0d2b0085062e8d98640e8d7fe30c664bbec6850
tags:
  - D103
  - D94
  - D98
  - contrast
  - mutation
  - testing
  - theme
  - visual-fidelity
feature_id: feat_term-core_nx0g1r
---

## What it does

`Roles::stands_apart` and `Roles::apart` use `INVISIBLE = 1.03`: the threshold below which two fills
read as one surface. It is not an ink check — a 1.2:1 yellow on a light panel passes it. Ink needs
`project_ink_contrast` against a real figure: text 4.5 (`TEXT_CONTRAST`, what `panel_or` uses),
non-text marks such as icons 3.0 (WCAG 1.4.11, what `green_focus` uses for the focus border and
`FileKind::color` for Files' type tints).

Second trap in the same place: `list_hover` and `list_sel` are translucent (`[16,16,16,18]` and
`[13,43,29,56]` in Ivy Night), so a contrast taken against them as stored measures nothing. Blend
them onto the surface they land on first (`surface.blend(fill)`, as `ui::icons::row_grounds` does).
And the surface is not always `panel`: Files paints `panel_or(tx, base)` (D98), so a check against
`panel` alone was wrong on the themes where Files falls back to `base`. The design of #114 first
used `stands_apart` for the tint check; the design challenger caught it, and round 1 of the review
caught the wrong ground.

Evidence: `theme/roles.rs` (INVISIBLE, panel_or, list_hover/list_sel) and `explorer/view.rs`
(surface) read on branch 114, base c52a7ed.

An allowance-track or surface-only theme witness does not establish historical numeric-text readability. Visual-fidelity review measured fixed pastel component inks at only 1.58-2.17:1 on IvyDay white cards while the earlier theme witness stayed green. Inspect actual painted numeric text against its actual card backing at the text threshold. The compiled pale-ink mutant failed this witness. Evidence: visual-fidelity review and painted contrast regression, 2026-12-01.

## Where it lives

crates/app/src/theme/roles.rs; crates/app/src/ui/icons/file_kind.rs (MARK_CONTRAST, legible_or,
row_grounds)

Visual-fidelity evidence: crates/app/src/usage/dashboard/style.rs, crates/app/src/usage/dashboard/history/tables.rs, crates/app/src/usage/dashboard/fidelity_tests.rs
