---
id: asp_user-facing-text-is-ascii-comments-are-not_snjgr6
slug: user-facing-text-is-ascii-comments-are-not
name: The Spanish detector for user-facing messages is «non-ASCII», so a correct English sentence
  with an em dash fails it — and only once somebody lists that file
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-11T20:22:32.737Z'
updated_at: '2026-11-30T10:26:43.500Z'
last_verified: '2026-11-30T10:26:43.500Z'
file_paths:
- crates/app/src/settings.rs
- crates/app/src/keyboard.rs
symbols:
- no_layout_or_watcher_message_was_left_in_spanish
- DRAWN_RULE
- HeldPaste::sentence
content_hashes:
  crates/app/src/settings.rs: sha256:80ec1c2a9202f1f01c4a49ec003fefda648e80f9a07f4f5d9116aa1973f22ae9
  crates/app/src/keyboard.rs: sha256:2be24bba7f8a0da42ccb769579e2dbc267239b7b5abba4f67765c82651d3e233
tags:
- d27
- guards
- messages
feature_id: feat_migration-to-english_xnx8mc
---


## What it does

The sentence guard rejects non-ASCII sentence characters except the report rule and the explicitly allowed Board symbols (`· ✓ ▸ ▾ ▴ ↗ ○ ⎇`); it also checks a closed list of Spanish words. The #302 review verified those exceptions in `crates/app/src/settings.rs`. The em-dash incident below records the earlier failure and decision.

That is a deliberate over-approximation and it works. The consequence to know **before writing any message**:

> **`—` is forbidden in a string literal a person will read, while the same character is the house style in every comment around it.** Two registers in one file, enforced for one of them.

And it is enforced **only for the files somebody remembered to list**. The held-paste notice in `keyboard.rs` carried an em dash from the milestone that wrote it, and nothing had ever checked, because `keyboard.rs` was not in that walk's list. Adding it — which a later module split forced — turned a silent violation into a red suite, in a delivery that had nothing to do with it. See [[the-sixth-list-lives-in-production-code]].

**The cheaper-looking alternative is worse**: exempting the em dash (`DRAWN_RULE` is the precedent for an exception) weakens one of the three signals the detector runs on, for every walked file at once, to save two characters in one sentence. It was put to the user with both options on the table and rejected.

## Where it lives

`crates/app/src/settings.rs`, inside `#[cfg(test)] mod tests` — `DRAWN_RULE`, the `SOURCES` array, and the assertion that names the offending literal. The message that failed is `HeldPaste::sentence` in `crates/app/src/keyboard.rs`.
