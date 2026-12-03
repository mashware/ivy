---
id: asp_changes-probe-home-is-not-worktree_94v930
slug: changes-probe-home-is-not-worktree
name: Gentle changes probes must keep HOME outside project roots
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:08.633Z'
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

Versioned reusable upstream observation from Gentle 5.1.0. The RPC probe and native changes receiver below were retired on 3 December 2026 under #324. Their HOME exclusion evidence does not establish current service acceptance or a clean repository.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.

 ## Historical lesson and evidence

Gentle 5.1.0 intentionally excludes HOME and broad user directories from session
changes roots. A real probe with the temporary worktree as HOME advertised
change capabilities but returned changes_unavailable; moving isolated profiles
outside the projects made both reads work. Unavailable is not evidence of a
clean repository.

## Former implementation (historical)

prototypes/gentle-rpc/conversation.py,
crates/app/src/chrome/gentle_task/transport/changes.rs
