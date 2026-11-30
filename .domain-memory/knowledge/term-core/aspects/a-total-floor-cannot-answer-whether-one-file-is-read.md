---
id: asp_a-total-floor-cannot-answer-whether-one-file-is-read_z4b4cv
slug: a-total-floor-cannot-answer-whether-one-file-is-read
name: 'A guard that walks a list of files needs two floors: the total one cannot catch the failure
  it was written for, because its slack is wider than most single files'
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-11T20:22:54.158Z'
updated_at: '2026-11-30T10:26:54.239Z'
last_verified: '2026-11-30T10:26:54.239Z'
file_paths:
- crates/app/src/settings.rs
- crates/app/tests/prose.rs
symbols:
- COMMENT_LINES_AT_LEAST
- SOURCES
content_hashes:
  crates/app/src/settings.rs: sha256:80ec1c2a9202f1f01c4a49ec003fefda648e80f9a07f4f5d9116aa1973f22ae9
  crates/app/tests/prose.rs: sha256:f6d71906980914c0837f1f445ccee4a33fdb9d29ef9044764b56dd4a50c8c974
tags:
- guards
- floors
- d27
- d28
feature_id: feat_term-core_nx0g1r
---


## What it does

**A floor over the *total* answers «the walk still works». It cannot answer «this file is still being read»**, because its slack is by construction wider than most single files in the list — so a split that moves one file's contribution into a module nobody added drops the total by less than the slack and the guard stays green.

**Measured on the sentence walk inside `crates/app/src/settings.rs`** — the sixth of the lists a module split breaks, see [[the-sixth-list-lives-in-production-code]]. With eleven files carrying 27, 15, 10, 6, 5, 5, 4, 3, 2, 1 and 1 literals and a total floor five below the corpus, **four of the eleven sit inside that slack**. Dropping `mouse.rs` from the list left the guard green at 77 against 74; dropping two files together turned it red. `tests/prose.rs` had already paid for this lesson and carries both floors; this walk had only half of it.

> **The second floor is per file and it is `>= 1`, not a table**: two of the files carry a single literal each, so any higher number stops being a floor and becomes a maintained list of counts — which is the flaw these guards keep rediscovering, and is [issue #183](https://github.com/mashware/agent-terminal/issues/183).

**And the same delivery measured the other half of the trap.** `tests/prose.rs`'s **total** floor had drifted **2 392 lines** behind the corpus — 13 300 against a real 15 692 — so the guard whose entire argument is that its slack is what it defends had none left to defend. Nothing had failed; the number is written by hand and only the delivery that lowers it re-measures.

> **A floor is re-measured by the delivery that touches the list, not by the one that happens to read the comment.** Same family as [[a-ratchet-with-slack-ratchets-late]], applied to a corpus instead of a line count.

## Where it lives

The sentence walk and its per-file loop are in `crates/app/src/settings.rs`'s tests; three explicitly named modules must yield zero sentences. Its sibling in `crates/app/tests/prose.rs` stores per-file floors in `SOURCES` and a total backstop in `COMMENT_LINES_AT_LEAST`.
