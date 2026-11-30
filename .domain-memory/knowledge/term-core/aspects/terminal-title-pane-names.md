---
id: asp_terminal-title-pane-names_d0v7md
slug: terminal-title-pane-names
name: Follow explicit terminal titles without treating them as canonical session identity
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-08T18:56:12.993Z'
updated_at: '2026-11-30T20:08:39.698Z'
last_verified: '2026-11-30T20:08:39.698Z'
file_paths:
- crates/term-core/src/screen.rs
- crates/term-core/src/screen/title.rs
- crates/app/src/pane_view.rs
- docs/02-decisions.md
- docs/08-configuration.md
symbols:
- Screen::terminal_title
- pane_view::display_label
content_hashes:
  crates/term-core/src/screen.rs: sha256:032b70298a589df6ed03785adb07d1001fc61eb81e81ec864e91d1af0e7bddb4
  crates/term-core/src/screen/title.rs: sha256:928becf4e7b0c72b9ed816621dc785d45335763b2d5931d2fbd967a517190a9d
  crates/app/src/pane_view.rs: sha256:a2f5c5083eb5df3359f4a780da6204e9688ad6a57a438505f2a7f0955b114d8a
  docs/02-decisions.md: sha256:ada5da125e9390dbbd0beac7958ac3fbe0691a2ade3ed5580b1b84a4d53de7ca
  docs/08-configuration.md: sha256:3bf59748a0846cbd40e589881529480d88e6ebdf9cac99c09d8488468b096c3b
tags:
- terminal-title
- pane-names
- session-identity
feature_id: feat_term-core_nx0g1r
---


## What it does

The user explicitly accepted client-published terminal titles, including prefixes and
shortening, for pane naming. These are producer declarations, not inferred TUI state or
authenticated session identity. A nonblank manual pane label wins; received titles remain
transient because layout restore launches fresh programs. This avoids per-client private-file
readers and adapters when a shared title protocol meets the requested behavior. Silent process
exit is not a title reset and must not be guessed from unrelated output.

## Where it lives

Decision D69, feature #334. Evidence: explicit user choices and desktop/client acceptance on
2026-11-08; standard parser title events exercised by six new core tests and pane behavior by
synthetic UI/PTY tests. Codex, Claude Code and OpenCode formatting/configuration limits are
documented in docs/08-configuration.md. User confirmed the real desktop and client checklist; no
screenshot or measured performance claim.
