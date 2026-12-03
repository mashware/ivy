# Ivy roadmap

[Tracking epic #324](https://github.com/mashware/ivy/issues/324) · [Previous roadmap, archived](05-roadmap-historical.md)

The full Gentle Shell TUI is the working surface. Its originating Ivy console shows producer-declared state in its existing information panel. The separate native conversation direction from [#280](https://github.com/mashware/ivy/issues/280) is superseded; its exclusive interface and runtime were retired by the delivery below. Historical runtime evidence remains available in the [historical experiments](05-roadmap-historical.md#gentle-standalone-experiments-retired-3-december-2026) and [client matrix](gentle-client-matrix.md).

# Part I — What each phase delivers

1. **Keep the console and see its work.** Use Gentle's complete console, commands and questions while its existing Ivy panel shows tasks, helpers, jobs, questions and changes.
2. **Have one working surface.** Retire the rejected separate conversation interface after the ordinary console integration is usable.
3. **Prove a real task with the existing account.** Complete a feature through the actual Codex client and verify the whole journey, with explicit platform evidence.

# Part II — How it gets built

Gentle remains opt-in in Settings. Disabled means no discovery or launch and no empty Gentle controls. The adapter binds inside the actual owner process to its inherited pane endpoint; it never chooses a destination from focus, a working directory or a feed filename. Input and question answering stay in the console. Ivy's existing usage display remains the consumption surface.

## Phase order and state

| Phase | State | Depends on |
|---|---|---|
| Ordinary TUI ownership proof | done: #325 / PR #327 | |
| Installed owning-panel adapter | done: #328 | Ordinary TUI ownership proof |
| Separate conversation retirement | done: #324 (retirement delivery) | Installed owning-panel adapter |
| Real Codex feature acceptance | done on Linux: #334 | Usable ordinary-console journey |

## Ordinary TUI ownership proof

- [x] Observe two ordinary Gentle TUIs publishing structured owner state into their existing Ivy panels.
- [x] Keep real keyboard input and question answering in each console; record bounded evidence and an adapter recommendation.

[Proof #325](https://github.com/mashware/ivy/issues/325) was merged through [PR #327](https://github.com/mashware/ivy/pull/327). Its [reproduction and limits](../prototypes/gentle-tui/README.md) establish the source and ownership seam; they do not establish installed adapter acceptance.

## Installed owning-panel adapter

- [x] Install the owned extension only for an explicitly enabled ordinary Gentle launch. — done (328)
- [x] Project useful producer-declared state into that console's existing panel, without duplicated usage, raw state or panel answer controls. — done (328)
- [x] Keep simultaneous owners independent through quiet periods, native session replacement, exit and holder refusal. — done (328)
- [x] Stop observation when Settings disables Gentle while leaving console input available; require a new explicit launch after re-enabling or an observation failure. — done (328)
- [x] Validate newly built binaries, actual installed-client desktop journeys, adversarial ownership cases and portable tests. — done (328)

[Delivery #328](https://github.com/mashware/ivy/issues/328) is one coherent adapter PR. Native macOS and Windows user journeys require their own observed evidence; Linux desktop evidence cannot substitute for them.

## Separate conversation retirement

- [x] Remove the rejected separate Gentle conversation and its redundant entry points after the ordinary-console path is usable.
- [x] Preserve the existing review surface and the useful generic console and panel capabilities.

This delivery removes the rejected standalone experience after #328; the subsequent real Codex feature acceptance is recorded below.

## Real Codex feature acceptance

- [x] Complete a real feature using the actual Codex account through Gentle's ordinary working console. — done on Linux (#334)
- [x] Record the end-to-end result and each observed client/platform combination, including unsupported combinations and their working console path. — [client evidence](gentle-client-matrix.md#real-codex-feature-acceptance)

Gentle Shell 5.1.0 / Pi 1.6.1 completed the Gentle color-theme feature with the existing Codex OAuth account through the `openai-codex` provider, using a real ordinary Ivy console on Linux X11/Xvfb. This is separate from the deterministic local-model adapter experiment and does not claim a standalone Codex CLI run, native macOS/Windows acceptance, a release or account changes. Existing platform work continues in [#185](https://github.com/mashware/ivy/issues/185) and [#278](https://github.com/mashware/ivy/issues/278).
