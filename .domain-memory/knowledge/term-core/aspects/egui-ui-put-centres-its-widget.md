---
id: asp_egui-ui-put-centres-its-widget_7smv6z
slug: egui-ui-put-centres-its-widget
name: 'egui''s `Ui::put` centres the widget in its rect: that was the centred text of the old Overview'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-10T16:09:17.446Z'
updated_at: '2026-11-30T10:30:11.527Z'
last_verified: '2026-11-30T10:30:11.527Z'
file_paths:
- crates/app/src/board/view.rs
- crates/app/src/board/cards.rs
symbols: []
content_hashes:
  crates/app/src/board/view.rs: sha256:665555a682c55da8c865967b4131419d6391befe9c52f14ef7eac7510cef0df2
  crates/app/src/board/cards.rs: sha256:eb9f67cef8d7be147730d656343a877cd0befe2772f8fb3033347e5b7f50b2cc
tags:
- egui
- layout
feature_id: feat_term-core_nx0g1r
---


## What it does

`Ui::put(rect, widget)` places the widget CENTRED inside the rect, not at its left edge. The
Overview painted every text slot with `put(rect, Label::new(..).truncate())`, which is why every
line of it came out centred on screen (reported from a screenshot). That version of the Board painted a one-line slot using a truncated `LayoutJob` drawn at the slot's left edge, after bounding producer text. This describes the historical #40 implementation, not today's card painter.

## Where it lives

Historical implementation: `crates/app/src/board/view.rs` at #40. The #302 review found the Board view delegating card painting to `crates/app/src/board/cards.rs`.
