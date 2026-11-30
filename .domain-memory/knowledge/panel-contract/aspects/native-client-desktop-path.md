---
id: asp_native-client-desktop-path_gzk5fy
slug: native-client-desktop-path
name: Native client discovery must account for desktop and shell environment differences
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-19T12:42:23.485Z'
updated_at: '2026-11-30T20:09:01.644Z'
last_verified: '2026-11-30T20:09:01.644Z'
file_paths:
- crates/app/src/client_attestation/programs.rs
- crates/app/src/panel/overlay/tests.rs
- docs/02-decisions.md
- crates/app/src/chrome/gentle.rs
- crates/app/src/chrome/gentle_task/transport/process.rs
symbols:
- discover
- resolve_launch
- native_claude_outside_desktop_path_admits_hook_and_clears_wait
- resolve
content_hashes:
  crates/app/src/client_attestation/programs.rs: sha256:3d252d496ceab39261b3e3675488fd1bf715ab3f717996cf92c1a1800f3024d1
  crates/app/src/panel/overlay/tests.rs: sha256:4ba44f8e8dc3defaba1d808c54ba0dbacb50b0bbe873a4b3005ee9d967d80e6d
  docs/02-decisions.md: sha256:ada5da125e9390dbbd0beac7958ac3fbe0691a2ade3ed5580b1b84a4d53de7ca
  crates/app/src/chrome/gentle.rs: sha256:8a5fc4589de2c5abaee203df0110e8e67fcc9ec91b0ea4d8a41b3b9b4af6cc78
  crates/app/src/chrome/gentle_task/transport/process.rs: sha256:6419af76d945156f9632fe498a0ba119543fcb4c3cfa27ec350faebd0ae5e988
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

For an npm-installed client, discovering its command does not supply its interpreter: Gentle Shell 5.1.0 uses /usr/bin/env node. An absolute launcher ran with desktop Node but exited 127 without it, so a bounded user-directory fallback must not be presented as fixing every shell-environment difference. A successful --version response does not establish RPC initialization or model readiness; require an actual native-client turn with isolated configuration.

## Where it lives

Issue 142, verified 2026-11-19 on Linux with native Claude 2.1.328. Live Ivy PATH omitted ~/.local/bin while its foreground Claude invocations used that directory. The same compiled discovery source failed under desktop PATH and succeeded under console PATH. The fix's discovery and socket/PTY regression failed when the fallback was removed, and passed after restoration. Native macOS and the installed desktop/Claude hook cycle were not verified.

Gentle: crates/app/src/chrome/gentle.rs shares production candidate assembly between explicit task and console launches; gentle_task/transport/process.rs starts RPC afterward. Verified on Linux with Gentle Shell 5.1.0 / Pi 1.6.1 and a real npm HOME/.local prefix omitted from desktop PATH, with Node available. Both native launch actions completed local-model turns in a project with spaces. The child-process resolver regression failed when the fallback was removed and when either existing priority was reversed; native macOS/Windows acceptance remains deferred.
