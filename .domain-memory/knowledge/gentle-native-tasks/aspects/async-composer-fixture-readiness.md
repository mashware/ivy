---
id: asp_async-composer-fixture-readiness_1k1emr
slug: async-composer-fixture-readiness
name: A visible reply does not establish helper-dependent composer geometry
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-01T17:35:56.474Z'
updated_at: '2026-12-01T17:35:56.474Z'
last_verified: '2026-12-01T17:35:56.474Z'
file_paths:
  - crates/app/src/chrome/gentle_task/conversation_view/tests.rs
  - crates/app/src/chrome/gentle_task/conversation_view.rs
  - crates/app/src/chrome/gentle_task/view.rs
  - crates/app/src/chrome/gentle_task/transport/helpers.rs
symbols:
  - native_transcript_composer_and_neighbor_console_own_their_input_under_flood
  - helper_rows
content_hashes:
  crates/app/src/chrome/gentle_task/conversation_view/tests.rs: sha256:1bc50c27b6c77e59703bbb6e3de5fce42f8d17d7821d5e224b5eb1353f32758c
  crates/app/src/chrome/gentle_task/conversation_view.rs: sha256:c4043e26582d7317f989859ad57db64e0bf21ff82fee678574eb2297b98b9d3e
  crates/app/src/chrome/gentle_task/view.rs: sha256:c94c8ca97c88e219424dffcaac42e1d9083e706cfe0ea5731574303bf6c8d472
  crates/app/src/chrome/gentle_task/transport/helpers.rs: sha256:7f62067af5eaff937baca76ba137cf5870f1373e5ec8a513701dad78e6d4107e
tags:
  - testing
  - gentle
  - async
  - input
  - regression-oracles
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

A Gentle session can publish its reply and settled event before its independent helper-discovery response arrives. That first visible reply therefore does not establish stable geometry for later pointer-driven fixture input. A genuine commands=[] receipt adds an unavailable-helper label above the composer; an old hint coordinate can miss the editor even while conversation-level ownership stays true.

For synthetic pointer journeys that are not testing startup itself, synchronize the fixture-owned helper observation early, before lengthy flood checks and before measuring pointer targets. Keep actual pointer/text events and exact independent child receivers; assigning focus or checking conversation ownership would disguise a missed click. Use a file handshake around the real helper reply to force the scheduling boundary, rather than a guessed delay.

Evidence from 1 December 2026: paired real-process/frame controls moved the hint from [494.6,496.5] to [494.6,519.5]. The stale-coordinate path failed the empty-draft assertion; the current-coordinate path passed full session/neighbor receiver checks with production unchanged. A child receiver mutation separately failed the exact bytes assertion. These experiments establish the valid race, not the exact scheduling of the historical intermittent run.

## Where it lives

crates/app/src/chrome/gentle_task/conversation_view/tests.rs — native_transcript_composer_and_neighbor_console_own_their_input_under_flood: actual helper response handshake and exact independent receivers.
crates/app/src/chrome/gentle_task/conversation_view.rs — composer placement after optional helper observations.
crates/app/src/chrome/gentle_task/view.rs — helper_rows: the unavailable-helper label.
crates/app/src/chrome/gentle_task/transport/helpers.rs — the actual command-list response becomes an unavailable snapshot.
