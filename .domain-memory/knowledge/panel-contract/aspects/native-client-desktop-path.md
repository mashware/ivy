---
id: asp_native-client-desktop-path_gzk5fy
slug: native-client-desktop-path
name: Native client discovery must account for desktop and shell environment differences
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-19T12:42:23.485Z'
updated_at: '2026-11-30T10:31:10.926Z'
last_verified: '2026-11-30T10:31:10.926Z'
file_paths:
- crates/app/src/client_attestation/programs.rs
- crates/app/src/panel/overlay/tests.rs
- docs/02-decisions.md
symbols:
- discover
- resolve_launch
- native_claude_outside_desktop_path_admits_hook_and_clears_wait
content_hashes:
  crates/app/src/client_attestation/programs.rs: sha256:3d252d496ceab39261b3e3675488fd1bf715ab3f717996cf92c1a1800f3024d1
  crates/app/src/panel/overlay/tests.rs: sha256:4ba44f8e8dc3defaba1d808c54ba0dbacb50b0bbe873a4b3005ee9d967d80e6d
  docs/02-decisions.md: sha256:420788d30a2c673330e37113abb4e88e955df311ccaa19e1b9ffa12207a1525e
tags:
- native-clients
- hook-publication
- environment
- regression-testing
feature_id: feat_panel-contract_8y2gc0
---


## What it does

A desktop application's PATH is not evidence of what its interactive shell can launch: shell startup can add native user installations after Ivy starts. A supported client can hold its panel yet lack the native witness required for descendant hook publications. Adding source labels or copying pane identity cannot substitute for that witness. Recognize a bounded installation candidate while retaining exact canonical executable, native peer ancestry, foreground, lifetime and same-invocation checks.

Tests that inject already-recognized programs bypass this discovery boundary. Cover at least one native-installation discovery through actual socket peer/PTY ancestry and assert the observable effect (a hook clears waiting attention); remove only the discovery fallback to prove the test fails. Unsupported existing PATH candidates must retain precedence rather than silently choosing another installation.

## Where it lives

Issue 142, verified 2026-11-19 on Linux with native Claude 2.1.328. Live Ivy PATH omitted ~/.local/bin while its foreground Claude invocations used that directory. The same compiled discovery source failed under desktop PATH and succeeded under console PATH. The fix's discovery and socket/PTY regression failed when the fallback was removed, and passed after restoration. Native macOS and the installed desktop/Claude hook cycle were not verified.
