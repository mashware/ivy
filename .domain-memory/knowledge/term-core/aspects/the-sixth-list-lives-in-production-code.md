---
id: asp_the-sixth-list-lives-in-production-code_nerc71
slug: the-sixth-list-lives-in-production-code
name: >-
  A module split touched six file lists in #149; the sentence walk can miss
  unlisted files
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-09-11T20:23:16.847Z'
updated_at: '2026-12-01T18:33:13.750Z'
last_verified: '2026-12-01T18:33:13.750Z'
file_paths:
  - crates/app/src/settings.rs
  - crates/app/tests/common/mod.rs
  - crates/app/tests/glossary.rs
  - crates/app/tests/prose.rs
  - crates/app/tests/scripts.rs
  - crates/app/tests/shape.rs
symbols:
  - CITATIONS_CHECKED
  - COMMENT_LINES_AT_LEAST
  - GLOSSARY_CLEAN_FILES
  - GLOSSARY_PENDING_FILES
  - MODULES
  - NOT_JUDGED
  - SOURCES
  - list_against_disk
  - rust_sources
content_hashes:
  crates/app/src/settings.rs: sha256:cc0d804e184b7eba21ac91862e5bf167fc037c6defa5e2b90847dbeefd4967a8
  crates/app/tests/common/mod.rs: sha256:9202642bfc45d99255093802808b5d270217a21367c7fa32f02b2180b7c2842e
  crates/app/tests/glossary.rs: sha256:b14fd20b11a528b37a45bd3d7c2d05e7c3a68bf79d9ab554b18b8258bfbd62bd
  crates/app/tests/prose.rs: sha256:823b1a5e0b7354328840d6922b8b81f457526a0c7236bcb8a7e0dd930bd8e0fd
  crates/app/tests/scripts.rs: sha256:7a3b593d267b4a4988584434bc966355aa12dfd6f7fd4493d1ca0f4318a55d25
  crates/app/tests/shape.rs: sha256:64ffbaeea946b6b9b0369e162a9dfd5f1aaca73c58f02e1f2a70f2ff9e8e6cc1
tags:
  - d27
  - d28
  - guards
  - module-split
  - mutation
  - testing
  - visual-fidelity
feature_id: feat_term-core_nx0g1r
---

## What it does

The following six-list inventory was measured in the #149 delivery in September 2026. Consult the current tests before assuming it is the complete inventory. `crates/app/tests/shape.rs`'s header names **six** file lists. A delivery that greps the test directory finds only five of them.

| List | File | What it guards | How it fails when you forget a file |
|---|---|---|---|
| `MODULES` | `crates/app/tests/shape.rs` | the 600-line module ceiling and the 300-line `impl` ceiling | **Loudly since #149**: checked against `src/` by `common::list_against_disk`, naming the file with no row |
| the citations lists | `crates/app/tests/glossary.rs` (**two entries, two lists**) | comments citing identifiers the crate no longer has | **Loudly**: *«`app/src/<name>.rs` is a file of `app` and is not on the citations list»* |
| `SOURCES` | `crates/app/tests/prose.rs` | that every comment is in English | **Loudly**: checked against `src/` and `examples/` |
| `MODULES` | `crates/app/tests/scripts.rs` | the scripts these crates run | **Loudly since #149**: checked against `app` and `term-core` `src`, `examples` and `tests`, minus `NOT_JUDGED` (scripts.rs itself, whose fixtures carry the defect on purpose) |
| **the sentence walk** | **`crates/app/src/settings.rs`**, inside its `#[cfg(test)] mod tests` | that user-facing message literals are not Spanish | **Still silently**, and it is the one a grep of `tests/` never finds |

**The #149 measurement, September 2026.** `scripts.rs` had a count floor of 43, and every delivery kept that number current. The list was still **12 files behind** `app/src` + `term-core` (`src`, `examples`). Checking it against the tree found them. Widening the walk found **14 more** in `app/examples`, `app/tests` and `term-core/tests`, and `idle_console_cpu.rs` runs raw-mode scripts. One of the first twelve, `term-core/examples/termios_probe.rs`, carried the exact `stty raw -echo; printf ready` defect the guard exists for. **A count floor raised by hand binds only the delivery that remembers to raise it.** `shape.rs`'s floor had also gone slack again, at 37 against 41.

**The shared check needs a fixture of its own.** On a green day every list matches the tree. So a `list_against_disk` that always answered «they match» left all three lists that use it green, and that was measured. `a_list_is_told_apart_from_the_disk_in_both_directions` in `prose.rs` is its subject. It returns `Result<(), String>` rather than `Option` so that a dropped call warns.

**Earlier measurement (the sixth list).** The delivery that moved the keys' walk and the wheel out of `lib.rs` paid five lists and missed the sixth. Three sentence-shaped literals travelled into `keyboard.rs` and `mouse.rs`, and the corpus fell **76 → 73** against a floor of **72**. That stayed green.

> **A floor only fires when somebody REMOVES an entry, never when somebody forgets to add one.** That asymmetry is why the sentence walk is still the dangerous list, and why [[a-total-floor-cannot-answer-whether-one-file-is-read]] added a per-file floor.

**A brand-new file trips the lists too**, not only a split: measured on #147 and again on #149. Two places catch it:

- **The glossary citations lists.** A new file anywhere in `crates/app` fails `no_comment_cites_a_name_the_code_no_longer_has` until it is in `CITATIONS_CHECKED` and in one of `GLOSSARY_CLEAN_FILES` / `GLOSSARY_PENDING_FILES`. From then on every backticked token in its comments is read as an identifier of the crate, so write a decision as plain D28, not in backticks.
- **The other lists.** A new file under `src/` also has to be added to prose `SOURCES` (with its comment-line floor), shape `MODULES` and scripts `MODULES`.

Only `cargo test --workspace` runs all of them.

The visual-fidelity validation (2026-12-01) registered four new modules as glossary-clean but omitted CITATIONS_CHECKED. Three guards failed because the classified and citation-checked file sets must be equal. Add a module to both sets; classification alone is insufficient. The final complete workspace run passed all nine glossary checks. The exhaustive citation check took 280.31s on this host; an interrupted run is not evidence that it passed.

## Where it lives

`crates/app/tests/common/mod.rs` holds `rust_sources` and `list_against_disk`, which prose, shape and scripts use. `MODULES` in `crates/app/tests/scripts.rs` carries `NOT_JUDGED` and its tree walk in `the_list_still_names_every_module`. The sentence walk is the `SOURCES` array inside `#[cfg(test)] mod tests` in `crates/app/src/settings.rs`. The citations lists are `CITATIONS_CHECKED`, `GLOSSARY_CLEAN_FILES` and `GLOSSARY_PENDING_FILES` at the top of `crates/app/tests/glossary.rs`.
