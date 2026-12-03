---
id: asp_native-client-desktop-path_gzk5fy
slug: native-client-desktop-path
name: Native client discovery must account for desktop and shell environment differences
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-19T12:42:23.485Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- crates/app/src/client_attestation/programs.rs
- crates/app/src/panel/overlay/tests.rs
- docs/02-decisions.md
- crates/app/src/chrome/gentle.rs
- docs/05-roadmap-historical.md
symbols:
- discover
- resolve_launch
- native_claude_outside_desktop_path_admits_hook_and_clears_wait
- resolve
content_hashes:
  crates/app/src/client_attestation/programs.rs: sha256:3d252d496ceab39261b3e3675488fd1bf715ab3f717996cf92c1a1800f3024d1
  crates/app/src/panel/overlay/tests.rs: sha256:4ba44f8e8dc3defaba1d808c54ba0dbacb50b0bbe873a4b3005ee9d967d80e6d
  docs/02-decisions.md: sha256:36358a103276f47511b988a4dbea4684b9fc367d2fa7abeed6246eb9bf8280f7
  crates/app/src/chrome/gentle.rs: sha256:d50f5fd899f26fcbd432a8484c2e81176b459d19e4a486dc4aa9c662aad14a75
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- native-clients
- hook-publication
- environment
- regression-testing
- gentle
feature_id: feat_panel-contract_8y2gc0
---

## What it does

A desktop application's PATH is not evidence of what its interactive shell can launch: shell startup can add native user installations after Ivy starts. A supported client can hold its panel yet lack the native witness required for descendant hook publications. Adding source labels or copying pane identity cannot substitute for that witness. Recognize a bounded installation candidate while retaining exact canonical executable, native peer ancestry, foreground, lifetime and same-invocation checks.

Tests that inject already-recognized programs bypass this discovery boundary. Cover at least one native-installation discovery through actual socket peer/PTY ancestry and assert the observable effect (a hook clears waiting attention); remove only the discovery fallback to prove the test fails. Unsupported existing PATH candidates must retain precedence rather than silently choosing another installation.

For an npm-installed client, discovering its command does not supply its interpreter: Gentle Shell 5.1.0 uses /usr/bin/env node. An absolute launcher ran with desktop Node but exited 127 without it, so a bounded user-directory fallback must not be presented as fixing every shell-environment difference. D131's 1 December 2026 amendment now resolves the selected Linux env-node launcher through an absolute Node invocation without rewriting PATH. The older missing-Node observation is historical, not an unresolved current launcher claim. A successful --version response alone does not establish integration or model readiness; require an actual client turn with isolated configuration.

## Where it lives

Issue 142, verified 2026-11-19 on Linux with native Claude 2.1.328. Live Ivy PATH omitted ~/.local/bin while its foreground Claude invocations used that directory. The same compiled discovery source failed under desktop PATH and succeeded under console PATH. The fix's discovery and socket/PTY regression failed when the fallback was removed, and passed after restoration. Native macOS and the installed desktop/Claude hook cycle were not verified.

Gentle: crates/app/src/chrome/gentle.rs supplies discovery and command construction for the current explicit ordinary launch. D131 preserves bounded candidate priority, Node lookup and invocation identity. Historical Linux evidence with Gentle Shell 5.1.0 / Pi 1.6.1 used a real npm HOME/.local prefix omitted from desktop PATH, with Node available: both former launch actions completed local-model turns in a project with spaces. The deleted gentle_task/transport/process.rs launched the separate RPC child afterward; that consumer was retired under #324 on 3 December 2026. The original resolver regression failed when fallback or priority was broken; that evidence does not establish native macOS/Windows acceptance.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.
