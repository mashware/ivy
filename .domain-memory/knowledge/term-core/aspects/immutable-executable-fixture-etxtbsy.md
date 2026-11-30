---
id: asp_immutable-executable-fixture-etxtbsy_x995dx
slug: immutable-executable-fixture-etxtbsy
name: A forked sibling can keep a rewritten executable busy despite CLOEXEC
type: aspect
status: active
superseded_by: null
confidence: 80
created_at: '2026-11-28T17:39:54.134Z'
updated_at: '2026-11-30T10:31:43.053Z'
last_verified: '2026-11-30T10:31:43.053Z'
file_paths:
- crates/panel-control/tests/ivy_codex_launch.rs
- crates/panel-control/src/bin/ivy-codex.rs
- crates/app/src/panel/overlay/tests.rs
- crates/term-core/src/lib.rs
symbols:
- preserves_client_signal
- ClientFixture::build
- Pty::spawn
content_hashes:
  crates/panel-control/tests/ivy_codex_launch.rs: sha256:5d0e0730eb092a1e09bd119309a3e536bbb21ff9d9e81dad88ccde8a5375464e
  crates/panel-control/src/bin/ivy-codex.rs: sha256:dc102c184e260e6fb93efbeecd13829ef59da471fb71950e4c3b63e53f168f96
  crates/app/src/panel/overlay/tests.rs: sha256:4ba44f8e8dc3defaba1d808c54ba0dbacb50b0bbe873a4b3005ee9d967d80e6d
  crates/term-core/src/lib.rs: sha256:dbd160432f44090337ba526de9efcad47b332b0513d36cf28d8af62acf192bd9
tags:
- testing
- fork
- cloexec
- etxtbsy
- signals
feature_id: feat_term-core_nx0g1r
---


## What it does

Closing a temporary executable's writer in the launching thread does not prove that no
process
holds it writable. A sibling test can fork while that descriptor is open and retain it
until
exec; CLOEXEC acts at exec, not at fork. The attempted launch can then fail with ETXTBSY
before
the fake client runs, turning a signal-passthrough assertion into exit 127 with no signal.
A
controlled inherited-writable-descriptor harness reproduced that exact failure. An
immutable
/bin/sh client retained SIGTERM under the same condition, and the original temporary
client
signalled normally after the descriptor was released. When the subject is exit or signal
passthrough, use an immutable executable on the same classification branch and retain the
exact
signal assertion; accepting startup failure, retries or looser assertions would hide the
fixture
defect.

When a test requires a distinct executable for client-versus-helper identity, substituting
the immutable system executable invalidates those identity controls. Prepare the private
image in a separate copier process so a concurrent fork of the app cannot inherit its
writable target descriptor. A controlled Linux probe held a writer: direct Command
returned ETXTBSY 26, while actual term_core/portable-pty 0.9 emitted Rust's fatal
output.write assertion and reader EOF/EndedWell despite an unsuccessful child exit.
portable-pty closes the standard library's pre-exec error socket, so the launch-error
channel is not the direct Command channel. Releasing the same writer restored actual
Python ready output. This proves the mechanism; the original full-suite holder PID and
errno were not traced.

## Where it lives

crates/panel-control/tests/ivy_codex_launch.rs (preserves_client_signal);
crates/panel-control/src/bin/ivy-codex.rs (passthrough classification). Verified
2026-11-28 with
forced ETXTBSY and immutable-client controls; the full workspace passed after the isolated
test-only repair.

crates/app/src/panel/overlay/tests.rs (ClientFixture::build); crates/term-core/src/lib.rs
(Pty::spawn). Linux #300 controlled direct/PTY held-writer and released-writer probes;
eight existing identity/admission controls pass without retries or weaker assertions.
