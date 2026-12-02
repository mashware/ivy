# Ordinary Gentle TUI and Ivy panel ownership proof

This experiment demonstrates the direction of epic #324: keep the complete Gentle
TUI in a normal Ivy console and project producer-declared information into that
console’s existing information panel. It supplies evidence for #325, not an installed
production adapter. The separate native conversation remains scheduled for removal
in a later task. The raw structured lines are diagnostic specimens, not a proposed
finished panel design.

## Reproduction

Prerequisites: Linux with `/proc`, Python 3 with Pillow/X11 ImageGrab and pidfd
support, Node, Gentle Shell with its adjacent Pi package, Xvfb, xdotool, and an Ivy
`app` plus matching `panel-mcp` binary. `--gui-tools` expects `usr/bin/Xvfb`,
`usr/bin/xdotool`, and their libraries under `usr/lib/x86_64-linux-gnu`.
The evidence directory must be new. No real account is needed.

```sh
python3 /absolute/path/to/prototypes/gentle-tui/probe.py \
  --node /absolute/path/to/node \
  --launcher /absolute/path/to/gentle-pi/bin/gentle-shell.mjs \
  --desktop \
  --app /absolute/path/to/app \
  --bridge /absolute/path/to/panel-mcp \
  --gui-tools /absolute/path/to/gui-tools \
  --app-revision EXACT_TESTED_COMMIT \
  --evidence /absolute/path/to/new-evidence-directory
```

Without `--desktop` and its desktop arguments, the smaller capability check opens
one real PTY and verifies the owner service plus an exact slash-command receipt.
Its synthetic pane identity proves neither actual Ivy routing nor desktop focus.

The full run creates two repositories with the same basename and spaces in their
paths, two private Gentle profiles, a loopback-only deterministic streaming model,
and an owned Ivy instance on a virtual X11 display. Real keyboard/mouse events
enter prompts; producer input receipts and local model requests establish delivery.
Terminal echo is never an input assertion. Actual Gentle tools create a todo,
change a file, ask a question, run a helper, and start a background job. Enter
answers the question in the TUI. No external model is configured in these profiles.
The private settings exclude `builtin:codemode`, matching Gentle provisioning;
otherwise Pi’s first-run opt-in dialog can consume the initial test input.

`owned-paths.json` records private scratch/evidence locations before clients launch.
Settings and credential paths from the real HOME are not copied. The launcher
receives only the probe environment plus Ivy’s inherited pane identity. Every run
retains its own artifacts. Inspect `cleanup.json` and `processes.json` before
removing only the scratch directory named by that run. Existing tools and other
sessions are not cleanup targets. A failure raises and writes `failure.json`; a
passing desktop result is written only after cleanup succeeds.

## Producer boundary and mapping

The proof-only extension asks `gentle:desktop:session-service` for
`gentle-pi.desktop-session-service/v1` inside the ordinary TUI process. It reads
and observes `gentle-shell.desktop-feed/v1`. Each snapshot’s session ID is checked
against the extension context and recorded with the same process’s inherited
`PANEL_ID`/`PANEL_DIR`. Neither focus, directory basename nor disk discovery chooses
the destination. A held pane-scoped MCP connection publishes through the existing
`panel_set` tool; a separate client reads the actual document back with `panel_get`.

| Source | Existing panel projection | Evidence/limit |
|---|---|---|
| activity | Literal reported state | Working then idle; idle does not assert completion |
| todo | Producer items/progress | In progress then done |
| agents | IDs and reported states | Real helper starting/running/completed |
| jobs | Running/recent records | Real two-second background job |
| pendingQuestion | Literal question plus `attention: wait` | Answer stays in TUI; attention clears afterward |
| changes | Producer file/worktree records | A real write in the private repository |
| integrations | Unavailable when null | No invented MCP/FFF readiness |
| usage/cost/spend/tokens | Omitted | Ivy already has a consumption surface |

A live competing holder causes a named refusal. Its document is checked unchanged;
the proof stops publishing and never writes a `panel.json` fallback. Only explicit
holder release and a new TUI publish command permit the next attempt.

## Lifecycle and recommendation

An unchanged source timestamp is not a heartbeat failure: the source suppresses
unchanged snapshots. The probe records a short two-second healthy-idle observation,
not production stale-time acceptance. `/new` reloads the extension in the same TUI
process, disposes the old observer and binds the new session to the same pane.
Graceful `/quit` and an owned-process SIGKILL are witnessed separately: disappearance
of the graceful source file and retention of a crash file have different meanings.
Neither means the task completed. Lifecycle notices in this experiment are explicitly
published by the probe supervisor after observed process exit; automatic production
liveness is not implemented here.

The smallest supported next step is a producer-side Gentle extension bound to the
inherited Ivy endpoint, using the existing panel contract and holder arbitration.
Keep input, commands and question answering in the ordinary TUI. Treat session
replacement as a new binding and include a deliberate idle/liveness strategy:
source timestamps alone cannot distinguish quiet work from a retained crash file.
Do not discover owners by scanning feeds or scraping the TUI. The upstream snapshot
has no pane identity, so that association belongs inside the inherited process.

The adapter still needs settings-gated activation, a readable panel layout, defined
stale/reconnect/exit behavior, compatibility handling for missing service versions,
and native Windows/macOS validation. Null integration data requires an explicit
upstream producer capability before it can appear as readiness in Ivy. Removing
the rejected native conversation is a separate epic task. No production code,
launch behavior, installed dependency or real provider profile changes here.

## Captured evidence

See `evidence.json` for bounded excerpts, precise runtime provenance and acceptance
results. Large source logs, tool receipts, panel readbacks, screenshots, local HTTP
requests and process cleanup records are retained in the recorded run directory.
Only virtual Linux/X11 was exercised; a screenshot is not native platform acceptance.
