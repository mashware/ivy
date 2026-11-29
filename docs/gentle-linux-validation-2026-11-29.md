# Gentle native workspace — Linux validation, 29 November 2026

This report extends the [client matrix](gentle-client-matrix.md) for [#280](https://github.com/mashware/ivy/issues/280) after the [native conversation](https://github.com/mashware/ivy/pull/303) and [cross-project review](https://github.com/mashware/ivy/pull/305) deliveries merged. It records observed Linux behavior; native macOS and Windows checks were explicitly deferred and the epic remains open.

## Environment and artifact

- Ubuntu 26.04, Linux x86-64, private X11/Xvfb desktop, Node 24.14.1.
- Gentle Shell 4.0.0 (`gentle-pi`) and Pi 1.6.1, installed in a task-owned profile; a deterministic loopback provider supplies its response.
- Official Claude Code 2.1.332 uses its own existing first-party subscription login; credentials are not copied into Ivy or the Gentle profile.
- Optional Gentle AI 5.1.0 configures a persona-neutral workspace in a temporary path containing spaces; its official release archive checksum matches the published checksum, and its three installation checks pass.
- The observed Ivy release binary has SHA-256 `35ad8f110d1abb68dac149a0c7efe7dfb3523477d9be00029529232961f9ca79`. It is the retained artifact associated with the prior delivery; runtime and tests did not change between tested `148ad1e3` and delivered `32606cee`. This run reused it rather than independently rebuilding it, so the hash identifies the observed artifact, not a reproducible-build proof.

## Observed results

| Scenario | Observed result | Boundary |
|---|---|---|
| No Gentle executable in desktop PATH or bundle | An ordinary launch displays the discovery error; a native task retains its submitted request and disconnected conversation with that error | Establishes visible failure reporting, not installation discovery |
| Gentle available only through shell startup | The ordinary Ivy shell runs the actual 4.0.0 executable and reports Pi 1.6.1; native desktop discovery refuses it | Desktop discovery still needs an executable in its own absolute PATH or bundled installation |
| Actual older runtime through isolated bundle lookup | The native conversation completes a loopback turn and becomes ready for follow-up; task/activity, helper and change views explicitly report unavailable capabilities | Demonstrates missing-capability behavior on an installed client; the previously tested 5.0.0 supported those capabilities |
| Official interactive client with optional Gentle AI | Keyboard input in an ordinary Ivy console produces the response defined by the temporary project configuration | Existing subscription reused; persona configuration loading observed, not every optional component |
| Ordinary console after the official-client run | A fresh console writes the expected external file witness | Independent shell-side proof, not a model's claim that it ran a command |

## Interactive configuration witness

Gentle AI generated the temporary project's Claude configuration and output style. A separate test instruction was appended to that generated project instruction file. It maps a unique input to a unique output, so the typed request itself does not reveal the response token.

```text
Typed user request: Ivy native console witness
Visible assistant response: IVY_GENTLE_INTERACTIVE_OK
Fresh ordinary-console file witness: ordinary-console-after-official-ok
```

The official client loaded the workspace settings and used its own existing authentication. No fresh browser login was forced. The run included two benign no-tool turns; only the first is the configuration witness. Ctrl-C twice did not exit the client's vim-mode interface, so this run does not establish keyboard-only client termination. Its owned process was subsequently verified and terminated, and ordinary-console input was checked separately. Normal official-client session metadata may persist in its own profile.

## Reproduction boundary

1. Use an isolated desktop and temporary Ivy configuration to preserve the user's layout; keep provider profiles separate from project worktrees.
2. Check native and ordinary launch with no desktop-visible Gentle runtime, then make the pinned older runtime available only through the shell and compare discovery.
3. Expose that installed older runtime through the isolated bundle lookup and submit a deterministic loopback task; inspect completed text and unavailable task/helper/change observations.
4. Configure only the selected optional Gentle AI workspace components in a temporary project with spaces; use the unmodified official Claude client and its own login for the interactive witness.
5. Verify the ordinary console by an external file effect; close only the test-owned processes and preserve the captured evidence.

The [portable conversation probe](../prototypes/gentle-rpc/README.md) documents pinned process-level reproduction. This report adds native desktop observations; it does not turn the probe or a CI package build into another platform's desktop evidence. Desktop captures and raw local results were retained with the work; this document publishes their bounded results without account identifiers or machine-specific paths.

## Remaining acceptance

Native macOS and Windows discovery, paths with spaces, child loss, older runtimes, official-client interaction and ordinary-console fallback remain unverified. They were deferred by the owner on 29 November 2026; no platform parity or completion of the full acceptance criterion is claimed. [#280](https://github.com/mashware/ivy/issues/280) remains open. No new application behavior, account administration or release is part of this documentation delivery.
