---
id: asp_some-measured-batches-paint-the-integrated-chrome_5ymyq5
slug: some-measured-batches-paint-the-integrated-chrome
name: 'Some measured batches paint the integrated chrome: «the measured runs keep the historical look»
  is false for any restyle of it'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-16T18:09:53.042Z'
updated_at: '2026-11-30T10:30:14.395Z'
last_verified: '2026-11-30T10:30:14.395Z'
file_paths:
- crates/app/src/startup.rs
- scripts/measure-frame.sh
- docs/02-decisions.md
symbols:
- MEASURE_CHROME
content_hashes:
  crates/app/src/startup.rs: sha256:f0e5cabf7159c506e5ccd4a161a9252232d31f87ab5c549fba3410f4dff9169b
  scripts/measure-frame.sh: sha256:51f706007aea8fc98bf48f601610eb06ac771e23afebd1f42bb94e6747202b72
  docs/02-decisions.md: sha256:420788d30a2c673330e37113abb4e88e955df311ccaa19e1b9ffa12207a1525e
tags:
- measurement
- restyle
- comments
feature_id: feat_term-core_nx0g1r
---


## What it does

**The trap.** The integrated chrome (title bar with tabs, console header, restyled status panel —
D94, D96, D97) is opt-in for measurement, so it is easy to write «the measured runs keep the
historical panel, no published series changes». It is false: `crates/app/src/startup.rs` turns the
integrated chrome on whenever `MEASURE_CHROME` is set, and `scripts/measure-frame.sh` sets it for
the `chrome`, `chrome-zoom`, `projects`, `dock-v2-4-closed/open` and `usage-closed/open/allowances` batches, as verified in #302. The old `dock-v1-4-*` name describes an earlier regime. Their bench panels declare
`attention` and carry marks, so every restyle of the integrated surfaces changes what those batches
paint.

**Measured on PR #3 of #93 (November 2026).** The builder gated all five panel changes behind the
integrated switch and wrote the claim into D97 and eight code comments; two independent reviewers
found it false. The true statement names the batches, says their series are not comparable across
the decision, that nothing invalidates older runs on its own, and what those batches do and do not
exercise (the #93 batch observation was that no integrated batch published actions, so those runs did not measure button frames; newly added batches need their own action-publication check).

**The other direction (#113, November 2026).** The two-tab batches `F` and `G` do **not** measure
the integrated tab cards: they run without `MEASURE_CHROME`, so `tab_bar.rs` `paint_cards` takes
the historical numbered strip and never reaches `tab_bar/title.rs::paint`. #113's ticket assumed
F/G read the integrated claim indicator. Since #93 the integrated cards are measured by `chrome`,
`chrome-zoom` and `dock-v2-4-*` (two tabs, so the «tabs marked» guard applies) and `projects` (one
tab, guard skipped). This paragraph records the #113 observation. For the expanded batch set verified in #302, use the list above and the current batch `case` table and `export MEASURE_CHROME` under `INTEGRATED_CHROME`.

> **Rule:** before writing what a restyle does to measurement, list the batches that export
> `MEASURE_CHROME` and walk what their panels publish — never infer it from «chrome is opt-in»,
> nor from a batch's tab count.

## Where it lives

`crates/app/src/startup.rs` (the `MEASURE_CHROME` switch), `scripts/measure-frame.sh` (batches
that export it), D97 «Measurement» in `docs/02-decisions.md`.
