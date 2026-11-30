---
id: asp_the-formatter-decides-what-the-ratchet-counts_p5cykt
slug: the-formatter-decides-what-the-ratchet-counts
name: Rustfmt layout can spend the production-line ratchet
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-10T22:23:57.903Z'
updated_at: '2026-11-30T10:26:38.253Z'
last_verified: '2026-11-30T10:26:38.253Z'
file_paths:
- crates/app/src/lib.rs
- crates/app/src/pty_output.rs
- crates/app/tests/shape.rs
symbols:
- Silences
- pick_up
- PUMP_BUDGET
content_hashes:
  crates/app/src/lib.rs: sha256:71f680d1eb63bce74513252e59d4cbb370074d074fab378619d8242ab298cb68
  crates/app/src/pty_output.rs: sha256:c3b9c97dca89b8d144b1611f5fb570ea3a1630f644c15af0534a20e7a5b1c717
  crates/app/tests/shape.rs: sha256:623c1068240174e77cae098123a10d5e67155b73e67765c03dbd5580b9597765
tags:
- d28
- ratchet
- rustfmt
- measured
feature_id: feat_term-core_nx0g1r
---


## What it does

**Whether one more argument costs `crates/app/src/lib.rs` production lines is decided by rustfmt, not by the code.** Measured while adding a fourth argument to `PtyOutput::pick_up`: the arguments' text went from 51 to 71 characters and the formatter split them **one per line**, taking the call from 3 lines to 6 — the file to 1 364 against the 1 362 D28's ratchet records, and the guard fired.

In the measured call, crossing rustfmt's default `fn_call_width` split the call and cost three production lines. Surrounding width and nesting also affect formatting; neither argument width alone nor this example guarantees a single-line or one-argument-per-line result.

> Format the actual call and measure the ratchet before relying on its line cost. The measured 60-character threshold is a constraint of that example, not a free-line guarantee.

**Binding the new value to a local does not help**: it buys the single-line call and pays a line for the binding. Measured: 3 lines before, 3 after — no growth, but no room either, and two names where there was none.

**What worked was one value instead of two arguments** — `Silences { deaf, quiet }`, built by `Silences::of(&Pty)` in the module that reads it: arguments back to 51 characters, `lib.rs` unchanged. The alternatives were worse for reasons worth keeping: a combined accessor on `Pty` is discarded by **D38** (two lifetimes behind one accessor); `#[rustfmt::skip]` is an attribute whose only purpose is a line count; and taking an unrelated piece out of `lib.rs` to pay for two lines is the ratchet's sanctioned move but not honest when the delivery does not need the room.

**And a `mod` line is the same problem one level up.** Adding a module to the crate root costs `lib.rs` exactly one production line, which the zero-tolerance ratchet refuses. The way through, used by the delivery that split the notices out of `painter.rs`: declare the new module as a **child** of the module it came from (`painter/notices.rs`, declared from `painter.rs`), which pays the line in a file that has room. `painter/blocks.rs` was already the precedent.

## Where it lives

`crates/app/tests/shape.rs` holds the ratchet (`OVER_CEILING_TODAY`, zero tolerance, and `no_entry_of_the_ratchet_is_stale` asserting recorded **==** real). The call this was measured on is `Pane::pump` in `crates/app/src/lib.rs`; the value that fixed it is `Silences` in `crates/app/src/pty_output.rs`. There is no `rustfmt.toml` in the repo, so every default applies as shipped.
