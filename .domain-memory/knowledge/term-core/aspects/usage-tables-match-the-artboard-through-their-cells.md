---
id: asp_usage-tables-match-the-artboard-through-their-cells_aae6bc
slug: usage-tables-match-the-artboard-through-their-cells
name: >-
  The usage tables match the artboards through what their cells carry, not
  through card styling
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-12-01T21:55:52.571Z'
updated_at: '2026-12-01T21:55:52.571Z'
last_verified: '2026-12-01T21:55:52.571Z'
file_paths:
  - crates/app/src/usage/dashboard/history.rs
  - crates/app/src/usage/dashboard/history/tables.rs
symbols:
  - 'cell::cost'
  - 'cell::tokens'
  - grid
content_hashes: {}
tags:
  - usage-dashboard
  - design-fidelity
  - egui
feature_id: feat_term-core_nx0g1r
---

## What it does

#318 restyled the AI usage dashboard with the artboard's palette, cards and type sizes, and still did not look like the design. The cells kept the exact-detail sentences (`465000`, `Partial estimate · at least USD 0.272250 · no rate`), and `table_widths()` sized every column by measuring them, so the data set the grid rather than the artboard's `2.2fr + 1fr` proportions. #320 reached the design by changing the content contract: one compact formatter for every figure (three significant figures, `≥` and truncation when partial, `<$0.01`/`>$0`, `—`, `no rate`), the exact text and its causes on hover, and an `fr` grid with a per-column floor that scrolls sideways when the floors do not fit, with every cell clipped to its own rect. When a later design pass does not match, compare what the cells say before touching colours. Also: the artboards' bracketed figures (`[$412.80]`) are the design tool's placeholder convention, not literal brackets.

## Where it lives

crates/app/src/usage/dashboard/history.rs (mod cell);
crates/app/src/usage/dashboard/history/tables.rs (grid, columns); docs/02-decisions.md D138 second
visual amendment
