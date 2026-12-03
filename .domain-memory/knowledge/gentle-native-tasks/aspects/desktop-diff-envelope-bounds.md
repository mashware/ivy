---
id: asp_desktop-diff-envelope-bounds_h1fczj
slug: desktop-diff-envelope-bounds
name: Desktop diffs require three distinct byte budgets
type: aspect
status: archived
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:01:47.815Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- docs/05-roadmap-historical.md
symbols: []
content_hashes:
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- testing
- review
feature_id: feat_gentle-native-tasks_1hj07x
---

## Scope after retirement

Retired-only standalone decoder policy, archived with #324 on 3 December 2026. Preserve the three-layer budgeting and escaping lesson below; the exact 256 KiB/2 MiB/4 MiB and ordinary 128 KiB limits do not define the ordinary-console adapter.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

Gentle desktop diff admission must distinguish decoded UTF-8 diff bytes, the
decoded inner response, and the twice-encoded outer JSONL record. Only an exact
pending diff response may use 256 KiB decoded diff and 2 MiB inner under the 4
MiB outer record; ordinary control stays 128 KiB. Exercise the production
decoder at ASCII and escape-expansion boundaries: a generous outer line alone
does not make a legal diff admissible.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/transport/wire.rs,
prototypes/gentle-rpc/README.md
