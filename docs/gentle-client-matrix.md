# Gentle native workspace — client and platform evidence

The native conversation and cross-project review deliveries of [#280](https://github.com/mashware/ivy/issues/280) share this evidence matrix. Observations below distinguish real installed clients, production-frame fixtures and native desktop interaction. No conversation persistence or reopening is added.

## Observations

| Environment | Exact client | Observed result | Boundary |
|---|---|---|---|
| Linux, Ubuntu 26.04, Node 24.14.1 | Gentle Shell 5.1.0 / Pi 1.6.1 | Two real isolated processes emitted text deltas, final messages and todo tool activity; numeric todo IDs and declared state came from the snapshot owner; a follow-up retained its session ID while its neighbor stayed unchanged | Deterministic loopback model, temporary homes, offline provider configuration; no subscription account exercised |
| Linux graphical host, X11/Xvfb, 2026-11-28 | Gentle Shell 5.1.0 / Pi 1.6.1 | Native conversation, tool activity, producer task rows, same-session follow-up, two project/session destinations, paths containing spaces, independent console keyboard input, retained user-close and child-loss states observed | Release executable on an isolated virtual desktop; deterministic loopback model and temporary homes; no official-provider login |
| Linux, Node 24.14.1 | Gentle Shell 5.0.0 / Pi 1.6.1 | Two installed processes passed the same conversation, todo snapshot and isolated follow-up probe | Process evidence only; this version supports the exercised snapshot sections and is not an unsupported-capability witness |
| Older/missing snapshot capability | Production decoder/monitor fixtures | No optional read before advertised support; foreign/late responses ignored; rejected/malformed/timed-out observations preserve last-known values as unavailable | Fixtures establish receiver behavior, not an older installed runtime |
| Linux private processes, 2026-11-28 | Gentle Shell 5.1.0 / Pi 1.6.1 | Two worktrees of one repository, paths with spaces, advertised get_changes/get_change_diff, exact owning-worktree diff and traversal refusal observed | Process observation; isolated profiles live outside the worktrees, since Gentle excludes HOME/broad user directories from changes roots |
| Linux graphical host, X11/Xvfb, 2026-11-28 | Gentle Shell 5.1.0 / Pi 1.6.1 / Node 24.14.1 | Explicit Markdown and image A displayed; Board question opened exact B; answer recorded only in worktree B; returning A retained its image; review.txt new-line33 comment was previewed, received only by A and visibly accepted | Release executable, two actual clients, separate worktrees and temporary profiles; deterministic loopback model; native macOS/Windows and official-provider login remain unverified |
| Linux production-frame input, 2026-11-28 | Two independent Python RPC receiver fixtures | Board opens exact session A; only A receives its opaque root/path read and review feedback; B receives its own question answer; A retains the same visible review position; new comments survive delayed acceptance; busy and closed targets retain comments | Fixture-driven real frame events and receiver bytes, not an installed-client desktop result |
| Linux graphical host, X11/Xvfb, 2026-11-29 | Gentle Shell absent from desktop PATH and bundle | Ordinary launch explains the missing runtime; native launch retains the submitted request and disconnected conversation with the discovery error | Isolated desktop PATH; this observes failure reporting, not successful installation discovery |
| Linux graphical host, X11/Xvfb, 2026-11-29 | Gentle Shell 4.0.0 / Pi 1.6.1 / Node 24.14.1 | A shell-only installation runs in the ordinary console but is not found by desktop discovery; the isolated bundled installation completes a local-model turn and explicitly reports unavailable tasks, helpers and changes | Actual older installed runtime; deterministic loopback model; no external provider account used |
| Official Claude Code, Linux X11/Xvfb, 2026-11-29 | Claude Code 2.1.332 with Gentle AI 5.1.0 workspace persona | Typed input in an ordinary Ivy console receives the exact response defined only by the temporary project's generated configuration | Existing official subscription login reused; no browser reauthentication or complete Gentle AI ecosystem check; keyboard-only client exit was not established |
| macOS | Not exercised in this delivery | Native desktop result unverified | Compilation and Linux fixtures cannot establish macOS interaction |
| Windows | Not exercised in this delivery | Native desktop result unverified | Existing `.cmd` launcher limitation remains; an executable discoverable in an absolute desktop PATH is required for native launch |
| Official Claude Code, Linux, 2026-11-28 | Claude Code 2.1.332 | Read-only official auth status reports loggedIn with claude.ai first-party authentication | No account identifiers retained; native console login/interaction and optional Gentle AI remain unverified. No model work or provider key was supplied by this check |

The complete epic remains open until the review journey and its required client/platform evidence are accounted for. Unsupported interactions can use **New Gentle session** in an ordinary console. Capability names alone never establish a live owner.

## Receiver and display limits

- A process owns each native conversation and its private RPC pipes; session selection does not change another process's destination.
- The retained transcript and its UI cache each have a 2 MiB row/text budget and 4,096-row bound. Row metadata is charged; changed immutable chunks share a 64 KiB window-wide frame budget and sessions rotate fairly.
- Adjacent text deltas form bounded chunks. Final assistant content replaces the partial message. Non-text content is identified without guessing an image or thinking renderer.
- Display folding precedes both bounded semantic control handoffs. Control saturation becomes an explicit connection failure, including when the GUI is not draining; terminal state does not require a free display or control slot.
- Optional todo/activity snapshots use correlated `get_snapshot` reads with `sections: ["todo", "activity"]`. The receiver accepts at most 200 tasks, within the ordinary 128 KiB desktop envelope limit, and retains producer-issued numeric IDs, titles, states and truncation.
- Native polling and conversation painting are named subspans of integrated chrome in the frame report; they remain included in its existing subtraction once. No speed improvement is claimed from fixture timings.

- Changes reads require advertised support and exact pending request IDs. Ordinary decoded desktop envelopes stay at128KiB; only an exact pending diff read admits up to2MiB, with decoded diff text capped at256KiB UTF-8 and outer JSONL records at4MiB. Foreign, stale and over-budget results cannot become a clean diff.
- Runtime roots are opaque and never resolve local paths. Local files are explicit reads using the existing background loaders; displayed content, its fingerprint and worker observation time stay with the originating session. An observed owner replacement invalidates reads and retains the old review without a new delivery route.
- Native feedback has an exact preview and submission identity. Pending/uncertain results preserve draft versions and comment IDs; a positive receipt acknowledges acceptance, never task completion. Changed drafts survive that receipt.

## Reproduction and remaining checks

The work evidence records the pinned runtime installation, deterministic two-process probe, native frame-input regression, targeted mutations and desktop captures. The portable process probe is `prototypes/gentle-rpc/conversation.py`; its README gives the pinned installation and invocation. Use temporary HOME/configuration directories to keep accounts and layout isolated. Do not substitute a successful build or package for a native desktop observation.

The [29 November Linux validation](gentle-linux-validation-2026-11-29.md) records the new installed-client desktop observations, exact versions, artifact provenance and their limits. It supplements the earlier Linux journey; the metadata-only Claude observation above remains historical.

Native macOS/Windows interactions, official-client authentication and ordinary-console fallback on those platforms remain unverified and were explicitly deferred on 29 November 2026. Full acceptance for #280 remains open. Linux now has desktop evidence for missing runtimes, shell-only discovery limits, an older runtime with unavailable capabilities and interactive official-client use with optional Gentle AI configuration. A fresh browser sign-in was not exercised. Results not observed stay unverified.
