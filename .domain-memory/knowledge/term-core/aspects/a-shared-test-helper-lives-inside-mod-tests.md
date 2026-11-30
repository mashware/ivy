---
id: asp_a-shared-test-helper-lives-inside-mod-tests_wygfef
slug: a-shared-test-helper-lives-inside-mod-tests
name: A test helper shared by several `app` modules lives at `src/tests/<name>.rs`, declared inside
  `lib.rs`'s `mod tests` — and `shape.rs` still holds it, with two traps
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-28T21:23:09.716Z'
updated_at: '2026-11-30T10:29:52.483Z'
last_verified: '2026-11-30T10:29:52.483Z'
file_paths:
- crates/app/tests/shape.rs
- crates/app/src/tests/markdown.rs
- crates/app/src/lib.rs
symbols:
- every_impl_header_is_one_the_type_walk_can_read
- production_lines
content_hashes:
  crates/app/tests/shape.rs: sha256:623c1068240174e77cae098123a10d5e67155b73e67765c03dbd5580b9597765
  crates/app/src/tests/markdown.rs: sha256:bd5264597b28399d70a6bd7537429ef2c83de09df83b24cf455341bf75c4ba36
  crates/app/src/lib.rs: sha256:71f680d1eb63bce74513252e59d4cbb370074d074fab378619d8242ab298cb68
tags:
- d28
- shape
- test-helpers
feature_id: feat_term-core_nx0g1r
---


## What it does

**Where to put a `#[cfg(test)]` helper that several modules of `app` need**, measured on #149 in September 2026. The answer is `pub(crate) mod <name>;` declared **inside** `lib.rs`'s `mod tests`, with its file at `src/tests/<name>.rs`, reached as `crate::tests::<name>`. It costs `lib.rs`'s D28 ratchet **zero** lines, because `production_lines` stops at the first `mod tests`. The alternatives, `#[cfg(test)] mod x;` at the crate root or a child of one module, add lines to a counted file.

**Two traps of `tests/shape.rs` that the file still falls into:**

1. **The type walk refuses `impl<'a> T<'a> {`.** `every_impl_header_is_one_the_type_walk_can_read` fails. A helper type with a lifetime parameter must own its data (`markdown::Table` holds `Vec<String>`) or become free functions. A struct with lifetimes but **no** `impl` (`markdown::Fenced<'a>`) passes.
2. Without a leading inner `#![cfg(test)]` attribute, a helper file with no inner `mod tests` is counted as production against the module and type ceilings. A leading inner `#![cfg(test)]` excludes the entire test-only file. The original helper incident predated that exception.

The new file still has to go on every file list (see [[the-sixth-list-lives-in-production-code]]): shape `MODULES`, prose `SOURCES` with its comment-line floor, scripts `MODULES`, and both glossary lists.

## Where it lives

`crates/app/src/tests/markdown.rs` (document tables by header, fenced blocks), declared at the top of `mod tests` in `crates/app/src/lib.rs`. The walks are `production_lines` and `impl_blocks` in `crates/app/tests/shape.rs`.
