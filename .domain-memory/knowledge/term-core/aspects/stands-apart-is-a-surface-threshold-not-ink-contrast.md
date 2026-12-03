---
id: asp_stands-apart-is-a-surface-threshold-not-ink-contrast_cgtf3b
slug: stands-apart-is-a-surface-threshold-not-ink-contrast
name: 'Roles::stands_apart separates two surfaces, it does not say ink reads: an icon
  or a tint needs a real contrast ratio, and translucent fills blended first'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-18T19:35:25.429Z'
updated_at: '2026-12-03T19:17:43.241709+00:00'
last_verified: '2026-12-03T19:17:43.241709+00:00'
file_paths:
- crates/app/src/theme/roles.rs
- crates/app/src/ui/icons/file_kind.rs
- crates/app/src/usage/dashboard/fidelity_tests.rs
- crates/app/src/usage/dashboard/history/tables.rs
- crates/app/src/usage/dashboard/style.rs
- resources/themes/Gentleman-Cute.source.json
symbols:
- apart
- legible_or
- panel_or
- row_grounds
- stands_apart
content_hashes:
  crates/app/src/theme/roles.rs: sha256:c2bace867961f526139a67c94873d78595c24b693f9ddf5c8cbf63146a83e3eb
  crates/app/src/ui/icons/file_kind.rs: sha256:ef92b5378782e326bb9aa200951d32021bd0de32eb53e2f6538cc43585deda73
  crates/app/src/usage/dashboard/fidelity_tests.rs: sha256:6c1dc182c00844c0662452d64129093c0e042a206d3d98247d1209fecb94d11e
  crates/app/src/usage/dashboard/history/tables.rs: sha256:ca80d94bf24aece0f989f8cf8049009e6ae899fa07bb1f1a82e0fff11bcde40e
  crates/app/src/usage/dashboard/style.rs: sha256:5b17570df926336530ce74e06b3a8fe500f67dfbcacbd8f8b5a8c30441b4645e
  resources/themes/Gentleman-Cute.source.json: sha256:2f5da2b8fa21abf99dd0774e35c8369af4e57cca7bb2a3016870f756322d97a2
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

Near-black backgrounds can make a surface-separation floor impossible under D94's
no-brighter-than-base tab rule: source Gentleman-Cute background #060407 reaches only
1.028178231:1 even against black, below INVISIBLE=1.03. Every candidate in the dark-tab search
is no brighter than that background, so the existing fallback leaves the inactive tab on chrome
#050305. Verify that exact fallback and text-role floors instead of substituting an upstream
surface color to make the separation assertion pass. A compiled mutation from the chrome
fallback to the base failed the dedicated Gentle regression; exact restoration passed it.

D94 text-role floors do not promise 4.5:1 for intentionally dimmed contract or terminal ink.
Those colors follow their separate dimming semantics: the source Gentle dimmed panel ink reaches
about 4.4779:1, and the unchanged Ivy Night equivalent is already about 4.2549:1. State which
roles and actual backing surfaces a contrast result covers.

## Where it lives

crates/app/src/theme/roles.rs; crates/app/src/ui/icons/file_kind.rs (MARK_CONTRAST, legible_or,
row_grounds)

Visual-fidelity evidence: crates/app/src/usage/dashboard/style.rs, crates/app/src/usage/dashboard/history/tables.rs, crates/app/src/usage/dashboard/fidelity_tests.rs
