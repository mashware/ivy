---
id: asp_comment-walkers-read-code-literals_bb7cew
slug: comment-walkers-read-code-literals
name: 'The comment-walker guards scan text, not Rust: a block-comment opener in a string, a quote
  byte literal or a backticked name in a comment breaks them'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-20T17:25:08.224Z'
updated_at: '2026-11-30T10:31:22.240Z'
last_verified: '2026-11-30T10:31:22.240Z'
file_paths:
- crates/app/tests/prose.rs
- crates/app/tests/glossary.rs
- crates/app/src/viewer/highlight.rs
symbols:
- NOT_OURS
content_hashes:
  crates/app/tests/prose.rs: sha256:f6d71906980914c0837f1f445ccee4a33fdb9d29ef9044764b56dd4a50c8c974
  crates/app/tests/glossary.rs: sha256:a8a8a1e052bd6c7f45d3a58a858821e5dc70961ca1f5a6a93a1954db5d2d7215
  crates/app/src/viewer/highlight.rs: sha256:6a3dcad8980c12239cb8d942cf494376f989c03f067f64b10e9270967ca02f14
tags:
- guards
- tests
- comments
feature_id: feat_term-core_nx0g1r
---


## What it does

`crates/app/tests/prose.rs` and `glossary.rs` walk source text with hand-written scanners,
not a Rust parser. Three things written in ordinary code fail the build through them:

- a string literal holding a block-comment opener reads as an unclosed block comment;
- a byte literal of a double quote (`b'` + quote + `'`) reads as the start of a string;
- a backticked word in a comment (`x2`, `syntect`) reads as a citation of an identifier
  the crate must have, unless it is listed in `NOT_OURS`.

Spell such markers as escapes (`"/\x2a"`, `0x22`) behind a named constant, keep code-like
words out of backticks in comments, and add genuine foreign names to `NOT_OURS`.
Which lists a new module must be added to is the separate card
[[the-sixth-list-lives-in-production-code]].

Evidence: three guard failures while adding `viewer/highlight.rs` and its tests in
#159 PR #1.

## Where it lives

crates/app/tests/prose.rs, crates/app/tests/glossary.rs (NOT_OURS)
