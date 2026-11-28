---
id: asp_changes-probe-home-is-not-worktree_94v930
slug: changes-probe-home-is-not-worktree
name: Gentle changes probes must keep HOME outside project roots
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T22:02:08.633Z'
updated_at: '2026-11-28T22:02:08.633Z'
last_verified: '2026-11-28T22:02:08.633Z'
file_paths:
  - prototypes/gentle-rpc/conversation.py
  - crates/app/src/chrome/gentle_task/transport/changes.rs
symbols: []
content_hashes: {}
tags:
  - testing
  - review
feature_id: feat_gentle-native-tasks_1hj07x
---
 ## What it does

Gentle 5.1.0 intentionally excludes HOME and broad user directories from session
changes roots. A real probe with the temporary worktree as HOME advertised
change capabilities but returned changes_unavailable; moving isolated profiles
outside the projects made both reads work. Unavailable is not evidence of a
clean repository.

## Where it lives

prototypes/gentle-rpc/conversation.py,
crates/app/src/chrome/gentle_task/transport/changes.rs
