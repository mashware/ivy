---
id: asp_desktop-diff-envelope-bounds_h1fczj
slug: desktop-diff-envelope-bounds
name: Desktop diffs require three distinct byte budgets
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:01:47.815Z'
updated_at: '2026-11-28T22:01:47.815Z'
last_verified: '2026-11-28T22:01:47.815Z'
file_paths:
  - crates/app/src/chrome/gentle_task/transport/wire.rs
  - prototypes/gentle-rpc/README.md
symbols: []
content_hashes:
  prototypes/gentle-rpc/README.md: 'sha256:aa839abe127afbdba5e3093c4291dfc9e3abddbfd589ab5662f836740c7b193c'
tags:
  - testing
  - review
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

Gentle desktop diff admission must distinguish decoded UTF-8 diff bytes, the decoded inner response, and the twice-encoded outer JSONL record. Only an exact pending diff response may use 256 KiB decoded diff and 2 MiB inner under the 4 MiB outer record; ordinary control stays 128 KiB. Exercise the production decoder at ASCII and escape-expansion boundaries: a generous outer line alone does not make a legal diff admissible.

## Where it lives

crates/app/src/chrome/gentle_task/transport/wire.rs, prototypes/gentle-rpc/README.md
