---
id: asp_async-composer-fixture-readiness_1k1emr
slug: async-composer-fixture-readiness
name: A visible reply does not establish helper-dependent composer geometry
type: aspect
status: archived
superseded_by: null
confidence: 80
created_at: '2026-12-01T17:35:56.474Z'
updated_at: '2026-12-03T10:51:38Z'
last_verified: '2026-12-03T10:51:38Z'
file_paths:
- docs/05-roadmap-historical.md
symbols: []
content_hashes:
  docs/05-roadmap-historical.md: sha256:a158785f0251ff880f23fa685a016b73758aff2839f0f624aa98ec00838e4c11
tags:
- testing
- gentle
- async
- input
- regression-oracles
feature_id: feat_gentle-native-tasks_1hj07x
---

## Scope after retirement

Retired-only composer fixture evidence. The standalone conversation, its helper-dependent composer geometry and its exact witnesses were retired on 3 December 2026 under #324. The dated observations below preserve a testing lesson; they do not describe an available control.

Historical provenance: docs/05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026.


## Historical lesson and evidence

A Gentle session can publish its reply and settled event before its independent helper-discovery response arrives. That first visible reply therefore does not establish stable geometry for later pointer-driven fixture input. A genuine commands=[] receipt adds an unavailable-helper label above the composer; an old hint coordinate can miss the editor even while conversation-level ownership stays true.

For synthetic pointer journeys that are not testing startup itself, synchronize the fixture-owned helper observation early, before lengthy flood checks and before measuring pointer targets. Keep actual pointer/text events and exact independent child receivers; assigning focus or checking conversation ownership would disguise a missed click. Use a file handshake around the real helper reply to force the scheduling boundary, rather than a guessed delay.

Evidence from 1 December 2026: paired real-process/frame controls moved the hint from [494.6,496.5] to [494.6,519.5]. The stale-coordinate path failed the empty-draft assertion; the current-coordinate path passed full session/neighbor receiver checks with production unchanged. A child receiver mutation separately failed the exact bytes assertion. These experiments establish the valid race, not the exact scheduling of the historical intermittent run.

## Former implementation (historical)

crates/app/src/chrome/gentle_task/conversation_view/tests.rs — native_transcript_composer_and_neighbor_console_own_their_input_under_flood: actual helper response handshake and exact independent receivers.
crates/app/src/chrome/gentle_task/conversation_view.rs — composer placement after optional helper observations.
crates/app/src/chrome/gentle_task/view.rs — helper_rows: the unavailable-helper label.
crates/app/src/chrome/gentle_task/transport/helpers.rs — the actual command-list response becomes an unavailable snapshot.
