---
id: asp_panel-get-off-frame_hdtrye
slug: panel-get-off-frame
name: Configured panel_get reads committed state off-frame
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-19T17:44:49.260Z'
updated_at: '2026-11-30T20:08:01.366Z'
last_verified: '2026-11-30T20:08:01.366Z'
feature_id: feat_panel-contract_8y2gc0
file_paths:
- crates/app/src/panel/document.rs
- crates/app/src/control.rs
- crates/panel-control/src/listener.rs
- docs/02-decisions.md
- docs/04-panel-contract.md
symbols: []
tags:
- panel-get
- off-frame
- recovery
content_hashes:
  crates/app/src/panel/document.rs: sha256:077e5fa32e7bfe1488f516cb95692196f3bd35fffa864ff27902fe007694e5e1
  crates/app/src/control.rs: sha256:d93a11f685ed509df9c1f8ea920efa4b14c3688dc82812bc2a1c20c06bbf13ec
  crates/panel-control/src/listener.rs: sha256:eb77726a0301f3542e513c1af0c7de11d9199afa9c6fc1acd56a287afbc11ec8
  docs/02-decisions.md: sha256:ada5da125e9390dbbd0beac7958ac3fbe0691a2ade3ed5580b1b84a4d53de7ca
  docs/04-panel-contract.md: sha256:8cb5d744bbb07a2e40955731cdadfc2e1931c1e3e2876195e726d5f26049e6fe
---


## What it does

On the configured off-frame reader path, `panel_get` is the producer's recovery path after restart or context loss, so its availability cannot depend on the desktop scheduling an interface pass. A minimised or occluded window may run no pass at all: queueing the read with writes made an already-present document time out after five seconds precisely when re-attachment mattered most.

The consistency boundary is the last document the pane has committed, not what a connection has merely queued. On the configured off-frame reader path, a read clones one immutable committed panel under a short lock and serializes it after releasing the lock, so it sees one complete old or new version and never exposes a write that the interface has not accepted or painted. Reads on that path take no hold, do not wake the window, and do not weaken the pane's `PANEL_ID` boundary. The legacy channel API also supports an owner-answered compatibility path that queues panel_get; the off-frame guarantee does not describe that path.

Closure has a deliberate admission rule: a read that acquires the pane capability before close may finish, while a later acquisition receives `this pane is gone`. The interface must never wait for ceiling-sized serialization or socket output. Because an admitted callback can finish after its pane leaves the tree, read/refusal counts and the largest serialized size are held in one window-level accumulator; the final report closes admission and waits only for admitted callbacks, not their replies.

The size-dependent cost is therefore measured as an off-frame callback, never inferred by subtracting frame batches. On AMD Ryzen AI 9 365 in five release runs, 47 bytes took 740 ns–1.018 µs, 260,110 bytes took 375.612–382.219 µs, and eight concurrent ceiling readers took 348.261–361.043 µs per callback with 98.411–108.150 ms wall time for 2,000 callbacks. Batch V proves execution and accounting only; it is not a latency measurement.

## Where it lives

D49 records the decision and its discarded alternatives. `panel/document.rs` owns the immutable committed snapshot and weak lifetime capability; `control.rs` supplies window-level read accounting; `panel-control/listener.rs` answers the read on the connection thread; close and report paths preserve the admission and accounting boundary. The current contract and decision documents are docs/04-panel-contract.md and docs/02-decisions.md. This record was recovered from the active local index during the #302 review; its source Markdown was absent and had no tracked history.
