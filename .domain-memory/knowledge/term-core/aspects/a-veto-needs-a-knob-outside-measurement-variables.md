---
id: asp_a-veto-needs-a-knob-outside-measurement-variables_tkw9hk
slug: a-veto-needs-a-knob-outside-measurement-variables
name: The measurement gate is ON in every batch, so a load that must be OFF while measuring but ON
  in a batch of its own needs an opt-in knob outside MEASUREMENT_VARIABLES
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-18T18:04:11.570Z'
updated_at: '2026-11-30T10:27:06.537Z'
last_verified: '2026-11-30T10:27:06.537Z'
file_paths:
- crates/app/src/lib.rs
- crates/app/src/settings.rs
- scripts/measure-frame.sh
- crates/app/tests/batches.rs
symbols:
- any_measurement_variable
- MEASUREMENT_VARIABLES
- settings::to_use
- DECLARED
content_hashes:
  crates/app/src/lib.rs: sha256:71f680d1eb63bce74513252e59d4cbb370074d074fab378619d8242ab298cb68
  crates/app/src/settings.rs: sha256:80ec1c2a9202f1f01c4a49ec003fefda648e80f9a07f4f5d9116aa1973f22ae9
  scripts/measure-frame.sh: sha256:51f706007aea8fc98bf48f601610eb06ac771e23afebd1f42bb94e6747202b72
  crates/app/tests/batches.rs: sha256:79ce1aad3832176e80970e2bc65ebdcf5e6df98ecd28b8c531a335c947026db9
tags:
- measurement-bench
- d13
- f2.11
feature_id: feat_term-core_nx0g1r
---


## What it does

`scripts/measure-frame.sh` exports `MEASURE_SIZE` (the window size) on every single batch, and `SIZE_VARIABLE` is one of the entries in `MEASUREMENT_VARIABLES` (`crates/app/src/lib.rs`), so `any_measurement_variable` is true in every measured run and `settings::to_use` always takes the `Entry::Measuring` branch. Anything that must be switched OFF under the gate but ON in exactly one batch cannot be reached through that list — the batch that exists to measure it could never paint its own subject.

The fix already in the codebase (`MEASURE_ACTIONS`, `MEASURE_CJK`, `MEASURE_EMOJI`, `CONTROL`, and now the strip's `MEASURE_HEADER`) is a knob declared OUTSIDE `MEASUREMENT_VARIABLES`, read as an opt-in on top of the gate rather than folded into it, with batch-specific declarations and checks in `crates/app/tests/batches.rs`; the header opt-in has dedicated export and unset checks.

## Where it lives

`crates/app/src/lib.rs` (`MEASUREMENT_VARIABLES`, `any_measurement_variable`), `crates/app/src/settings.rs` (`settings::to_use`), `scripts/measure-frame.sh` (the per-batch knobs), `crates/app/tests/batches.rs` (`DECLARED`).
