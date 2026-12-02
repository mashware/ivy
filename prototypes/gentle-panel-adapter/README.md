# Installed Gentle panel adapter — Linux acceptance

This experiment exercises the production **New Gentle session** menu entry, the installed owned extension and the existing pane panel. The full Gentle TUI receives keyboard input and answers. It uses isolated HOME/XDG directories and a deterministic loopback model; it does not copy an account, provider credentials or real project data.

## Recorded result

The [Linux record](evidence/linux-desktop.json) binds the run to source `6c6a2be1` and exact app/helper/bridge/client hashes. Gentle Shell 5.1.0, Pi 1.6.1 and Node 24.14.1 were installed locally. Linux/X11 was virtual, 1580×960; native macOS/Windows user journeys remain unverified.

- Two real sessions received distinct A→B→A keyboard messages, including while a neighboring console emitted44,889,225 bytes over 8 seconds.
- Real native tools produced a task, helper, background job, changed file and question. Answering in the console continued the intended owner; the other panel did not acquire its question.
- An actual 3928-byte native question produced a visible clipping notice within the native512-scalar text ceiling. The producer's UTF16 truncation also exposed a lone surrogate; the adapter's normalized text remained publishable.
- Quiet live reads renewed observation without inventing completion. Native `/new` reset the panel's task list with a fresh observation, excluding retained unavailable state as a false success.
- Settings disable removed the owned contribution and preserved a native command receipt. Re-enable did not reconnect the old TUI; an explicit new session attached. Forced owner death and native `/quit` produced new honest lifecycle text.
- A [separate holder journey](evidence/foreign-holder.json), recorded against the same source revision 6c6a2be1, left a foreign document unchanged across heartbeats and after release. It preserved real native command input and observed no automatic retry.

[Bounded receiver readbacks](evidence/receiver-readbacks.json), [question screenshot](../../docs/evidence/328/native-question.png), [populated panel](../../docs/evidence/328/readable-projection.png), and [owned-process cleanup](evidence/cleanup.json) accompany the record. Full model histories, environment dumps, grants and account data are excluded. This is adapter evidence, not completion of epic #324 or its final real-Codex feature task.

## Reproduce

Build `app`, `ivy-session` and `panel-mcp` from the same checkout. Supply absolute paths to the installed Gentle entry, Node and local Xvfb/xdotool distribution. Python requires Pillow. The driver requires Linux pidfds, isolated native X input and an unused absolute evidence directory.

```sh
cargo build --manifest-path /path/to/ivy/Cargo.toml --release -p app -p panel-control --bin app --bin ivy-session --bin panel-mcp
python3 /path/to/ivy/prototypes/gentle-panel-adapter/desktop-driver.py --app /path/to/ivy/target/release/app --helper /path/to/ivy/target/release/ivy-session --bridge /path/to/ivy/target/release/panel-mcp --node /absolute/node --launcher /absolute/gentle-pi/bin/gentle-shell.mjs --gui-tools /absolute/gui-tools --gui-manifest /absolute/verified-gui.json --source-sha EXACT_COMMIT --evidence /absolute/new-evidence --noisy-neighbor --clipping-fixture
```

The included GUI manifest records measured menu/Settings coordinates and the exact binary hash. Measure the newly built window before replacing that hash; do not mark guessed coordinates verified. The launcher inherits the focused console directory. The fixture selects each private project through ordinary shell input before clicking **New Gentle session**; it never starts Gentle by a shell command. Tab clicks precede each owner input, and independent native receipts reject misdirected input.

Run the same invocation with `--holder-refusal` and a fresh evidence directory for competing ownership. It pauses only its own wrapper before native exec, obtains a legitimate generic holder, and then lets the actual adapter attempt publication. The observer never publishes state or handles grants. Native holder-refusal tests supply the complementary named rejection; an unchanged document alone is insufficient evidence of an attempted publication.

The driver's result intentionally reports journeys only and preserves its remaining unverified list; the bounded record names complementary tests separately. Complement it with the Node owner/projection/transport suite and Rust protocol, queued-revocation, helper, launch and holder tests. Those exercise absent live reads, invalid/replayed grants, old callbacks, foreign cleanup and global bounds that the installed producer need not generate. The native Windows watch/helper tests are scheduled in CI; cross-compilation is distinct from executing them.

No release, conversation retirement or real-account feature acceptance is part of this experiment.
