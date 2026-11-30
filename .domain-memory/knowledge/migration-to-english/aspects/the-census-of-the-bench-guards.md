---
id: asp_the-census-of-the-bench-guards_k0qaeh
slug: the-census-of-the-bench-guards
name: >-
  The real census of the bench's guards before translating it: 8 tied, 1 tied
  halfway, 3 untied and 1 tied FALSELY by a negation — and the compare mode
  fails in the direction nobody expects
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-03T16:11:59.443Z'
updated_at: '2026-11-30T17:15:47.028Z'
last_verified: '2026-11-30T17:15:47.028Z'
file_paths:
  - scripts/measure-frame.sh
  - crates/app/src/measure.rs
  - crates/app/src/lib.rs
  - crates/app/src/usage/report.rs
  - crates/app/tests/batches.rs
symbols: []
content_hashes:
  scripts/measure-frame.sh: 'sha256:2c36bb056e6c7b223c3a4c2807e97cc31fd9fac531f3956ca735595709f82173'
  crates/app/src/measure.rs: 'sha256:ce3c6db9288e407e93e019d6e20a0150fe1d987bb614abe12cf7cfd1ce9aee47'
  crates/app/src/lib.rs: 'sha256:71f680d1eb63bce74513252e59d4cbb370074d074fab378619d8242ab298cb68'
  crates/app/tests/batches.rs: 'sha256:79ce1aad3832176e80970e2bc65ebdcf5e6df98ecd28b8c531a335c947026db9'
tags: []
feature_id: feat_migration-to-english_xnx8mc
---

## What it does

**How many of the bench's guards were really tied down by a test, counted literal by literal in August 2026, before translating it.** The coupling between the script and the report the application writes lived **only in a comment**, and the impression that «hardly any of them is tied» was false: it came out almost the other way round.

**28 calls to invalidate hung off 12 literals of the report** — and the literal is the unit a rename breaks, not the guard:

| State | How many | Which ones |
|---|---|---|
| Tied by a test that asserts the literal | **8** | ventana · configuración · división · arrastres · recolocar · restauradas · barra · el tamaño |
| Tied **halfway** | 1 | `pestañas:` — the test uses `contains` where the `sed` **anchors with `$`**: a suffix leaves it green and the `sed` empty |
| **Untied** | 3 | escribir la disposición … intentos · fichas marcadas a la vez como mucho · caracteres buscados |
| **Tied falsely** | 1 | glifos rasterizados |

> **The «tied falsely» one is the one that teaches something.** Two assertions asserted **a negation**: `!report.contains("0 glifos rasterizados · 0 sin fuente")`. Renaming the producer's literal leaves them **green by vacuity** — the negation of something that no longer exists always holds. It is the «asserting about the field instead of about the effect» disguise wearing another face, and it was alive in the tree with the suite green.

### Two more traps from the same coupling

1. **The console names go into the comparison.** `CONSOLE_NAME` ends up inside the pane's line, and the `sed` that extracts the geometry **keeps the rest of the line** with its `(izquierda)`. Translating them in one commit and the `sed` in another makes **two runs of the same day come out «not comparable»**.
2. **There are two vocabularies for the gesture and the guards use the one from the environment.** The script passes one through an environment variable; the report publishes another one on screen. **Seven guards compare the environment one**: translating the report's breaks none, translating the environment's breaks seven.

### And the `compare` mode fails in the direction nobody expects

The function that extracts the geometry pulls three literals out with `sed`, and before that there is a `grep -q` of the header. Translating the header **whole** makes it abort with a message that blames the report («it is from before the header published it»): noisy but safe. Translating it **halfway** leaves the extraction returning the same emptiness for both reports: **a green light to average any two runs whatsoever**.

> **And «halfway» is exactly what a file-by-file migration produces all by itself.** That is why delivery #2 of the milestone tied the net **before** translating anything.

### How it was closed

Verified in September 2026: `measure.rs:2722 every_pattern_the_script_looks_for_in_the_report_still_extracts_something` exists, which reads the script with `include_str!`, **re-extracts every `grep`/`sed` pattern and re-applies it** to reference reports built by calling the real `header()` — not hand-written strings — and which also fails if some line of the script that reads the report contributed no pattern. The negation about the glyphs is no longer in `lib.rs`. **The census is historical; the lesson —a test ties a coupling down only if it DERIVES the pattern, and a negation ties nothing— is not.**

A conditional report mode needs an actual-producer reference even when focused batch guards pass. In #282 the full workspace census rejected four new grep/sed patterns: the oracle runs extracted expressions independently, without shell-variable expansion or neighboring sed expressions. Keep report extraction static; each normalizing expression prints its own match. A cfg(all(test, unix)) Dashboard reference calls the actual publish path rather than fabricating output.

Exact comma-delimited field extraction plus missing/zero/prefixed-key fixtures prevents renamed keys from being accepted. Compiled producer-vocabulary and delimiter-boundary mutants failed; fresh-mtime restoration, the full pattern census and all batch guards passed. No census, floor or invalidation guard was weakened. Evidence: #282 report-integrity repair and full workspace validation, 2026-11-30.

## Where it lives

`scripts/measure-frame.sh` — the calls to invalidate and the `grep`/`sed` patterns that read the report; the `compare` mode and its extraction of the geometry; and the gesture vocabulary it exports through the environment.

`crates/app/src/measure.rs` — the producer of the report, `CONSOLE_NAME`, and at `:2722` the guard that **derives** the patterns instead of copying them.

`docs/02-decisions.md` — **AC8** of milestone F2.12, which is this finding turned into a criterion: no guard of the bench is left dead, and the four that nothing covered are tested by breaking them on purpose.

crates/app/src/usage/report.rs: reference_dashboard_report; crates/app/src/measure.rs: reference_reports and every_pattern_the_script_looks_for_in_the_report_still_extracts_something; crates/app/tests/batches.rs: strict field-key mutations.
