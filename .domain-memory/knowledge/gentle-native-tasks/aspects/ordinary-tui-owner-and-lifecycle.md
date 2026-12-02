---
id: asp_ordinary-tui-owner-and-lifecycle_cpawv0
slug: ordinary-tui-owner-and-lifecycle
name: Bind ordinary Gentle TUI panel state inside its owner process and separate quiet
  snapshots from liveness
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-02T12:53:30.027Z'
updated_at: '2026-12-02T12:53:30.027Z'
last_verified: '2026-12-02T12:53:30.027Z'
file_paths:
- prototypes/gentle-tui/panel-proof.ts
- prototypes/gentle-tui/probe.py
- prototypes/gentle-tui/evidence.json
symbols: []
content_hashes:
  prototypes/gentle-tui/panel-proof.ts: sha256:39de0e31c3887236807d007fe958a19e80c17b5ee167c6381ee2e08a9023b2ab
  prototypes/gentle-tui/probe.py: sha256:1484b92db5fbfe6ebd070a63008f2d7aeaab327c2867f55b9928e09f5956e9e7
  prototypes/gentle-tui/evidence.json: sha256:ecef50261506ab2e9abb72ec0d5907d904b9ffb30c24025cb4f378c12560eca3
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

Gentle Shell 5.1.0 / Pi 1.6.1 ordinary TUI exposes a session-bound desktop service without Ivy pane identity. Bind the service to the inherited pane endpoint inside its owning process rather than selecting a destination by feed path, working directory or current focus. The two-console Linux/X11 proof used distinct real session/pane identities, actual panel readback and independent keyboard receipts; five deliberately broken variants detected wrong session, ignored holder refusal, idle-as-done, omitted job projection and omitted genuine helper receipt.

Feed timestamps suppress unchanged snapshots. Graceful shutdown removes the producer files, while a killed process can retain them. Neither a quiet source timestamp nor retained/disappearing file establishes task completion or production liveness. Keep explicit process/lifetime evidence separate, and do not invent completion from absence in a bounded list. Another panel holder's refusal stops publication until explicit release.

Pi /new reloads extensions. A delayed editor diagnostic through the previous ExtensionContext can throw before the next session_start; cancel or guard asynchronous context reads during disposal. The proof records extension disposal/rebinding and distinguishes graceful exit from a killed owner. It proves virtual Linux/X11 behavior with the recorded f7061d2f app/bridge, not native macOS/Windows acceptance or a production heartbeat/reconnect implementation.

## Where it lives

prototypes/gentle-tui/panel-proof.ts consumes gentle-pi.desktop-session-service/v1 and publishes bounded state through the existing pane-scoped panel contract. prototypes/gentle-tui/probe.py drives real processes, input, ownership, refusal and lifecycle checks. prototypes/gentle-tui/evidence.json retains versioned bounded evidence; prototypes/gentle-tui/README.md provides reproduction and adapter limits. Detailed accepted receipts are in .claude/work/325-gentle-tui-panel-proof/evidence/review-fixed-2.
