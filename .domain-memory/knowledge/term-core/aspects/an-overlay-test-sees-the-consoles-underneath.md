---
id: asp_an-overlay-test-sees-the-consoles-underneath_3fs2n2
slug: an-overlay-test-sees-the-consoles-underneath
name: 'A test over a full-window overlay is satisfied by the consoles painted underneath it: bind
  the text to the overlay''s own rect'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-10T16:09:17.354Z'
updated_at: '2026-11-30T10:30:07.529Z'
last_verified: '2026-11-30T10:30:07.529Z'
file_paths:
- crates/app/src/tests/board.rs
- crates/app/src/board/view.rs
symbols:
- show_panel
content_hashes:
  crates/app/src/tests/board.rs: sha256:0142592519a392906861d0e5ef61ec26de8c812454e7756622a5ba613e07bac4
  crates/app/src/board/view.rs: sha256:665555a682c55da8c865967b4131419d6391befe9c52f14ef7eac7510cef0df2
tags:
- testing
- egui
- mutation
feature_id: feat_term-core_nx0g1r
---


## What it does

The board (formerly the Overview) covers the console area, but the consoles under it are still
painted every frame, and their panels and headers paint the same strings the board does: the claim
phrase («it is waiting for you») in the panel's application row, the project name in the console
header strip. A test that only asks whether a text shape was queued — `the_text_queued_up(&shapes,
"it is waiting for you")` — stays green with the board's own text removed. Measured in #40: deleting
the claim from the card survived the test until it was bound to the card. Bind such assertions to
the overlay: the text must start inside the element's own rect (`window.board.card_rect(pane)`), or
filter by the overlay's font family (board text is monospace, the header strip proportional). And
the rects a test reads back are clipped to the screen, so `screen.contains_rect(card)` is true of a
half-hidden card: compare against a known whole card's height instead.

## Where it lives

`crates/app/src/tests/board.rs::show_panel` binds the Show panel control to its card rectangle. The claim-painting test named in the #40 incident is historical; this current helper demonstrates the rectangle-bound assertion technique, not the same claim test.
