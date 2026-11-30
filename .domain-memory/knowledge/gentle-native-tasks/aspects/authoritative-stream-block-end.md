---
id: asp_authoritative-stream-block-end_3nxg1v
slug: authoritative-stream-block-end
name: >-
  Gentle block ends are authoritative and initial snapshots must keep block
  identity
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-30T09:13:51.695Z'
updated_at: '2026-11-30T09:13:51.695Z'
last_verified: '2026-11-30T09:13:51.695Z'
file_paths:
  - crates/app/src/chrome/gentle_task/transport/conversation.rs
  - prototypes/gentle-rpc/conversation.py
symbols:
  - 'ConversationStore::observe'
  - 'Display::observe'
  - 'Display::poll'
content_hashes: {}
tags:
  - gentle
  - streaming
  - block-identity
  - test-disguise
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

Pi AI 1.6.1 defines block-end content as authoritative. Its OpenAI Responses adapter replaces accumulated text from response.output_item.done before emitting text_end, and its Pi-messages consumer assigns event.content. A retained Gentle Shell 5.1.0/Pi 1.6.1 wire trace contains a nonempty message_start snapshot followed by the same first delta: displayed reconstruction can duplicate a prefix even when final text equals the concatenated deltas.

Initial assistant snapshots can also contain several blocks because upstream partial response objects are shared live state. Flattening that snapshot into index zero makes per-block final replacement erase or duplicate neighbors. Preserve producer content indices from initial admission.

Test the already-populated production cache after text_end and before message_end, including both initial-block completion orders, empty/repeated finals and bounded Unicode text. Whole-message reconciliation and empty-start fixtures hide these mismatches.

Evidence, 30 November 2026: integrity-verified Pi AI 1.6.1 types.d.ts, pi-messages.js and openai-responses-shared.js; retained Gentle 5.1.0 trace; six text_end regression witnesses fail when final admission is removed, including captured prefix duplication and initial-block neighbor preservation.

## Where it lives

crates/app/src/chrome/gentle_task/transport/conversation.rs: ConversationStore::observe, Display::observe, Display::poll and text_end_* cache-effect regressions; prototypes/gentle-rpc/conversation.py.
