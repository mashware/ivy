---
id: asp_the-manual-is-the-settings-parsers-test_zp2gmv
slug: the-manual-is-the-settings-parsers-test
name: The manual tests settings keys and examples with exact counts and accepted values
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-09T21:54:15.630Z'
updated_at: '2026-11-30T20:07:56.122Z'
last_verified: '2026-11-30T20:07:56.122Z'
file_paths:
- crates/app/src/settings.rs
- docs/08-configuration.md
symbols:
- apply
- the_document_publishes_keys_the_application_accepts
content_hashes:
  crates/app/src/settings.rs: sha256:80ec1c2a9202f1f01c4a49ec003fefda648e80f9a07f4f5d9116aa1973f22ae9
  docs/08-configuration.md: sha256:3bf59748a0846cbd40e589881529480d88e6ebdf9cac99c09d8488468b096c3b
tags:
- settings
- guards
- D26
feature_id: feat_term-core_nx0g1r
---


## What it does

The manual is executable input to the settings tests, so a documented key or example can fail the suite. A parser change without the corresponding manual row leaves the public contract unexercised by this guard.

As verified in #302, the key guard reads the Key column through `markdown::table`, requires exactly 20 rows, and requires each key to apply successfully with at least one of `#ff0000`, `14`, `on`, `tokyonight`, `none`, and `used`. An invalid-value error is not acceptance. These are representative accepted values; they do not prove every documented value.

The sibling examples guard requires exactly 26 configuration lines, parses each without warnings, and checks that each line changes settings except for `version`. When the manual changes, update the corresponding exact count and ensure a new key has an accepted test value. Consult the current guards for the maintained counts rather than carrying these #302 values into a later delivery.

The earlier guard used a header hook and floors and admitted invalid-value errors. The transferable reason for a count remains: a walk that silently stops finding its subject must have a number to disagree with. See [[a-guard-binds-only-when-a-number-forces-it]].

## Where it lives

`crates/app/src/settings.rs`, in the `mod tests` block, against `docs/08-configuration.md`'s `| Key |` table and its fenced example blocks.
