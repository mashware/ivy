---
id: feat_gentle-native-tasks_1hj07x
slug: gentle-native-tasks
name: Gentle projects its ordinary TUI state into its owning Ivy panel
type: feature
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-27T22:15:00.757Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- resources/agent-integrations/gentle/owner.ts
- resources/agent-integrations/gentle/projection.ts
- docs/02-decisions.md
- docs/05-roadmap-historical.md
symbols:
- SessionOwner
- projectSnapshot
- currentSnapshot
content_hashes:
  resources/agent-integrations/gentle/owner.ts: sha256:c14213dd33c19ba39193895de1c1b18e08c1f151d2a9f7a7fdcc056229dba65c
  resources/agent-integrations/gentle/projection.ts: sha256:aa29d696f67a25ea0b6b2ce42ad9004a59ffe0c62773f21f93b1fdc20e320a1e
  docs/02-decisions.md: sha256:36358a103276f47511b988a4dbea4684b9fc367d2fa7abeed6246eb9bf8280f7
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- gentle
- rpc
- helpers
- ownership
- testing
---

## What it does

Gentle's complete TUI remains the working surface in an ordinary Ivy console. With the integration enabled and an explicit launch, Ivy supplies its installed extension without changing client authentication, provider settings or profiles. The session-bound owner reads the versioned native service and projects producer-declared activity, tasks, helpers, jobs, questions and changes into that console's existing panel. Questions and commands stay in the TUI; consumption stays in Ivy's existing usage display.

The inherited authenticated launch association and native session identity bind publication to its owner. Missing capability, bounded/clipped state and observation failure remain explicit. A quiet source timestamp or a disappearing helper row is not completion. Disablement and terminal ownership failures stop observation without ending console input; recovery requires another explicit launch. A supported session replacement uses acknowledged detach and a successor grant rather than guessing from focus or paths.

#325 established ordinary-TUI source/ownership feasibility; #328 delivered installed activation and lifecycle. #324 retired the separate conversation and its exclusive process/Board/review graph. The older 5.1.0 private-RPC helper snapshots, event sequences and two-client cancellation observations below are historical evidence, not current adapter transport rules or final real Codex account/native macOS/Windows acceptance.

## Where it lives

resources/agent-integrations/gentle/owner.ts — SessionOwner owns current service observation and publication lifecycle.
resources/agent-integrations/gentle/projection.ts — projectSnapshot and currentSnapshot project and admit the owning session's declared snapshot.
docs/02-decisions.md — D131 enablement/launch, D133 historical retirement and D139 owning panel.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.


## Historical private-RPC evidence (27 November 2026)

The retired RPC receiver observed that Gentle Shell 5.1.0 projected at most 50 helpers through both list_subagents and agents_update. These are full snapshots of the active native owner, so a missing helper cannot be interpreted as completed. The former client's private RPC pipe established session ownership; helper names can repeat across independent sessions.

The observed desktop event sequence was shared by all event types. Gaps between helper updates are normal, and a native session switch restarts the sequence and may publish replacement events before its receipt. Reset pending requests and sequence state at that ownership boundary. A newer full helper push supersedes both an outstanding list response and its timeout: protecting against the late response alone still lets a missing response mark newer state unavailable.

Capability advertisement is insufficient evidence that an owner exists. A real Pi host loading only the Desktop extension advertises list_subagents but answers agents_unavailable. Preserve the last-known snapshot with an explicit unavailable or disconnected indication when observation fails.

Historical evidence: issue #298 monitor regressions, independent owner/reset and late-timeout tests, and a successful two-client Gentle 5.1.0 probe where A cancelled while B stayed running and completed independently.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/transport/helpers.rs — Monitor and Snapshot; crates/app/src/chrome/gentle_task/transport/process.rs — owner-generation coalescing; prototypes/gentle-rpc/helpers.py — real two-client probe.
