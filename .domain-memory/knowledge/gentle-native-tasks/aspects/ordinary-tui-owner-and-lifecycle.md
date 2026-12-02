---
id: asp_ordinary-tui-owner-and-lifecycle_cpawv0
slug: ordinary-tui-owner-and-lifecycle
name: >-
  Bind ordinary Gentle TUI panel state inside its owner process and separate
  quiet snapshots from liveness
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-02T12:53:30.027Z'
updated_at: '2026-12-02T19:55:38.187Z'
last_verified: '2026-12-02T19:55:38.187Z'
file_paths:
  - prototypes/gentle-tui/panel-proof.ts
  - prototypes/gentle-tui/probe.py
  - prototypes/gentle-tui/evidence.json
  - resources/agent-integrations/gentle/owner.test.ts
  - prototypes/gentle-panel-adapter/evidence/linux-desktop.json
  - prototypes/gentle-panel-adapter/evidence/foreign-holder.json
  - prototypes/gentle-panel-adapter/evidence/receiver-readbacks.json
symbols: []
content_hashes:
  prototypes/gentle-tui/panel-proof.ts: sha256:39de0e31c3887236807d007fe958a19e80c17b5ee167c6381ee2e08a9023b2ab
  prototypes/gentle-tui/probe.py: sha256:1484b92db5fbfe6ebd070a63008f2d7aeaab327c2867f55b9928e09f5956e9e7
  prototypes/gentle-tui/evidence.json: sha256:ecef50261506ab2e9abb72ec0d5907d904b9ffb30c24025cb4f378c12560eca3
  resources/agent-integrations/gentle/owner.test.ts: sha256:ffeeae36c0f642da02af22e46eec21345b96e548789de356a36ec28f909de09e
  prototypes/gentle-panel-adapter/evidence/linux-desktop.json: sha256:966569ceb3ec998ba9096dfead3a2719ab15cfdf636c8e2bed3a4d88ff3ecbbb
  prototypes/gentle-panel-adapter/evidence/foreign-holder.json: sha256:968ff363cf9befd9ec890ff34447633bbd0ef9c26ba62b4ec74ad1cc7014b0a5
  prototypes/gentle-panel-adapter/evidence/receiver-readbacks.json: sha256:f9fc6aef930d1530a01bd6d4a4a691f9a0a5674d91b8fc564df82cdbd8ad9130
tags:
  - gentle
  - tui
  - ownership
  - lifecycle
  - testing
  - panel
feature_id: feat_gentle-native-tasks_1hj07x
---

## What it does

Gentle Shell 5.1.0 / Pi 1.6.1 ordinary TUI exposes a session-bound desktop service without Ivy pane identity. Bind the service to the inherited pane endpoint inside its owning process rather than selecting a destination by feed path, working directory or current focus. The #325 two-console Linux/X11 proof used distinct real session/pane identities, actual panel readback and independent keyboard receipts; five deliberately broken variants detected wrong session, ignored holder refusal, idle-as-done, omitted job projection and omitted genuine helper receipt.

Feed timestamps suppress unchanged snapshots. Graceful shutdown removes the producer files, while a killed process can retain them. Neither a quiet source timestamp nor retained/disappearing file establishes task completion or production liveness. Keep explicit process/lifetime evidence separate, and do not invent completion from absence in a bounded list. Another panel holder's refusal stops the proof's publication until explicit release; the installed adapter treats refusal as terminal and does not retry after release.

Pi /new reloads extensions. A delayed editor diagnostic through the previous ExtensionContext can throw before the next session_start; cancel or guard asynchronous context reads during disposal. The #325 proof records extension disposal/rebinding and distinguishes graceful exit from a killed owner. Its recorded f7061d2f app/bridge established virtual Linux/X11 behavior, not native macOS/Windows acceptance or a production heartbeat/reconnect implementation.

Installed Pi 1.6.1 awaits extension session_shutdown handlers before replacing the native session; new/resume/fork/reload are distinct from quit. This allows acknowledged detach to park successor authority before old helper teardown. Watch replacement notification may precede or follow detach acknowledgment, but an uncertain acknowledgment cannot preserve authority.

The installed #328 Linux journey confirms /new by fresh observation plus reset current-session rows and absence of lost-observer text. Checking phase=Gentle alone can accept a retained unavailable document. Quiet liveness requires successful current service reads rather than cached timestamps; holder refusal remains terminal, including after the other holder releases.

## Where it lives

Historical #325 proof: prototypes/gentle-tui/panel-proof.ts, probe.py, evidence.json and README.md. Production ordering/clock/late-callback witnesses: resources/agent-integrations/gentle/owner.test.ts. Installed #328 Linux receipts: prototypes/gentle-panel-adapter/evidence/linux-desktop.json, foreign-holder.json and receiver-readbacks.json. Product/test source6c6a2be1 is unchanged in behavior by later evidence/test-scope/wait-comment commits. These exact-hash, isolated Linux journeys do not establish native macOS/Windows GUI or real-account epic acceptance.
