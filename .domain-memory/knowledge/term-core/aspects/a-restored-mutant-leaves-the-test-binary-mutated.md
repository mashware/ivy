---
id: asp_a-restored-mutant-leaves-the-test-binary-mutated_xy57h6
slug: a-restored-mutant-leaves-the-test-binary-mutated
name: 'Restoring a mutant with mv leaves the test binary mutated: the restored file
  is older than the artifact, so cargo does not rebuild'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-25T15:18:55.151Z'
updated_at: '2026-11-30T14:56:19.419Z'
last_verified: '2026-11-30T14:56:19.419Z'
file_paths:
- crates/app/src/panel/driving.rs
- scripts/measure-frame.sh
- scripts/measure-usage-queries.py
- scripts/tests/test_measure_usage_queries.py
symbols:
- build_identity
content_hashes:
  crates/app/src/panel/driving.rs: sha256:65ae5580c61e67253fafcaecfa9d8c8fd50e6cad63ce322c910e7c127c014b56
  scripts/measure-frame.sh: sha256:51f706007aea8fc98bf48f601610eb06ac771e23afebd1f42bb94e6747202b72
  scripts/measure-usage-queries.py: sha256:e043d1cb1c78140ff0f06caf037ab87523b41b9901aea7d3bfd12e83ce0c444d
  scripts/tests/test_measure_usage_queries.py: sha256:2c525e38f5945f6d4f93301b4616d7e49e2c0c127fcaf23bbb671626314f96e3
tags:
- testing
- mutation
- cargo
- measurement
feature_id: feat_term-core_nx0g1r
---

## What it does

A mutation loop of the shape `cp f f.orig; sed -i … f; cargo test; mv f.orig f` leaves the **test binary** built from the mutant. The restored file carries the `.orig` copy's mtime, taken BEFORE the mutant was compiled, so it is older than the artifact and cargo's mtime fingerprint sees nothing to rebuild. The next ordinary `cargo test` runs the mutant.

Measured in #248: after a mutation round the full suite failed on the AC1 test with the mutant's own error string (`Failed("half")`) while `git status` was clean and a grep of the source found nothing. For a file pulled in with `include_str!` (the measure script, read by `crates/app/tests/batches.rs`) it can go the other way: a test passes on a mutant the source no longer has.

**The verdicts of the round stay valid** — each `sed -i` gives the mutant a fresh mtime, so each mutant is compiled. What is wrong is the state left behind.

**The fix: `touch` every restored file.** `cp -p` is not the fix: it preserves the old time. Pair it with the checkout card's rule (commit, then mutate, then restore) and `git status --porcelain` empty before and after.

## Shared-target comparison witness (#291, 2026-11-30)
Two distinct baseline/corrected source trees built into the shared Cargo target resolved to the identical baseline executable SHA256; Cargo reported fresh:true for the corrected manifest. All six resulting auxiliary timings were retained as invalid for before/after comparison. A source checksum in a report does not bind an unverified cached executable to that source.

The benchmark launcher isolates its target directory by checkout path and compiled input bytes, then records the actual executable checksum. Include compile-time data as well as Rust: pricing embeds src/claude_prices.json, so a Rust-only hash misses catalog changes. Hash the crate source tree, manifests, lockfile, toolchain and optional build script. Preserve-mtime witnesses for Rust and JSON, and identical bytes in separate checkouts, distinguish this from Cargo's timestamp cache. Three mutants that ignore contents, checkout identity or compiled data are detected. Fresh isolated native builds produced distinct executable checksums; this establishes build identity, not performance acceptance.

## Where it lives

Any mutation script over this workspace; the round-2 script of #248 touches restored files. Also scripts/measure-usage-queries.py (isolated build_identity and executable checksum) and scripts/tests/test_measure_usage_queries.py (preserved-mtime Rust/catalog and checkout witnesses).
