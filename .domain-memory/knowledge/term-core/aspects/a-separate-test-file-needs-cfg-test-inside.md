---
id: asp_a-separate-test-file-needs-cfg-test-inside_9kkd8t
slug: a-separate-test-file-needs-cfg-test-inside
name: 'A module''s tests kept in their own file count as production lines unless the file opens with
  #![cfg(test)]'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-17T21:02:08.775Z'
updated_at: '2026-11-30T10:30:17.309Z'
last_verified: '2026-11-30T10:30:17.309Z'
file_paths:
- crates/app/tests/shape.rs
- crates/app/src/sidebar/tests.rs
symbols: []
content_hashes:
  crates/app/tests/shape.rs: sha256:623c1068240174e77cae098123a10d5e67155b73e67765c03dbd5580b9597765
  crates/app/src/sidebar/tests.rs: sha256:60de6b3b9c992b9af67a182e60dcfbad773776ad9c3db487817ee765574fd4c7
tags:
- guards
- shape
- tests
feature_id: feat_term-core_nx0g1r
---


## What it does

`crates/app/tests/shape.rs` stops counting a module at its first `mod tests` block. A module whose
tests live in a separate file (`mod tests;` pointing at `src/sidebar/tests.rs`) gets that file
measured as a module of its own. All of its lines count against the 600-line ceiling, although
every one is test code.

The file escapes the count when it opens with the inner attribute `#![cfg(test)]`, as
`explorer/interaction_tests.rs` does
(`a_leading_inner_test_attribute_excludes_only_a_test_only_module`).

Evidence: `src/sidebar/tests.rs` reached 689 «production» lines in #93 PR 6 and turned
`no_module_is_over_its_ceiling` red. One line fixed it. See
[[a-shared-test-helper-lives-inside-mod-tests]].

## Where it lives

crates/app/tests/shape.rs; crates/app/src/sidebar/tests.rs
